#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p target/readonly
temp=$(mktemp -d "$PWD/target/readonly/electron-XXXXXX")
trap 'rm -rf -- "$temp"' EXIT
exe="${ELECTRON_BIN:-$PWD/../frontend/node_modules/.bin/electron}"
test -x "$exe"
env -i HOME="$temp" TMPDIR="$temp" LANG=en_US.UTF-8 PATH="$PATH" KANIVET_READONLY_TMP="$temp" \
  "$exe" --force-color-profile=srgb --num-raster-threads=1 parity/readonly/electron.cjs "$@"
