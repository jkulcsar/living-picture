//! The journal fold, the flow generator, the status server and the stream client.
use std::collections::HashMap;

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio_tungstenite::tungstenite::Message;


// ---------- journal ----------

#[allow(dead_code)]
struct Picture {
    family: String,
    params: HashMap<String, f64>,
    seed: u64,
    paths_done: u64,
    ms_total: u64,
    finished: bool,
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Event {
    PictureAdded { t: u64, id: String, family: String, params: HashMap<String, f64>, seed: u64 },
    DrawingStarted { t: u64, id: String },
    PathDone { t: u64, id: String, index: u32, ms: u64 },
    DrawingFinished { t: u64, id: String },
    PaperAdvanced { t: u64, mm: f64 },
    PoweredOn { t: u64 },
}

#[derive(Serialize)]
pub struct JournalSummary {
    pictures: usize,
    paths: u64,
    ms: u64,
    finished: u64,
    #[serde(rename = "paperMm")]
    paper_mm: f64,
    #[serde(rename = "powerOns")]
    power_ons: u64,
    drawing: String,
}

pub fn fold_journal(file: &str) -> JournalSummary {
    let text = std::fs::read_to_string(file).expect("journal file");
    let mut pictures: HashMap<String, Picture> = HashMap::new();
    let mut drawing: Option<String> = None;
    let mut paper_mm = 0.0;
    let mut power_ons = 0;
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        let e: Event = serde_json::from_str(line).expect("journal line");
        match e {
            Event::PictureAdded { id, family, params, seed, .. } => {
                pictures.insert(id, Picture { family, params, seed, paths_done: 0, ms_total: 0, finished: false });
            }
            Event::DrawingStarted { id, .. } => drawing = Some(id),
            Event::PathDone { id, ms, .. } => {
                if let Some(p) = pictures.get_mut(&id) {
                    p.paths_done += 1;
                    p.ms_total += ms;
                }
            }
            Event::DrawingFinished { id, .. } => {
                if let Some(p) = pictures.get_mut(&id) {
                    p.finished = true;
                }
                drawing = None;
            }
            Event::PaperAdvanced { mm, .. } => paper_mm += mm,
            Event::PoweredOn { .. } => power_ons += 1,
        }
    }
    let (mut paths, mut ms, mut finished) = (0, 0, 0);
    for p in pictures.values() {
        paths += p.paths_done;
        ms += p.ms_total;
        if p.finished {
            finished += 1;
        }
    }
    JournalSummary { pictures: pictures.len(), paths, ms, finished, paper_mm, power_ons, drawing: drawing.unwrap_or_default() }
}

// ---------- serve ----------

#[derive(Serialize)]
struct Queued {
    id: String,
    family: &'static str,
    seed: u32,
    minutes: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Current {
    id: &'static str,
    family: &'static str,
    progress: f64,
    paths_done: u32,
    paths_total: u32,
}

#[derive(Serialize)]
struct Status {
    mode: &'static str,
    picture: Current,
    queue: Vec<Queued>,
    requests: u64,
}

/// The status document as JSON, for the record-rate test's server.
pub fn status_json(requests: u64) -> serde_json::Value {
    serde_json::to_value(status(requests)).unwrap()
}

fn status(requests: u64) -> Status {
    let queue = (0..20u32)
        .map(|i| Queued { id: format!("p{:05}", 100 + i), family: "chladni", seed: 1000 + i, minutes: 12 + (i % 7) })
        .collect();
    Status {
        mode: "live",
        picture: Current { id: "p00099", family: "sweeps", progress: 0.42, paths_done: 123, paths_total: 290 },
        queue,
        requests,
    }
}

pub fn serve(port: u16) {
    use axum::{Json, Router, routing::get};
    use std::sync::atomic::{AtomicU64, Ordering};
    static REQUESTS: AtomicU64 = AtomicU64::new(0);
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async move {
        let app = Router::new().route(
            "/api/status",
            get(|| async { Json(status(REQUESTS.fetch_add(1, Ordering::Relaxed) + 1)) }),
        );
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.unwrap();
        println!("listening"); // tells the driver the service is ready
        axum::serve(listener, app).await.unwrap();
    });
}

// ---------- stream ----------

const CHUNK: u8 = 2;
const ACK: u8 = 3;
const START: u8 = 4;
const STOP: u8 = 5;
const DONE: u8 = 7;
const ERROR: u8 = 8;

#[derive(Serialize)]
pub struct StreamSummary {
    records: u32,
    status: u8,
}

/// CPU time this process has used, in ms.
fn cpu_ms() -> f64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let tv = |t: libc::timeval| t.tv_sec as f64 * 1000.0 + t.tv_usec as f64 / 1000.0;
    tv(ru.ru_utime) + tv(ru.ru_stime)
}

pub struct StreamTimes {
    pub connect_ms: f64,
    pub play_ms: f64,
    pub play_cpu_ms: f64,
    /// The second half of the run, once warm.
    pub steady_ms: f64,
    pub steady_cpu_ms: f64,
    /// The bridge's DONE frame, as received.
    pub done: Vec<u8>,
}

pub fn stream(url: &str, file: &str, count: usize) -> (StreamSummary, StreamTimes) {
    let mut raw = std::fs::read(file).expect("records file");
    let n = count.min(raw.len() / 4);
    raw.truncate(n * 4);
    for rec in raw.chunks_exact_mut(4) {
        let dt = u16::from_le_bytes([rec[0], rec[1]]);
        if dt < 50 {
            rec[0] = 50;
            rec[1] = 0;
        }
    }
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async move {
        let t0 = std::time::Instant::now();
        let (mut ws, _) = tokio_tungstenite::connect_async(url).await.expect("connect");
        let hello = loop {
            match ws.next().await.expect("hello").expect("hello") {
                Message::Binary(b) => break b,
                _ => continue,
            }
        };
        assert_eq!(hello[0], 1, "first frame must be HELLO");
        let connect_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let c0 = cpu_ms();
        let t1 = std::time::Instant::now();
        let mut mid: Option<(std::time::Instant, f64)> = None;
        let max_records = u16::from_le_bytes([hello[3], hello[4]]) as usize;
        let capacity = u16::from_le_bytes([hello[5], hello[6]]) as usize;
        let window = capacity - 1;
        let chunks: Vec<&[u8]> = raw.chunks(max_records * 4).collect();
        let mut sent = 0usize;
        let mut consumed = 0usize;
        let mut stop_sent = false;
        let mut started = false;
        let frame = |seq: usize, body: &[u8]| {
            let mut f = Vec::with_capacity(5 + body.len());
            f.push(CHUNK);
            f.extend_from_slice(&((seq & 0xffff) as u16).to_le_bytes());
            f.extend_from_slice(&((body.len() / 4) as u16).to_le_bytes());
            f.extend_from_slice(body);
            f
        };
        loop {
            while sent < chunks.len() && sent - consumed < window {
                ws.send(Message::binary(frame(sent, chunks[sent]))).await.expect("send");
                sent += 1;
            }
            if sent == chunks.len() && !stop_sent {
                ws.send(Message::binary(vec![STOP])).await.expect("send");
                stop_sent = true;
            }
            if !started {
                ws.send(Message::binary(vec![START])).await.expect("send");
                started = true;
            }
            let msg = ws.next().await.expect("open").expect("frame");
            let Message::Binary(b) = msg else { continue };
            match b[0] {
                ACK => {
                    consumed = u32::from_le_bytes([b[1], b[2], b[3], b[4]]) as usize;
                    if mid.is_none() && consumed * 2 >= chunks.len() {
                        mid = Some((std::time::Instant::now(), cpu_ms()));
                    }
                }
                DONE => {
                    let records = u32::from_le_bytes([b[3], b[4], b[5], b[6]]);
                    let _ = ws.close(None).await;
                    let (c_end, t_end) = (cpu_ms(), std::time::Instant::now());
                    let (tm, cm) = mid.unwrap_or((t1, c0));
                    let times = StreamTimes {
                        connect_ms,
                        play_ms: (t_end - t1).as_secs_f64() * 1000.0,
                        play_cpu_ms: c_end - c0,
                        steady_ms: (t_end - tm).as_secs_f64() * 1000.0,
                        steady_cpu_ms: c_end - cm,
                        done: b.to_vec(),
                    };
                    return (StreamSummary { records, status: b[1] }, times);
                }
                ERROR => panic!("bridge error {}", b[1]),
                _ => {}
            }
        }
    })
}
