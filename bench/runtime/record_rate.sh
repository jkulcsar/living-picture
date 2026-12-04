#!/bin/bash
# The record-rate test (PLAN.md S4a, item 1), run from the Mac:
#
#   bench/runtime/record_rate.sh <ssh host> smoke   # 400,000 records, about 2 minutes
#   bench/runtime/record_rate.sh <ssh host> full    # the whole 42-minute drawing
#   NICE=10 PROTO=http bench/runtime/record_rate.sh ...  # web server and stream client at nice 10;
#                                                        # plain http instead of https
#   BRIDGE_RT=1 ...   # the bridge copy at real-time priority (SCHED_FIFO 50, via sudo chrt)
#
# On the Pi, the stream client plays the benchmark's drawing (1/8
# microsteps, two motors) through the bridge, while the HTTPS test server
# answers. The bridge is this repository's copy (pi/bridge, which logs how
# much motion is queued at each wave hand-over), run from ~/lp-bench on port
# 8766 with the installed bridge's configuration; the installed bridge
# (port 8765) stays idle and untouched.
# From the Mac: a status request every second, each on a new connection
# (a TLS handshake each time, the worst case), and at intervals a 5 MB
# download and a 5 MB upload, written to the SD card and synced. vmstat logs
# the CPU every 5 s. The bridge's log gives its build load and the least
# motion queued at a hand-over (near zero means close to an underrun).
# Results land in bench/runtime/results-rate/<mode>-<time>/.
set -euo pipefail
cd "$(dirname "$0")"
host=${1:?usage: record_rate.sh <ssh host> smoke|full}
mode=${2:?usage: record_rate.sh <ssh host> smoke|full}
case $mode in
  smoke) count=400000; big_every=40; up_every=60 ;;
  full) count=100000000; big_every=600; up_every=600 ;;
  *) echo "mode must be smoke or full" >&2; exit 2 ;;
esac
nice=${NICE:-0}
proto=${PROTO:-https}
tls=$([ "$proto" = https ] && echo 1 || echo 0)
rt=${BRIDGE_RT:-0}
out=results-rate/$mode-$proto-nice$nice$([ "$rt" = 1 ] && echo -rt)-$(date +%Y%m%d-%H%M%S)
mkdir -p "$out"
ctl=$(mktemp -u /tmp/rr-ssh.XXXXXX)
ssh_opts=(-o ControlMaster=auto -o ControlPath="$ctl" -o ControlPersist=120)
pi() { ssh "${ssh_opts[@]}" "$host" "$@"; }
addr=$(ssh -G "$host" | awk '/^hostname /{print $2}')

export PATH="$HOME/.cargo/bin:$PATH"
(cd rust && cargo zigbuild --release -q --target arm-unknown-linux-gnueabihf.2.36)
pi 'mkdir -p ~/lp-bench'
scp -q -o ControlPath="$ctl" rust/target/arm-unknown-linux-gnueabihf/release/lp-bench "$host:lp-bench/lp-bench-rr"
pi 'mkdir -p ~/lp-bench/bridge'
scp -q -o ControlPath="$ctl" ../../pi/bridge/bridge.py ../../pi/bridge/waves.py ../../pi/bridge/protocol.py "$host:lp-bench/bridge/"
head -c 5242880 /dev/urandom > "$out/up5.bin"

echo "== the Pi"
pi 'uname -m; uptime; systemctl is-active pigpiod retraject-bridge; vcgencmd measure_temp 2>/dev/null || true' | tee "$out/pi.txt"
pi 'cd ~/lp-bench && [ -s records.bin ] || ./lp-bench-rr encode 200 300 records.bin' | tee -a "$out/pi.txt"

echo "== start: server, vmstat, stream ($count records)"
start=$(pi 'date "+%Y-%m-%d %H:%M:%S"')
pi 'cd ~/lp-bench && rm -f stream.json serve.log vmstat.log upload.bin bridge.log
    nohup python3 bridge/bridge.py --config /etc/retraject-bridge.toml --port 8766 > bridge.log 2>&1 &
    echo $! > bridge.pid
    for i in $(seq 1 30); do grep -q listening bridge.log && break; sleep 1; done
    grep listening bridge.log
    if [ '"$rt"' = 1 ]; then
      sudo -n chrt -a -f -p 50 "$(cat bridge.pid)" && chrt -p "$(cat bridge.pid)"
    fi
    nohup nice -n '"$nice"' ./lp-bench-rr serve-load 0.0.0.0 8443 '"$tls"' 5 . > serve.log 2>&1 &
    echo $! > serve.pid
    nohup vmstat -n 5 > vmstat.log 2>&1 &
    echo $! > vmstat.pid
    sleep 2
    nohup nice -n '"$nice"' sh -c "./lp-bench-rr rate-stream ws://127.0.0.1:8766 records.bin '"$count"' > stream.json 2> stream.err" > /dev/null 2>&1 &
    echo started'
url=$proto://$addr:8443
t0=$(date +%s)
next_big=$((big_every / 2)); next_up=$up_every; next_check=30
: > "$out/status.txt"
while :; do
  now=$(($(date +%s) - t0))
  curl -sk --max-time 10 -o /dev/null -w "$now %{http_code} %{time_connect} %{time_appconnect} %{time_total}\n" \
    "$url/api/status" >> "$out/status.txt" || echo "$now fail" >> "$out/status.txt"
  if (( now >= next_big )); then
    next_big=$((next_big + big_every))
    curl -sk --max-time 120 -o /dev/null -w "$now big %{http_code} %{size_download} %{time_total}\n" "$url/big" \
      | tee -a "$out/transfers.txt" &
  fi
  if (( now >= next_up )); then
    next_up=$((next_up + up_every))
    curl -sk --max-time 120 --data-binary @"$out/up5.bin" -H 'content-type: application/octet-stream' \
      -o /dev/null -w "$now upload %{http_code} %{size_upload} %{time_total}\n" "$url/upload" \
      | tee -a "$out/transfers.txt" &
  fi
  if (( now >= next_check )); then
    next_check=$((now + 30))
    if pi '[ -s ~/lp-bench/stream.json ] || ! pgrep -f "lp-bench-rr rate-strea[m]" > /dev/null'; then
      break
    fi
  fi
  sleep 1
done
wait

echo "== results"
curl -sk "$url/stats" > "$out/serve-stats.json" || true
# By process id: a name pattern can match this ssh command's own shell, and
# "bridge/bridge.py" also matches the installed /opt/retraject-bridge/bridge.py.
pi 'cd ~/lp-bench && for f in serve.pid bridge.pid vmstat.pid; do [ -s $f ] && kill "$(cat $f)"; rm -f $f; done; true'
pi 'cd ~/lp-bench && cat stream.json; cat stream.err >&2' > "$out/stream.json" || true
pi 'cat ~/lp-bench/vmstat.log' > "$out/vmstat.txt"
pi 'cat ~/lp-bench/bridge.log' > "$out/bridge.log" || true
pi 'vcgencmd measure_temp 2>/dev/null; vcgencmd get_throttled 2>/dev/null' >> "$out/pi.txt" || true
ssh -o ControlPath="$ctl" -O exit "$host" 2>/dev/null || true
rm -f "$out/up5.bin"
cat "$out/stream.json"
grep -E 'underrun|busiest|waves of|least motion|run (completed|underrun|fault)' "$out/bridge.log" || true
grep -c 'thin hand-over' "$out/bridge.log" || true
cat "$out/transfers.txt" 2>/dev/null || true
echo "results in bench/runtime/$out"
