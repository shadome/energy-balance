// Renders tools/icon.svg into the PNG icons in web/icons. Run: node tools/make_icons.js
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');
const svg = fs.readFileSync(path.join(__dirname, 'icon.svg'), 'utf8').replace(/<!--.*?-->/s, '');
const out = path.join(__dirname, '..', 'web', 'icons');
const page = (size, maskable) => `<html><body style="margin:0;background:transparent">
  <div style="width:${size}px;height:${size}px;background:#161826;border-radius:${maskable ? 0 : size * 0.2}px;display:grid;place-items:center">
  <div style="width:${size * (maskable ? 0.72 : 0.92)}px;height:${size * (maskable ? 0.72 : 0.92)}px">${svg.replace('<svg ', '<svg width="100%" height="100%" ')}</div></div></body></html>`;
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ deviceScaleFactor: 1 });
  for (const [name, size, mask] of [['icon-192', 192, false], ['icon-512', 512, false], ['icon-maskable-192', 192, true],
    ['icon-maskable-512', 512, true], ['apple-touch-icon', 180, true], ['favicon-32', 32, false]]) {
    await p.setViewportSize({ width: size, height: size });
    await p.setContent(page(size, mask));
    await p.screenshot({ path: path.join(out, name + '.png'), omitBackground: true, clip: { x: 0, y: 0, width: size, height: size } });
  }
  await b.close();
})();
