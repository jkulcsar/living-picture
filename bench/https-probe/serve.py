#!/usr/bin/env python3
"""Serves the browser probe over HTTPS (or plain http) and collects what each browser reports.

    python3 serve.py --cert CRT --key KEY [--port 8443]   # https://mac.lp.<domain>:8443/
    python3 serve.py --http [--port 8080]                  # http://<LAN address>:8080/, for comparison

Every response carries the cross-origin isolation headers (COOP/COEP), which threads in
WebAssembly need besides a secure context. Each browser's results are appended to
results.jsonl next to this script and printed as one summary line.
"""
import argparse
import datetime
import http.server
import json
import os
import ssl

HERE = os.path.dirname(os.path.abspath(__file__))
RESULTS = os.path.join(HERE, "results.jsonl")


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=HERE, **kwargs)

    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cross-Origin-Resource-Policy", "same-origin")
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_GET(self):
        if self.path.split("?")[0] in ("/results.jsonl", "/serve.py"):
            self.send_error(404)
            return
        super().do_GET()

    def do_POST(self):
        if self.path != "/report":
            self.send_error(404)
            return
        n = int(self.headers.get("content-length", "0"))
        if not 0 < n <= 65536:
            self.send_error(413)
            return
        try:
            report = json.loads(self.rfile.read(n))
        except ValueError:
            self.send_error(400)
            return
        report["peer"] = self.client_address[0]
        report["received"] = datetime.datetime.now().isoformat(timespec="seconds")
        with open(RESULTS, "a") as f:
            f.write(json.dumps(report) + "\n")
        yes = [r["name"] for r in report.get("results", []) if r.get("ok")]
        no = [r["name"] for r in report.get("results", []) if not r.get("ok")]
        print(f"report from {report['peer']}: {len(yes)} yes, {len(no)} no; no: {no}", flush=True)
        self.send_response(204)
        self.end_headers()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--cert")
    ap.add_argument("--key")
    ap.add_argument("--http", action="store_true", help="plain http, for comparison")
    ap.add_argument("--port", type=int)
    a = ap.parse_args()
    port = a.port or (8080 if a.http else 8443)
    server = http.server.ThreadingHTTPServer(("0.0.0.0", port), Handler)
    if not a.http:
        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        ctx.minimum_version = ssl.TLSVersion.TLSv1_2
        ctx.load_cert_chain(a.cert, a.key)
        server.socket = ctx.wrap_socket(server.socket, server_side=True)
    print(f"serving {'http' if a.http else 'https'} on port {port}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
