# Browser probe: what the phone gets over plain http and over HTTPS

A single page that runs 16 checks for the features the Living Picture app
could use, shows them, and posts the results back to the server that served
it. `serve.py` serves it over HTTPS with the LAN certificate, or over plain
http for comparison, and sends the cross-origin isolation headers that
threads need.

```sh
python3 serve.py --cert ~/.config/lp/lego/certificates/_.lp.<domain>.crt \
                 --key  ~/.config/lp/lego/certificates/_.lp.<domain>.key   # https://mac.lp.<domain>:8443/
python3 serve.py --http                                                     # http://<the Mac's LAN address>:8080/
```

Each report is appended to `results.jsonl` (ignored by git: it holds the
browser's user agent and LAN address) and printed as a summary line.

## Results, 2026-12-04

An iPhone on iOS 27.2.1 (Safari's user agent freezes the version at 18.7),
Safari and Chrome, against the Mac on the home WiFi:

| Check | https, Safari and Chrome | plain http, Safari and Chrome |
|---|---|---|
| Secure context; cross-origin isolated | yes | no |
| WebAssembly; SIMD | yes | yes |
| Threads (SharedArrayBuffer, shared WebAssembly memory) | yes | no |
| Web Worker | yes | yes |
| `crypto.subtle`; `crypto.randomUUID` | yes | no |
| WebGPU adapter | yes (Apple) | no |
| Service worker | yes | no |
| Private file system (OPFS) | yes | no |
| Persistent storage | refused (quota 39 GB) | no |
| IndexedDB | yes | yes |
| Clipboard; share sheet; screen wake lock | yes | no |

The certificate chain (`*.lp.<domain>` → YE1 → Root YE → ISRG Root X2) was
accepted without a warning. Chrome and Safari give identical answers, since
both use WebKit on iOS. WebAssembly runs, so the phone is not in Lockdown
Mode, or Lockdown Mode doesn't block this site. `PLAN.md` §6 draws the
conclusions.
