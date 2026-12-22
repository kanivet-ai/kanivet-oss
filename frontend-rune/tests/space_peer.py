#!/usr/bin/env python3
"""A local Herdr peer for integration::live. Never starts an actual terminal."""
import base64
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
sessions = json.loads(state.read_text()) if state.exists() else []
if req["method"] == "terminal.list":
    result = {"terminals": sessions, "machines": [{"name": "fixture-remote", "state": "online"}]}
elif req["method"] == "machine.exec":
    argv = params["argv"]
    assert params["on"] is None and argv[:2] == ["sh", "-c"]
    assert {"claude", "codex", "agent", "kiro-cli", "omp"} <= set(argv[4:])
    assert "--no-daemon" not in argv and len(argv[4:]) == 19
    if params["timeout"] == 12:
        assert argv[3] == "sh" and "-lic" in argv[2] and "fish)" in argv[2]
        assert "kanivet-check-complete" in argv[2] and "unalias" in argv[2]
        if len(sessions) > 1:
            output = b"kanivet-has:claude\n"
        else:
            output = b"profile bannerkanivet-has:codex\r\n\r\nkanivet-check-complete\r\nclaude\n"
    else:
        assert len(sessions) > 1 and params["timeout"] == 5 and argv[3] == "kanivet"
        output = b"agent\nkanivet-check-complete\n"
    result = {"code": 0, "timed_out": False, "stdout": base64.b64encode(output).decode()}
elif req["method"] == "terminal.run" and params["on"] == "fixture-remote":
    assert len(sessions) == 2 and params["cwd"] is None
    assert params["labels"]["kanivet.spaceName"] == "Remote fixture"
    assert params["keep"] and not params["argv"]
    result = {"address": "fixture-remote/t3", "cwd": "/remote", "labels": params["labels"], "keep": True}
    sessions.append(result)
    state.write_text(json.dumps(sessions))
elif req["method"] == "terminal.run":
    labels = params["labels"]
    assert params["on"] is None and params["no_parent"] and not params["wait"]
    assert labels["kanivet.spaceName"] == "Persistent fixture"
    if not sessions:
        assert params["keep"] and not params["argv"] and params["cwd"] == str(Path.home())
        assert labels["herdr.space"] == labels["kanivet.space"] and labels["herdr.tab"]
        result = {"address": "t1", "cwd": params["cwd"], "foreground": {"name": "zsh", "cwd": "/fixture"}}
    else:
        assert len(sessions) == 1 and params["cwd"] == "/fixture"
        assert labels["kanivet.space"] == sessions[0]["labels"]["kanivet.space"]
        assert not params["keep"] and "herdr.space" not in labels and "herdr.tab" not in labels
        assert labels["kanivet.program"] == "codex"
        argv = params["argv"]
        assert argv[:2] == ["sh", "-c"] and argv[3:] == ["sh", "codex", "--no-daemon"]
        assert "-lic" in argv[2] and "exec" in argv[2] and "codex" not in argv[2]
        result = {"address": "t2", "cwd": params["cwd"], "status": {"state": "working", "app": "codex"}}
    result.update(labels=labels, keep=params["keep"])
    sessions.append(result)
    state.write_text(json.dumps(sessions))
elif req["method"] in ("terminal.label", "terminal.keep"):
    assert params["terminal"] == "t1"
    if req["method"] == "terminal.label":
        assert set(params["labels"]) in ({"herdr.pinned"}, {"kanivet.title"})
        sessions[0]["labels"].update(params["labels"])
    else:
        assert isinstance(params["keep"], bool)
        sessions[0]["keep"] = params["keep"]
    result = sessions[0]
    state.write_text(json.dumps(sessions))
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
