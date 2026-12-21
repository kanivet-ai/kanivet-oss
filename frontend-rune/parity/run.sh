#!/bin/bash
# Capture both renderers, generate the evidence and exercise the local HTML viewer.
set -euo pipefail
cd "$(dirname "$0")/.."
if test -x target/toolchain/bin/cargo;then
  export PATH="$PWD/target/toolchain/bin:$PATH" CARGO_HOME="$PWD/target/cargo-home"
fi
exe="${ELECTRON_BIN:-../frontend/node_modules/.bin/electron}"
test -x "$exe" || { echo "Set ELECTRON_BIN to Electron 28.3.3" >&2; exit 1; }
node parity/check-main.cjs
./parity/build-reference.sh
"$exe" --force-color-profile=srgb --num-raster-threads=1 parity/capture.cjs {logs,picker,pods,detail,split,stack}-{dark,light}{,-compact}
"$exe" --force-color-profile=srgb --num-raster-threads=1 parity/capture.cjs {logs,picker,pods,detail,split,stack}-{dark,light}{,-compact}-repeat
cargo build --locked --release --bin kanivet-workspace
"$exe" parity/compare.cjs
"$exe" parity/test-viewer.cjs
python3 parity/typography.py
"$exe" --force-color-profile=srgb --num-raster-threads=1 parity/actions.cjs --all
cargo test --locked --release --bin kanivet-workspace compare_electron_exports -- --ignored
python3 parity/actions.py
python3 parity/keyboard.py
"$exe" --force-color-profile=srgb --num-raster-threads=1 parity/actions.cjs --operations
KANIVET_NATIVE_BIN=target/release/kanivet-workspace python3 parity/operations.py
"$exe" --force-color-profile=srgb parity/pixels.cjs
"$exe" parity/test-pixels.cjs
if test "${1:-}" = --strict;then
  node -e 'if(require("./target/pixel-review/results.json").summary.changed || require("./target/parity/report.json").results.some(r=>!r.pass))process.exit(1)'
fi
