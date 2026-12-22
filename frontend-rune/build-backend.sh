#!/bin/sh
set -eu
cd "$(dirname "$0")"
source_dir="${KANIVET_BACKEND_SOURCE:-../backend}"
test -f "$source_dir/go.mod" || { echo "Set KANIVET_BACKEND_SOURCE to Kanivet's backend directory" >&2; exit 1; }
mkdir -p target
out="$PWD/target"
export GOCACHE="$out/go-cache"
stage=$(mktemp -d "$out/build.XXXXXX")
trap 'python3 -c "import shutil,sys; shutil.rmtree(sys.argv[1])" "$stage"' EXIT
cp "$source_dir/go.mod" "$source_dir/go.sum" "$stage/"
cp -R "$source_dir/internal" "$stage/"
cp backend/*.go "$stage/"
# Keep the native experiment's database and search cache separate from Electron.
python3 - "$stage" <<'PY'
from pathlib import Path
import sys
for file in ['db/database.go','search/service.go']:
    p = Path(sys.argv[1]) / 'internal' / file
    src = p.read_text()
    if '".kanivet"' not in src:
        raise SystemExit('Check data paths in ' + file)
    p.write_text(src.replace('".kanivet"', '".kanivet-workspace-actions"'))
PY
(cd "$stage" && go test -mod=readonly -tags production -trimpath -run '^Test(Argo|CNPG|GitOps|MCP|LogReview|VCluster)' .)
(cd "$stage" && go build -mod=readonly -tags production -trimpath -ldflags="-s -w" -o "${KANIVET_BACKEND_OUT:-$out/kanivet-readonly}" .)
