#!/bin/sh
# Copies the benchmark to ~/lp-bench on a Pi: deploy.sh <ssh host>
set -e
cd "$(dirname "$0")"
host=${1:?usage: deploy.sh <ssh host>}
ssh "$host" 'mkdir -p ~/lp-bench'
scp -q dist/bench.mjs run.py mock_bridge.py protocol.py "$host:lp-bench/"
scp -q dist/lp-bench-armv6 "$host:lp-bench/lp-bench"
echo "deployed to $host:~/lp-bench"
