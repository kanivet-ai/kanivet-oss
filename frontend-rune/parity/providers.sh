#!/bin/bash
# Inject network-free providers in a separate build, without a runtime test flag.
set -euo pipefail
cd "$(dirname "$0")/.."
if test -x target/toolchain/bin/cargo;then
  export PATH="$PWD/target/toolchain/bin:$PATH" CARGO_HOME="$PWD/target/cargo-home"
fi
mkdir -p target
stage=$(mktemp -d "$PWD/target/providers.XXXXXX")
trap 'python3 -c "import shutil,sys;shutil.rmtree(sys.argv[1])" "$stage"' EXIT
source=target/planning-source/backend
if ! test -f "$source/go.mod";then source=../backend;fi
cp "$source/go.mod" "$source/go.sum" "$stage/"
cp -R "$source/internal" "$stage/"
cp backend/*.go tests/providers/server/provider_server.go "$stage/"
cp tests/providers/handlers/provider_fixture.go "$stage/internal/websocket/handlers/"
python3 - "$stage/main.go" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
s=p.read_text()
a=s.index('discovery := cloud.NewService')
b=s.index('defer reports(',a)
s=s[:a]+'''fixtures(r.Group("/api/v1"))
        sockets.RegisterHandler("cloud.discover",handlers.FixtureDiscovery())
        '''+s[b:]
s=s.replace('"github.com/kanivet/backend/internal/cloud"','').replace('r.GET("/api/v1/clusters", h.ListClusters)','')
assert 'cloud.New' not in s and 'h.ListClusters' not in s
p.write_text(s)
PY
export GOCACHE="$PWD/target/go-cache"
(cd "$stage" && go build -mod=readonly -tags production -trimpath -o kanivet-service .)
cargo test --release --locked --bin kanivet-workspace --no-run --message-format=json-render-diagnostics >"$stage/tests.jsonl"
bin=$(python3 -c 'import json,sys; print(next(v["executable"] for v in map(json.loads,open(sys.argv[1])) if v.get("executable")))' "$stage/tests.jsonl")
mkdir "$stage/deps" "$stage/home"
install -m 755 "$bin" "$stage/deps/workspace"
cd "$stage"
env -i HOME="$stage/home" KUBECONFIG="$stage/home/unused" PATH="/usr/bin:/bin" KANIVET_PROVIDER_TEST=1 ./deps/workspace --ignored --exact integration::providers --nocapture
