#!/usr/bin/env bash
# Builds the installable app at the repository root (served by GitHub Pages from main, folder "/ (root)"),
# like Letter Call. Sources: src/ (Rust) and web/ (page shell); icons/ and fonts/ are served as they are.
# Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.130
# Optional (shrinks the app by ~45 %): npm install -g binaryen
set -euo pipefail
cd "$(dirname "$0")"
cargo test --quiet
cargo build --release --target wasm32-unknown-unknown
rm -rf pkg
wasm-bindgen --target web --no-typescript --out-dir pkg target/wasm32-unknown-unknown/release/energy_balance.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz --strip-debug --strip-producers --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue pkg/energy_balance_bg.wasm -o pkg/energy_balance_bg.wasm
fi
cp web/style.css web/manifest.webmanifest .
touch .nojekyll
V=$(cat pkg/* style.css web/index.html web/sw.js web/manifest.webmanifest icons/* | sha256sum | cut -c1-10)
sed "s/__V__/$V/g" web/index.html > index.html
ASSETS=$( (echo ./; echo ./index.html; echo ./manifest.webmanifest; echo ./style.css; find ./pkg ./icons ./fonts -type f | sort) | sed 's/.*/"&"/' | paste -sd, )
# The Ciqual food table (tools/ciqual.py): cached apart, under its own version, so an app update does not fetch it again.
DATA_FILES=$(find ./data -maxdepth 1 -name 'ciqual-*.json' 2>/dev/null | sort || true)
DV=$( (echo none; [ -z "$DATA_FILES" ] || cat $DATA_FILES) | sha256sum | cut -c1-10)
DATA=$(printf '%s\n' $DATA_FILES | sed '/^$/d; s/.*/"&"/' | paste -sd, )
sed -e "s/__VERSION__/$V/" -e "s/__DATA_VERSION__/$DV/" -e "s|__ASSETS__|[$ASSETS]|" -e "s|__DATA__|[$DATA]|" web/sw.js > sw.js
echo "built version $V: wasm $(du -k pkg/energy_balance_bg.wasm | cut -f1) KB; data $DV: $(echo $DATA_FILES | wc -w) Ciqual files"
