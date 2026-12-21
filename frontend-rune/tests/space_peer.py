#!/usr/bin/env python3
"""A local Herdr peer for integration::live. Never starts an actual terminal."""
import json
import os
from pathlib import Path
import struct
import sys

assert sys.argv[1:] == ["connect"]
assert "KANIVET_SESSION_SECRET" not in os.environ
state = Path.home() / "fixture-space.json"
reader, writer = sys.stdin.buffer, sys.stdout.buffer
header = struct.Struct("<IBI")


def read():
    raw = reader.read(header.size)
    if not raw:
        sys.exit(0)
    channel, kind, size = header.unpack(raw)
    assert size <= 1 << 20
    return channel, kind, reader.read(size)


def send(channel, body):
    writer.write(header.pack(channel, 0, len(body)) + body)
    writer.flush()


hello = json.loads(reader.readline())
assert hello["method"] == "hello" and hello["params"]["framed"]
writer.write(b'{"jsonrpc":"2.0","id":0,"result":{"framed":true}}\n')
writer.flush()
channel, kind, body = read()
assert channel == kind == 0
req = json.loads(body)
params = req["params"]
if req["method"] == "terminal.list":
    result = {"terminals": [json.loads(state.read_text())] if state.exists() else []}
elif req["method"] == "terminal.run":
    assert params["keep"] and not params["argv"]
    assert params["labels"]["kanivet.spaceName"] == "Persistent fixture"
    result = {"address": "t1", "cwd": "/fixture", "labels": params["labels"]}
    state.write_text(json.dumps(result))
else:
    assert req["method"] == "terminal.attach" and params["terminal"] == "t1"
    result = {"channel": 9}
    send(9, b"Space ready\r\n")
send(0, json.dumps({"id": req["id"], "result": result}).encode())
credit = 0
dims = None
received = bytearray()
while True:
    channel, kind, body = read()
    assert channel == 9
    if kind == 1:
        credit += struct.unpack("<I", body)[0]
    elif kind == 3:
        dims = struct.unpack("<HH", body)
        assert all(dims)
    else:
        assert kind == 0
        received.extend(body)
        if b"\r" in received:
            assert credit > 0 and dims
            send(9, b"Echo " + received + b"\n")
            received.clear()
