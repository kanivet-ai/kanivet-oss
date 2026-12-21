#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ -x target/toolchain/bin/cargo ]; then
  export PATH="$PWD/target/toolchain/bin:$PATH" CARGO_HOME="$PWD/target/cargo-home"
fi
mkdir -p target/workspace/deps
source="$PWD/target/planning-source/backend"
if [ ! -f "$source/go.mod" ];then source="$PWD/../backend";fi
root="$PWD"
(cd "$source" && GOCACHE="$root/target/go-cache" go build -mod=readonly -trimpath -o "$root/target/workspace/fixture-kubelet" "$root/tests/kubelet.go")
test -x target/workspace/kanivet-service || { echo "Run package-workspace.sh first";exit 1; }
cargo test --release --locked --bin kanivet-workspace --no-run --message-format=json-render-diagnostics >target/workspace/tests.jsonl
bin=$(python3 -c 'import json; print(next(v["executable"] for v in map(json.loads,open("target/workspace/tests.jsonl")) if v.get("executable")))')
# The test runtime locates its backend one level above deps.
install -m 755 "$bin" target/workspace/deps/kanivet_workspace
python3 tests/control_plane.py target/workspace/deps/kanivet_workspace
