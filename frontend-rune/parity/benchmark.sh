#!/bin/bash
# Wall times cover updates and layout without presentation. The optional
# process comparison requires macOS and the isolated staged reference.
set -euo pipefail
cd "$(dirname "$0")/.."
if test -x target/toolchain/bin/cargo;then
  export PATH="$PWD/target/toolchain/bin:$PATH" CARGO_HOME="$PWD/target/cargo-home"
fi
mkdir -p target/perf
cargo test --release --locked --bin kanivet-workspace --no-run --message-format=json-render-diagnostics >target/perf/test-binary.jsonl
bin=$(python3 -c 'import json; print(next(v["executable"] for v in map(json.loads,open("target/perf/test-binary.jsonl")) if v.get("executable")))')
for r in 1 2 3 4 5; do
  "$bin" --ignored --exact benchmark::response --nocapture >"target/bench-after-$r.log"
done
python3 parity/summary.py
if [[ "${1:-}" == "--processes" ]];then
  node parity/check-main.cjs
  ./parity/build-reference.sh
  if [[ -z "${KANIVET_NATIVE_BIN:-}" ]];then
    cargo build --release --locked --bin kanivet-workspace
  fi
  sysctl -n machdep.cpu.brand_string hw.memsize hw.ncpu >target/perf-host.txt
  python3 parity/processes.py
  python3 parity/summary.py --processes
fi
