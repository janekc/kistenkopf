#!/usr/bin/env sh
# Build the WebAssembly version into web/dist/ (serve that folder over HTTP).
set -eu
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown
rm -rf web/dist
mkdir -p web/dist
cp web/index.html web/mq_js_bundle.js web/dist/
cp target/wasm32-unknown-unknown/release/boxhead.wasm web/dist/
if [ -d assets/sfx ]; then
    cp -r assets/sfx web/dist/sfx
else
    echo "note: assets/sfx missing (run tools/convert_sfx.sh); using synthesised sounds"
fi
echo "done: serve web/dist, e.g. python3 -m http.server -d web/dist 8080"
