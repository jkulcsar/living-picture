//! The record-rate test (PLAN.md S4a, item 1) and a TLS micro-benchmark.
//!
//! - `serve-load`: the frame's web server as it will run next to the bridge:
//!   the status document, one large file, and uploads written to the SD card
//!   and synced, over HTTPS (rustls with ring, a self-signed ECDSA P-256
//!   certificate, ChaCha20-Poly1305 preferred: the Pi 1 has no AES
//!   instructions) or plain http.
//! - `rate-stream`: plays a records file through the real bridge and checks
//!   the bridge's DONE counts against the counts in the file.
//! - `tls-bench`: handshakes and bulk encryption in memory, no network.
use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::body::{Body, Bytes};
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use serde_json::json;

use crate::tasks;

/// ring's provider with ChaCha20-Poly1305 first (fast in software).
#[allow(deprecated)] // ring has no post-quantum key exchange; fine for a LAN test
fn provider() -> Arc<CryptoProvider> {
    let mut p = ring::default_provider();
    p.cipher_suites.sort_by_key(|s| !format!("{:?}", s.suite()).contains("CHACHA20"));
    Arc::new(p)
}

fn self_signed() -> (CertificateDer<'static>, PrivateKeyDer<'static>) {
    let ck = rcgen::generate_simple_self_signed(vec!["frame.test".into()]).unwrap();
    let cert = CertificateDer::from(ck.cert.der().to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(ck.key_pair.serialize_der()));
    (cert, key)
}

fn server_config() -> Arc<rustls::ServerConfig> {
    let (cert, key) = self_signed();
    let mut sc = rustls::ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .unwrap();
    sc.ignore_client_order = true; // the Pi picks ChaCha20 even if the client prefers AES
    sc.alpn_protocols = vec![b"http/1.1".to_vec()];
    Arc::new(sc)
}

/// Accepts TCP connections and completes the TLS handshake before handing them to axum.
struct TlsListener {
    tcp: tokio::net::TcpListener,
    acceptor: tokio_rustls::TlsAcceptor,
}

static HANDSHAKES: AtomicU64 = AtomicU64::new(0);
static HANDSHAKE_US: AtomicU64 = AtomicU64::new(0);

impl axum::serve::Listener for TlsListener {
    type Io = tokio_rustls::server::TlsStream<tokio::net::TcpStream>;
    type Addr = std::net::SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            let (tcp, addr) = match self.tcp.accept().await {
                Ok(x) => x,
                Err(e) => {
                    eprintln!("accept: {e}");
                    continue;
                }
            };
            let t0 = std::time::Instant::now();
            match self.acceptor.accept(tcp).await {
                Ok(tls) => {
                    HANDSHAKES.fetch_add(1, Ordering::Relaxed);
                    HANDSHAKE_US.fetch_add(t0.elapsed().as_micros() as u64, Ordering::Relaxed);
                    return (tls, addr);
                }
                Err(e) => eprintln!("tls handshake from {addr}: {e}"),
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.tcp.local_addr()
    }
}

/// CPU time this process has used, in ms.
fn cpu_ms() -> f64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let tv = |t: libc::timeval| t.tv_sec as f64 * 1000.0 + t.tv_usec as f64 / 1000.0;
    tv(ru.ru_utime) + tv(ru.ru_stime)
}

pub fn serve_load(addr: &str, port: u16, tls: bool, big_mb: usize, upload_dir: &str) {
    static REQUESTS: AtomicU64 = AtomicU64::new(0);
    let big = Bytes::from((0..big_mb << 20).map(|i| (i % 251) as u8).collect::<Vec<u8>>());
    let dir = upload_dir.to_string();
    let app = Router::new()
        .route("/api/status", get(|| async { Json(tasks::status_json(REQUESTS.fetch_add(1, Ordering::Relaxed) + 1)) }))
        .route("/big", get(move || std::future::ready(big.clone())))
        .route(
            "/upload",
            post(move |body: Body| {
                let dir = dir.clone();
                async move {
                    let path = format!("{dir}/upload.bin");
                    let mut f = std::fs::File::create(&path).expect("upload file");
                    let mut n = 0usize;
                    let mut s = body.into_data_stream();
                    while let Some(chunk) = s.next().await {
                        let Ok(c) = chunk else { return "cut off\n".to_string() };
                        f.write_all(&c).expect("write upload");
                        n += c.len();
                    }
                    tokio::task::spawn_blocking(move || f.sync_all()).await.unwrap().expect("sync upload");
                    format!("{n}\n")
                }
            }),
        )
        .route(
            "/stats",
            get(|| async {
                let h = HANDSHAKES.load(Ordering::Relaxed);
                Json(json!({ "requests": REQUESTS.load(Ordering::Relaxed), "handshakes": h,
                    "handshakeMeanMs": if h > 0 { HANDSHAKE_US.load(Ordering::Relaxed) as f64 / h as f64 / 1000.0 } else { 0.0 },
                    "cpuMs": cpu_ms() }))
            }),
        )
        .layer(DefaultBodyLimit::disable());
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async move {
        let tcp = tokio::net::TcpListener::bind((addr, port)).await.unwrap();
        println!("listening on {}://{addr}:{port}", if tls { "https" } else { "http" });
        if tls {
            let acceptor = tokio_rustls::TlsAcceptor::from(server_config());
            axum::serve(TlsListener { tcp, acceptor }, app).await.unwrap();
        } else {
            axum::serve(tcp, app).await.unwrap();
        }
    });
}

/// Plays `file` through the bridge at `url` and compares its DONE counts with the file's.
pub fn rate_stream(url: &str, file: &str, count: usize) {
    let t0 = std::time::Instant::now();
    let (summary, tm) = tasks::stream(url, file, count);
    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // What the bridge should report: the same records, with gaps under 50 µs lifted to 50
    // as the stream client sends them.
    let raw = std::fs::read(file).expect("records file");
    let n = count.min(raw.len() / 4);
    let (mut sum_dt, mut pulses, mut net) = (0u64, [0u64; 2], [0i64; 2]);
    for rec in raw[..n * 4].chunks_exact(4) {
        sum_dt += u16::from_le_bytes([rec[0], rec[1]]).max(50) as u64;
        for axis in 0..2 {
            if rec[2] >> axis & 1 == 1 {
                pulses[axis] += 1;
                net[axis] += if rec[3] >> axis & 1 == 1 { 1 } else { -1 };
            }
        }
    }
    let b = &tm.done;
    let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let axes = (b.len() - 11) / 8;
    let got_pulses: Vec<u64> = (0..axes).map(|k| u32_at(11 + 8 * k) as u64).collect();
    let got_net: Vec<i64> = (0..axes).map(|k| u32_at(15 + 8 * k) as i32 as i64).collect();
    let matches = b[1] == 0
        && b[2] == 1
        && u32_at(3) as usize == n
        && got_pulses[..2] == pulses
        && got_net[..2] == net
        && got_pulses[2..].iter().all(|&p| p == 0);
    let status = ["completed", "estop", "disconnected", "underrun", "fault"].get(b[1] as usize).copied().unwrap_or("?");
    println!(
        "{}",
        json!({
            "status": status,
            "exact": b[2] == 1, "match": matches,
            "bridge": { "records": u32_at(3), "elapsedUs": u32_at(7), "pulses": got_pulses, "net": got_net },
            "file": { "records": n, "sumDtUs": sum_dt, "pulses": pulses, "net": net },
            "summaryRecords": serde_json::to_value(&summary).unwrap()["records"],
            "ms": { "wall": wall_ms, "connect": tm.connect_ms, "play": tm.play_ms, "playCpu": tm.play_cpu_ms,
                    "steady": tm.steady_ms, "steadyCpu": tm.steady_cpu_ms },
        })
    );
}

fn pump(c: &mut rustls::ClientConnection, s: &mut rustls::ServerConnection) {
    let mut buf = Vec::new();
    while c.wants_write() {
        c.write_tls(&mut buf).unwrap();
    }
    let mut r = &buf[..];
    while !r.is_empty() {
        s.read_tls(&mut r).unwrap();
        s.process_new_packets().unwrap();
    }
    buf.clear();
    while s.wants_write() {
        s.write_tls(&mut buf).unwrap();
    }
    let mut r = &buf[..];
    while !r.is_empty() {
        c.read_tls(&mut r).unwrap();
        c.process_new_packets().unwrap();
    }
}

/// Full TLS 1.3 handshakes (P-256 certificate, X25519) and bulk encryption, both ends in this
/// process; server-side costs are about half the handshake (the client verifies the signature).
pub fn tls_bench(n: usize) {
    let (cert, key) = self_signed();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert.clone()).unwrap();
    for suite in ["CHACHA20", "AES_128_GCM"] {
        let mut p = (*provider()).clone();
        p.cipher_suites.retain(|s| {
            let name = format!("{:?}", s.suite());
            name.starts_with("TLS13") && name.contains(suite)
        });
        let p = Arc::new(p);
        let sc = Arc::new(
            rustls::ServerConfig::builder_with_provider(p.clone())
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(vec![cert.clone()], key.clone_key())
                .unwrap(),
        );
        let cc = Arc::new(
            rustls::ClientConfig::builder_with_provider(p.clone())
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_root_certificates(roots.clone())
                .with_no_client_auth(),
        );
        let t = std::time::Instant::now();
        let mut last = None;
        for _ in 0..n {
            let mut c = rustls::ClientConnection::new(cc.clone(), ServerName::try_from("frame.test").unwrap()).unwrap();
            let mut s = rustls::ServerConnection::new(sc.clone()).unwrap();
            while c.is_handshaking() || s.is_handshaking() {
                pump(&mut c, &mut s);
            }
            last = Some((c, s));
        }
        let handshake_ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        let (mut c, mut s) = last.unwrap();
        let chunk = vec![7u8; 16 * 1024];
        let total = 4 << 20;
        let mut sink = vec![0u8; 64 * 1024];
        let t = std::time::Instant::now();
        let mut sent = 0;
        while sent < total {
            s.writer().write_all(&chunk).unwrap();
            let mut buf = Vec::new();
            while s.wants_write() {
                s.write_tls(&mut buf).unwrap();
            }
            let mut r = &buf[..];
            while !r.is_empty() {
                c.read_tls(&mut r).unwrap();
                c.process_new_packets().unwrap();
                while let Ok(k) = c.reader().read(&mut sink) {
                    if k == 0 {
                        break;
                    }
                }
            }
            sent += chunk.len();
        }
        let mb_s = total as f64 / 1e6 / t.elapsed().as_secs_f64();
        println!("{}", json!({ "suite": suite, "handshakePairMs": handshake_ms, "bulkEncryptDecryptMBs": mb_s }));
    }
}
