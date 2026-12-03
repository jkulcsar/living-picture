#!/usr/bin/env python3
"""A stand-in for the Pi bridge: speaks its protocol, "plays" each chunk for n / rate
seconds and ACKs it, then reports DONE. Touches no GPIO.

    python3 mock_bridge.py [port] [records_per_second]
"""
from __future__ import annotations

import asyncio
import sys

try:
    from websockets.asyncio.server import serve  # websockets >= 13
except ImportError:  # pragma: no cover - older websockets
    from websockets import serve  # type: ignore

import protocol as P

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8799
RATE = float(sys.argv[2]) if len(sys.argv) > 2 else 5000.0


async def handler(ws, *_):
    await ws.send(P.hello(3, 1024, 6, 30))
    queue: list[int] = []
    wake = asyncio.Event()
    stopped = False
    played = 0

    async def player() -> None:
        nonlocal played
        consumed = 0
        while True:
            if queue:
                n = queue.pop(0)
                await asyncio.sleep(n / RATE)
                consumed += 1
                played += n
                await ws.send(P.ack(consumed))
            elif stopped:
                await ws.send(P.done(P.COMPLETED, True, played, int(played / RATE * 1e6), [0, 0, 0], [0, 0, 0]))
                return
            else:
                wake.clear()
                await wake.wait()

    task = None
    try:
        async for frame in ws:
            kind = frame[0]
            if kind == P.CHUNK:
                queue.append(int.from_bytes(frame[3:5], "little"))
                wake.set()
            elif kind == P.START and task is None:
                task = asyncio.create_task(player())
            elif kind == P.STOP:
                stopped = True
                wake.set()
    finally:
        if task:
            task.cancel()


async def main() -> None:
    async with serve(handler, "127.0.0.1", PORT, max_size=None):
        print(f"mock bridge on {PORT} at {RATE:.0f} records/s", flush=True)
        await asyncio.Future()


if __name__ == "__main__":
    asyncio.run(main())
