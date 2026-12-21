#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
project="${KANIVET_SOURCE:-target/planning-source}"
if [ ! -d "$project" ]; then project=..;fi
revision=$(node -p "require('./parity/reference.json').revision")
mkdir -p target
# Keep an exact checkout even when upstream removes a file.
stage=$(mktemp -d "$PWD/target/reference.XXXXXX")
git -C "$project" archive "$revision" frontend | tar -xf - -C "$stage" --strip-components=1
if [ -d target/reference ]; then
  if cmp -s target/reference/package-lock.json "$stage/package-lock.json" && test -x target/reference/node_modules/.bin/vite; then
    mv target/reference/node_modules "$stage/"
  fi
  previous=$(mktemp -d "$PWD/target/previous-reference.XXXXXX")
  mv target/reference "$previous/source"
fi
mv "$stage" target/reference
cp parity/{fixture.json,reference.tsx} target/reference/
node parity/sidebar.cjs
cd target/reference
if ! test -x node_modules/.bin/vite; then
  npm ci --prefer-offline --registry=https://registry.npmjs.org --ignore-scripts --no-audit --no-fund
fi
printf '%s\n' '<!doctype html><html data-chrome="inset"><head><meta charset="utf-8"></head><body><div id="root"></div><script type="module" src="/reference.tsx"></script></body></html>' >index.html
node_modules/.bin/vite build --logLevel warn
