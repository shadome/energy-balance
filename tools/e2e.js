// End-to-end check of the built app in a phone-sized Chromium, against an in-memory fake of the
// Apps Script API and canned Open Food Facts answers.
// Run: ./build.sh && (python3 -m http.server 8765 &) && node tools/e2e.js [screenshot-dir]   (from the repository root)
const { chromium, devices } = require('playwright');
const fs = require('fs');
const path = require('path');
const assert = require('assert');

const BASE = 'http://localhost:8765/';
const API = 'https://script.google.com/macros/s/TEST/exec';
const shots = process.argv[2];
const NOW = '2026-12-03T14:30:00';

function pad(n) { return String(n).padStart(2, '0'); }
function dt(d, hm) { return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${hm}:00`; }

function seed() {
  const foods = [
    ['porridge', 'Porridge oats', 'g', 372, 13.5, 58.7, 7, 10, 80, 'x'],
    ['skyr', 'Skyr natural', 'g', 63, 11, 4, 0.2, 0, 150, 'x'],
    ['banana', 'Banana', 'pc', 105, 1.3, 27, 0.4, 3.1, 1, ''],
    ['tofu', 'Tofu, firm', 'g', 145, 15, 2, 8.7, 2.3, 200, ''],
    ['rice', 'Basmati rice, cooked', 'g', 130, 2.7, 28, 0.3, 0.4, 250, ''],
    ['chili', 'Chili sin carne (mine)', 'g', 105, 6, 14, 2.5, 5.5, 400, 'x'],
    ['coffee', 'Coffee with milk', 'pc', 25, 1.3, 1.9, 1.3, 0, 1, ''],
    ['bread', 'Wholemeal bread', 'g', 247, 13, 41, 3.4, 7, 60, ''],
    ['bag', 'Baguette', 'g', 274, 9.4, 56, 1.3, 2.9, 1, 'x'],
  ].map(([id, name, unit, kcal, protein, carbs, fat, fibre, default_qty, pinned]) =>
    ({ id, name, unit, kcal, protein, carbs, fat, fibre, default_qty, default_portion: '', pinned, barcode: '' }));
  foods[1].barcode = '3033490004521';
  foods[8].default_portion = 'piece';
  const portions = [['p1', 'piece', 250], ['p2', 'half', 125], ['p3', 'slice', 25]].map(([id, portion, size]) => ({ id, food_id: 'bag', food: 'Baguette', portion, size }));
  const activities = [
    { id: 'run', name: 'Run', kcal_per_hour: 720, default_min: 45, pinned: 'x' },
    { id: 'bad', name: 'Badminton', kcal_per_hour: 520, default_min: 90, pinned: 'x' },
    { id: 'bike', name: 'Bike commute', kcal_per_hour: 450, default_min: 25, pinned: '' },
    { id: 'gym', name: 'Gym', kcal_per_hour: 380, default_min: 60, pinned: '' },
  ];
  const food_log = [], sport_log = [];
  const f = Object.fromEntries(foods.map((x) => [x.id, x]));
  const add = (d, hm, id, q) => {
    const x = f[id], k = x.unit === 'pc' ? q : q / 100;
    food_log.push({ id: `e${food_log.length}`, datetime: dt(d, hm), food_id: id, food: x.name, quantity: q, unit: x.unit,
      kcal: Math.round(x.kcal * k), protein: +(x.protein * k).toFixed(1), carbs: +(x.carbs * k).toFixed(1), fat: +(x.fat * k).toFixed(1), fibre: +(x.fibre * k).toFixed(1) });
  };
  for (let i = 20; i >= 0; i--) {
    const d = new Date(2026, 11, 3 - i);
    add(d, '08:10', 'porridge', 80); add(d, '08:15', 'coffee', 1);
    if (i === 0) { add(d, '12:40', 'tofu', 200); add(d, '12:40', 'rice', 250); break; }
    add(d, '10:30', 'banana', 1);
    if (i % 2) { add(d, '13:00', 'chili', 400); add(d, '13:00', 'rice', 200); } else { add(d, '12:45', 'tofu', 220); add(d, '12:45', 'bread', 90); }
    add(d, '16:30', 'skyr', 150);
    if (i % 3 === 0) add(d, '20:00', 'chili', 450 + (i % 4) * 60); else { add(d, '19:45', 'rice', 300); add(d, '19:45', 'tofu', 180); }
    if (i % 5 === 1) add(new Date(2026, 11, 4 - i), '00:30', 'bread', 60); // a late snack after midnight
    if (i % 3 === 1) sport_log.push({ id: `s${i}`, start: dt(d, '18:00'), minutes: 45, activity_id: 'run', activity: 'Run', kcal: 540 });
    if (i % 7 === 2) sport_log.push({ id: `b${i}`, start: dt(d, '20:00'), minutes: 90, activity_id: 'bad', activity: 'Badminton', kcal: 780 });
  }
  const settings = [['maintenance_kcal', '2300'], ['sleep_from', '01:00'], ['sleep_to', '09:00'], ['sleep_ratio', '0.65']].map(([key, value]) => ({ key, value }));
  return { foods, portions, activities, food_log, sport_log, settings };
}

(async () => {
  const db = seed();
  const posts = [];
  let offline = false;
  const browser = await chromium.launch();
  const ctx = await browser.newContext({ ...devices['Pixel 7'], serviceWorkers: 'block' });
  const page = await ctx.newPage();
  await page.clock.setFixedTime(new Date(NOW));
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (m.type() === 'error' && !m.text().includes('ERR_INTERNET_DISCONNECTED') && !m.text().includes('status of 401')) errors.push(m.text()); });

  const cors = { 'access-control-allow-origin': '*' };
  await page.route('https://script.google.com/**', async (route) => {
    if (offline) return route.abort('internetdisconnected');
    const req = route.request();
    if (req.method() === 'GET') {
      const ok = new URL(req.url()).searchParams.get('key') === 'K';
      return route.fulfill({ status: 200, contentType: 'application/json', headers: cors,
        body: JSON.stringify(ok ? { ok: true, tables: db } : { ok: false, error: 'bad key' }) });
    }
    const body = JSON.parse(req.postData());
    if (body.key !== 'K') return route.fulfill({ status: 200, headers: cors, contentType: 'application/json', body: '{"ok":false,"error":"bad key"}' });
    posts.push(body);
    for (const op of body.ops) {
      const col = op.table === 'settings' ? 'key' : 'id';
      const rows = db[op.table];
      const id = op.op === 'put' ? op.row[col] : op.id;
      const i = rows.findIndex((r) => r[col] === id);
      if (op.op === 'put') { if (i >= 0) Object.assign(rows[i], op.row); else rows.push({ ...op.row }); } else if (i >= 0) rows.splice(i, 1);
    }
    return route.fulfill({ status: 200, contentType: 'application/json', headers: cors, body: JSON.stringify({ ok: true, applied: body.ops.length }) });
  });
  await page.route('https://search.openfoodfacts.org/**', (route) => route.fulfill({ status: 200, contentType: 'application/json', headers: cors,
    body: JSON.stringify({ hits: [
      { code: '5000159407236', product_name: 'Peanut butter crunchy', brands: ['Sun-Pat'], nutriments: { 'energy-kcal_100g': 612, proteins_100g: 25.4, carbohydrates_100g: 12, fat_100g: 50, fiber_100g: 6.8 } },
      { code: '1', product_name: 'Peanut butter smooth', brands: ['Brand'], nutriments: { 'energy-kcal_100g': 600, proteins_100g: 24, carbohydrates_100g: 13, fat_100g: 49 } },
    ] }) }));
  await page.route('https://world.openfoodfacts.org/**', (route) => route.fulfill({ status: 200, contentType: 'application/json', headers: cors,
    body: JSON.stringify({ status: 1, product: { product_name: 'Nutella', brands: 'Ferrero', nutriments: { 'energy-kcal_100g': 539, proteins_100g: 6.3, carbohydrates_100g: 57.5, fat_100g: 30.9 } } }) }));

  // A fake Claude API: checks what the phone sends and answers like the real API.
  const claude = [];
  await page.route('https://api.anthropic.com/**', async (route) => {
    const req = route.request();
    const allow = { ...cors, 'access-control-allow-headers': '*', 'access-control-allow-methods': 'POST' };
    if (req.method() === 'OPTIONS') return route.fulfill({ status: 200, headers: allow, body: '' });
    const h = req.headers();
    const body = JSON.parse(req.postData());
    claude.push({ h, body });
    if (h['x-api-key'] !== 'sk-ant-test') {
      return route.fulfill({ status: 401, headers: allow, contentType: 'application/json',
        body: JSON.stringify({ type: 'error', error: { type: 'authentication_error', message: 'invalid x-api-key' } }) });
    }
    const answer = { readable: true, name: 'Soupe de lentilles', basis: '100g', kcal: 62, protein: 3.5, carbs: 8.1, fat: 1.2, fibre: 2.4, portion: 300, portion_name: 'Bol', barcode: '' };
    return route.fulfill({ status: 200, headers: allow, contentType: 'application/json', body: JSON.stringify({
      id: 'msg_1', type: 'message', role: 'assistant', model: body.model,
      content: [{ type: 'thinking', thinking: '', signature: 's' }, { type: 'text', text: JSON.stringify(answer) }],
      stop_reason: 'end_turn', usage: { input_tokens: 2100, output_tokens: 450 } }) });
  });
  // A 3000×2250 photo full of fine detail, which compresses badly: the phone must still send ≤ 250 KB.
  const photo = path.join(require('os').tmpdir(), 'eb-label-test.png');
  {
    const W = 3000, H = 2250, raw = Buffer.alloc((W * 3 + 1) * H);
    let seed = 7;
    for (let y = 0; y < H; y++) {
      raw[y * (W * 3 + 1)] = 0;
      for (let x = 0; x < W * 3; x++) { seed = (seed * 1103515245 + 12345) & 0x7fffffff; raw[y * (W * 3 + 1) + 1 + x] = ((x >> 4) ^ (y >> 3)) & 1 ? seed >> 23 : 255; }
    }
    const zlib = require('zlib');
    const crcT = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
    const crc = (b) => { let c = 0xffffffff; for (const x of b) c = crcT[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
    const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]); };
    const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(W, 0); ihdr.writeUInt32BE(H, 4); ihdr[8] = 8; ihdr[9] = 2;
    fs.writeFileSync(photo, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw, { level: 1 })), chunk('IEND', Buffer.alloc(0))]));
  }
  const pickPhoto = async (sel) => {
    const [fc] = await Promise.all([page.waitForEvent('filechooser'), page.click(sel)]);
    await fc.setFiles(photo);
  };

  const shot = async (name) => { if (shots) await page.screenshot({ path: path.join(shots, name + '.png'), fullPage: true }); };
  const text = (sel) => page.locator(sel).first().textContent();

  // 1. First start: settings, then connect.
  await page.goto(BASE);
  await page.waitForSelector('#c-url');
  await shot('01-first-start');
  await page.fill('#c-url', API);
  await page.fill('#c-key', 'K');
  await page.click('form[data-f=cfg] button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.ok((await text('.note')).includes('Awake'), 'energy note');

  // 2. Day view with the seeded data.
  await page.click('[data-a=tab][data-v=day]');
  await page.waitForSelector('#chart');
  const title = await text('.title');
  assert.ok(title.includes('Thu 3 Dec'), title);
  const eatenBefore = await text('.stats .st b');
  await shot('02-day');

  // 3. One tap on a pinned food, then undo, then again.
  await page.click('#fchips [data-a=qf][data-id=skyr]');
  await page.waitForSelector('.toast');
  assert.ok((await text('.toast')).includes('Skyr natural 150 g'));
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.strictEqual(posts.length, 1);
  assert.strictEqual(posts[0].ops[0].row.datetime, '2026-12-03T14:30:00');
  assert.strictEqual(posts[0].ops[0].row.kcal, 94.5);
  await page.click('.toast [data-a=undo]');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.strictEqual(posts[1].ops[0].op, 'del');
  assert.strictEqual(await text('.stats .st b'), eatenBefore);
  await page.click('#fchips [data-a=qf][data-id=skyr]');
  await page.click('.toast [data-a=toast-edit]');
  await page.fill('#f-qty', '200');
  assert.ok((await text('#f-prev')).includes('126'), 'live preview');
  await page.click('#dlg button.primary');
  await page.waitForSelector('#dlg[open]', { state: 'detached' }).catch(() => {});
  assert.ok(!(await page.locator('#dlg').evaluate((d) => d.open)));

  // 3b. A food with portions: one tap logs its usual portion; the log dialog counts it any way it knows.
  await page.click('#fchips [data-a=qf][data-id=bag]');
  await page.waitForSelector('.toast');
  assert.ok((await text('.toast')).includes('Baguette 1× piece · 685'), await text('.toast'));
  await page.click('.toast [data-a=toast-edit]');
  assert.strictEqual(await page.inputValue('#f-qu'), 'piece');
  assert.ok((await page.locator('#f-qu option').allTextContents()).includes('slice (25 g)'));
  await page.selectOption('#f-qu', 'g');
  assert.strictEqual(await page.inputValue('#f-qty'), '250', 'same amount, in grams');
  await page.selectOption('#f-qu', 'slice');
  assert.strictEqual(await page.inputValue('#f-qty'), '10');
  await page.fill('#f-qty', '3');
  assert.ok((await text('#f-prev')).includes('206'), await text('#f-prev'));
  assert.strictEqual(await page.locator('#dlg #f-kcal').count(), 0, 'no kcal to type when logging');
  await shot('03b-portions');
  await page.click('#dlg button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  const bagRow = db.food_log.find((x) => x.food === 'Baguette');
  assert.deepStrictEqual([bagRow.quantity, bagRow.unit, bagRow.kcal], [3, 'slice', 205.5]);
  assert.ok((await text('.log')).includes('3× slice'));

  // 4. Search finds non-pinned foods.
  await page.fill('#food-q', 'bread');
  await page.waitForSelector('#fchips [data-id=bread]');
  assert.ok(await page.locator('#food-q').evaluate((i) => document.activeElement === i), 'focus kept');
  await page.fill('#food-q', '');

  // 5. Sport: start follows now − duration until edited; kcal follow the activity's rate, with nothing to type.
  await page.click('[data-a=qs][data-id=run]');
  assert.strictEqual(await page.inputValue('#f-time'), '13:45');
  assert.strictEqual(await page.locator('#dlg #f-kcal').count(), 0);
  await page.fill('#f-min', '30');
  assert.strictEqual(await page.inputValue('#f-time'), '14:00');
  assert.ok((await text('#f-prev')).includes('360'));
  await page.fill('#f-time', '13:00');
  await page.fill('#f-min', '60');
  assert.strictEqual(await page.inputValue('#f-time'), '13:00', 'start no longer prefilled once edited');
  assert.ok((await text('#f-prev')).includes('720'));
  await shot('03-sport-dialog');
  await page.click('#dlg button.primary');
  await page.waitForSelector('.sl [data-a=sport]');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.ok(db.sport_log.some((x) => x.activity === 'Run' && x.minutes === 60 && x.kcal === 720));

  // 6. Something new: a food (values per 100 g, and a portion) or an activity (kcal per hour), then logged.
  await page.click('[data-a=new-food-log]');
  assert.ok((await text('#dlg h2')).includes('then log'));
  await page.fill('#f-name', 'Office cake');
  await page.fill('#f-kcal', '410');
  await page.fill('#f-protein', '5');
  await page.fill('#f-pn-0', 'slice');
  await page.fill('#f-pq-0', '80');
  await page.selectOption('#f-dqu', 'slice');
  await page.fill('#f-dq', '1');
  await shot('06-new-food');
  await page.click('#dlg button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  const cake = db.foods.find((x) => x.name === 'Office cake');
  assert.ok(cake && cake.unit === 'g' && cake.default_portion === 'slice' && cake.kcal === 410);
  assert.ok(db.portions.some((p) => p.food_id === cake.id && p.portion === 'slice' && p.size === 80));
  const cakeRow = db.food_log.find((x) => x.food === 'Office cake');
  assert.deepStrictEqual([cakeRow.quantity, cakeRow.unit, cakeRow.kcal], [1, 'slice', 328]);
  await page.click('[data-a=new-act-log]');
  await page.fill('#f-name', 'Hike');
  await page.fill('#f-kph', '450');
  await page.fill('#f-dmin', '120');
  await page.click('#dlg button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.ok(db.activities.some((a) => a.name === 'Hike' && a.kcal_per_hour === 450));
  assert.ok(db.sport_log.some((x) => x.activity === 'Hike' && x.minutes === 120 && x.kcal === 900));

  // 7. Chart crosshair.
  const box = await page.locator('#chart').boundingBox();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
  assert.ok((await text('#chr')).includes('burnt'), 'readout');
  await shot('04-day-after');

  // 8. Offline: the change waits, then goes when back online.
  offline = true;
  await page.click('#fchips [data-a=qf][data-id=porridge]');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('unsent'));
  const n = db.food_log.length;
  offline = false;
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.strictEqual(db.food_log.length, n + 1);

  // 9. Month.
  await page.click('[data-a=tab][data-v=month]');
  await page.waitForSelector('.cal .cell.today');
  await shot('05-month');
  await page.click('.cal .cell >> text=/^1$/');
  assert.ok((await text('.title')).includes('Tue 1 Dec'));
  await shot('06-past-day');

  // 10. Foods: look up on Open Food Facts, save, pin shows as a chip.
  await page.click('[data-a=tab][data-v=foods]');
  await shot('07-foods');
  await page.click('[data-a=new-food]');
  await page.fill('#f-name', 'peanut butter');
  await page.click('[data-a=off-search]');
  await page.waitForSelector('.offr');
  await shot('08-food-lookup');
  await page.click('.offr >> nth=0');
  assert.strictEqual(await page.inputValue('#f-kcal'), '612');
  await page.fill('#f-dq', '20');
  await page.check('#f-pin');
  await page.click('#dlg button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  const pb = db.foods.find((x) => x.name.startsWith('Peanut butter crunchy'));
  assert.ok(pb && pb.barcode === '5000159407236' && pb.pinned === 'x');

  // 11. Typed barcode: unknown → prefilled from Open Food Facts, saved and logged.
  await page.click('[data-a=tab][data-v=day]');
  await page.click('[data-a=day-today]');
  await page.click('[data-a=scan-log]');
  await page.fill('#f-code', '3017624010701');
  await page.click('#dlg .scanbox ~ .fg button');
  await page.waitForSelector('#f-name');
  assert.strictEqual(await page.inputValue('#f-name'), 'Nutella (Ferrero)');
  await page.fill('#f-dq', '15');
  await page.click('#dlg button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.ok(db.food_log.some((x) => x.food === 'Nutella (Ferrero)' && x.quantity === 15));
  // Known barcode → logged directly.
  await page.click('[data-a=scan-log]');
  await page.fill('#f-code', '3033490004521');
  await page.click('#dlg .scanbox ~ .fg button');
  await page.waitForSelector('.toast');
  assert.ok((await text('.toast')).includes('Skyr'));

  // A GS1 QR code link carries the same product number: the known food is logged at once.
  await page.click('[data-a=scan-log]');
  await page.fill('#f-code', 'https://id.gs1.org/01/03017624010701/10/AB12');
  await page.click('#dlg .scanbox ~ .fg button');
  await page.waitForFunction(() => (document.querySelector('.toast') || {}).textContent?.includes('Nutella'));

  // 11b. Label photo: needs a key first, then fills the food form from Claude's answer.
  await page.click('[data-a=scan-log]');
  await page.click('#dlg [data-a=label-photo]');
  assert.ok((await text('#scanmsg')).includes('Claude API key'), 'asks for a key');
  await page.click('#dlg [data-a=close]');
  await page.click('[data-a=tab][data-v=settings]');
  await page.fill('#a-key', 'sk-ant-test');
  await page.selectOption('#a-model', 'claude-haiku-5-5');
  await page.click('form[data-f=ai] button.primary');
  await page.selectOption('#a-model', 'claude-opus-5-5');
  await page.click('form[data-f=ai] button.primary');
  await page.click('[data-a=tab][data-v=day]');
  await page.click('[data-a=scan-log]');
  await pickPhoto('#dlg [data-a=label-photo]');
  await page.waitForFunction(() => document.querySelector('#f-name') && document.querySelector('#f-name').value === 'Soupe de lentilles', null, { timeout: 20000 });
  assert.strictEqual(await page.inputValue('#f-unit'), 'g');
  assert.strictEqual(await page.inputValue('#f-kcal'), '62');
  assert.strictEqual(await page.inputValue('#f-pn-0'), 'bol');
  assert.strictEqual(await page.inputValue('#f-pq-0'), '300');
  assert.strictEqual(await page.inputValue('#f-dqu'), 'bol');
  assert.strictEqual(await page.inputValue('#f-dq'), '1');
  const note = await text('#offres');
  assert.ok(note.includes('Read by Claude Opus 5.5') && note.includes('KB sent'), note);
  const sent = claude[claude.length - 1];
  assert.strictEqual(sent.h['anthropic-dangerous-direct-browser-access'], 'true');
  assert.ok(sent.h['anthropic-version'] && sent.h['anthropic-beta'].startsWith('server-side-fallback'));
  assert.strictEqual(sent.body.model, 'claude-opus-5-5');
  const img = sent.body.messages[0].content[0].source;
  const kb = (img.data.length * 3) / 4 / 1024;
  assert.ok(kb <= 250000 / 1024 + 1, `photo sent is ${kb.toFixed(0)} KB`);
  assert.ok(/^image\/(webp|jpeg)$/.test(img.media_type));
  console.log(`label photo: 3000×2250 PNG of ${(fs.statSync(photo).size / 1048576).toFixed(1)} MB sent as ${kb.toFixed(0)} KB ${img.media_type}`);
  await shot('11b-label-read');
  await page.click('#dlg button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.ok(db.food_log.some((x) => x.food === 'Soupe de lentilles' && x.quantity === 1 && x.unit === 'bol' && Math.abs(x.kcal - 186) < 0.01));
  // In the food form itself, a photo fills the fields in place.
  await page.click('[data-a=tab][data-v=foods]');
  await page.click('[data-a=new-food]');
  await pickPhoto('#dlg [data-a=label-photo]');
  await page.waitForFunction(() => document.querySelector('#f-name').value === 'Soupe de lentilles', null, { timeout: 20000 });
  assert.strictEqual(await page.inputValue('#f-fibre'), '2.4');
  assert.strictEqual(await page.inputValue('#f-dqu'), 'bol', 'the new portion is offered as the usual amount');
  await page.click('#dlg [data-a=close]');
  // A wrong key is explained.
  await page.click('[data-a=tab][data-v=settings]');
  await page.fill('#a-key', 'sk-ant-wrong');
  await page.click('form[data-f=ai] button.primary');
  await page.click('[data-a=tab][data-v=foods]');
  await page.click('[data-a=new-food]');
  await pickPhoto('#dlg [data-a=label-photo]');
  await page.waitForFunction(() => document.querySelector('#offres').textContent.includes('key was refused'), null, { timeout: 20000 });
  await page.click('#dlg [data-a=close]');
  await page.click('[data-a=tab][data-v=settings]');
  await page.fill('#a-key', 'sk-ant-test');
  await page.click('form[data-f=ai] button.primary');

  // 12. Settings change reaches the sheet.
  await page.click('[data-a=tab][data-v=settings]');
  await page.fill('#s-maint', '2400');
  await page.click('form[data-f=settings] button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.strictEqual(db.settings.find((r) => r.key === 'maintenance_kcal').value, '2400');

  // 13. Reload: comes back from the phone's copy.
  await page.reload();
  await page.waitForSelector('#chart');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));

  assert.deepStrictEqual(errors, []);
  console.log('e2e OK:', posts.length, 'batches sent,', db.food_log.length, 'food rows,', db.sport_log.length, 'sport rows');
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
