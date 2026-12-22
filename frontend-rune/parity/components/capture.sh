#!/bin/bash
# Keep audit-only attributes away from the original screenshots and the installed app.
set -euo pipefail
cd "$(dirname "$0")/../.."
source_dir="${KANIVET_SOURCE:-target/planning-source}"
if [ ! -d "$source_dir" ]; then source_dir=..; fi
revision=$(node -p "require('./parity/reference.json').revision")
deps="$PWD/target/reference/node_modules"
if [ ! -x "$deps/.bin/vite" ]; then echo "Run the matching parity/run.sh first" >&2; exit 1; fi
exe="${ELECTRON_BIN:-$PWD/../frontend/node_modules/.bin/electron}"
test -x "$exe"
export KANIVET_AUDIT_DIR
KANIVET_AUDIT_DIR=$(mktemp -d "$PWD/target/trace.XXXXXX")
ref="$KANIVET_AUDIT_DIR/target/reference"
mkdir -p "$ref" "$KANIVET_AUDIT_DIR/parity"
printf 'Staging in %s\n' "$KANIVET_AUDIT_DIR"
git -C "$source_dir" archive "$revision" frontend | tar -xf - -C "$ref" --strip-components=1
cmp target/reference/package-lock.json "$ref/package-lock.json"
cp parity/{fixture.json,reference.tsx,desktop-fixture.tsx} target/reference/index.html "$ref/"
ln -s "$deps" "$ref/node_modules"
cp parity/{png-profile.cjs,action-set.json,paired.json} "$KANIVET_AUDIT_DIR/parity/"
env -u KANIVET_AUDIT_DIR node parity/components/audit.cjs
node parity/controls.cjs
node parity/components/inventory.cjs --instrument
node parity/components/trace.cjs
(cd "$ref" && node_modules/.bin/vite build --logLevel warn)
for mode in --operations --all; do
  "$exe" --force-color-profile=srgb --num-raster-threads=1 "$KANIVET_AUDIT_DIR/parity/actions.cjs" "$mode"
done
"$exe" parity/components/measure.cjs
node parity/components/report.cjs
"$exe" parity/components/test-report.cjs
echo "Component captures complete"
