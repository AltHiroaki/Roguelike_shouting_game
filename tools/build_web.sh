#!/usr/bin/env bash
# 公開用のファイル一式を dist/ に作る。中身をそのまま静的サイトとして置けば動く。
#   tools/build_web.sh && python3 -m http.server -d dist 8000
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --locked --target wasm32-unknown-unknown -p arena-client

rm -rf dist
mkdir -p dist
cp index.html style.css script.js dist/
cp -r web/play dist/play
wasm=target/wasm32-unknown-unknown/release/vector-arena.wasm
if command -v wasm-opt >/dev/null; then
	wasm-opt -O3 --all-features "$wasm" -o dist/play/vector-arena.wasm
else
	cp "$wasm" dist/play/vector-arena.wasm
fi

# 更新後に、ブラウザに残った古いファイルと新しいファイルが混ざらないようにする
stamp=$(cat dist/play/vector-arena.wasm dist/play/*.js dist/play/*.css | sha256sum | cut -c1-10)
sed -i.bak -E "s/(src|href)=\"([^\"]+\.(js|css))\"/\1=\"\2?v=$stamp\"/" dist/play/index.html
sed -i.bak "s/vector-arena\.wasm/vector-arena.wasm?v=$stamp/" dist/play/bridge.js
rm dist/play/*.bak
du -sh dist/play/vector-arena.wasm
