#!/usr/bin/env bash
# Builds the installable app into docs/ (served by GitHub Pages from the main branch, /docs folder).
# Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.130
set -euo pipefail
cd "$(dirname "$0")"
cargo test --quiet
cargo build --release --target wasm32-unknown-unknown
rm -rf docs && mkdir -p docs
wasm-bindgen --target web --no-typescript --out-dir docs/pkg target/wasm32-unknown-unknown/release/energy_balance.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz --strip-debug --strip-producers --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue \
    docs/pkg/energy_balance_bg.wasm -o docs/pkg/energy_balance_bg.wasm
fi
cp -r web/style.css web/manifest.webmanifest web/icons web/fonts docs/
touch docs/.nojekyll
V=$(cat docs/pkg/* docs/style.css web/index.html web/sw.js | sha256sum | cut -c1-10)
sed "s/__V__/$V/g" web/index.html > docs/index.html
ASSETS=$( (echo ./; cd docs && find . -type f ! -name sw.js ! -name .nojekyll | sort) | sed 's/.*/"&"/' | paste -sd, )
sed -e "s/__VERSION__/$V/" -e "s|__ASSETS__|[$ASSETS]|" web/sw.js > docs/sw.js
echo "built docs/ version $V: $(du -sh docs | cut -f1), wasm $(du -k docs/pkg/energy_balance_bg.wasm | cut -f1) KB"
