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
    ['porridge', 'Porridge oats', 'g', 372, 13.5, 58.7, 7, 10, 80, 'x', 'breakfast'],
    ['skyr', 'Skyr natural', 'g', 63, 11, 4, 0.2, 0, 150, 'x', 'proteins, breakfast'],
    ['banana', 'Banana', 'pc', 105, 1.3, 27, 0.4, 3.1, 1, '', 'fruits'],
    ['tofu', 'Tofu, firm', 'g', 145, 15, 2, 8.7, 2.3, 200, '', 'proteins, home cooked'],
    ['rice', 'Basmati rice, cooked', 'g', 130, 2.7, 28, 0.3, 0.4, 250, '', 'home cooked'],
    ['chili', 'Chili sin carne (mine)', 'g', 105, 6, 14, 2.5, 5.5, 400, 'x', 'home cooked'],
    ['coffee', 'Coffee with milk', 'pc', 25, 1.3, 1.9, 1.3, 0, 1, '', ''],
    ['bread', 'Wholemeal bread', 'g', 247, 13, 41, 3.4, 7, 60, '', 'bread'],
    ['bag', 'Baguette', 'g', 274, 9.4, 56, 1.3, 2.9, 1, 'x', 'bread'],
  ].map(([id, name, unit, kcal, protein, carbs, fat, fibre, default_qty, pinned, tags]) =>
    ({ id, name, unit, kcal, protein, carbs, fat, fibre, default_qty, default_portion: '', unit_g: '', pinned, barcode: '', tags }));
  foods[1].barcode = '3033490004521';
  Object.assign(foods[8], { default_portion: 'unit', unit_g: 250 });
  const activities = [
    { id: 'run', name: 'Run', kcal_per_hour: 720, default_min: 45, pinned: 'x' },
    { id: 'bad', name: 'Badminton', kcal_per_hour: 525, met: 7, default_min: 90, pinned: 'x', icon: 'badminton' },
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
  return { foods, activities, food_log, sport_log, settings };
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
  page.on('console', (m) => { if (m.type() === 'error' && !m.text().includes('ERR_INTERNET_DISCONNECTED')) errors.push(m.text()); });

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
  // The Ciqual bundle: the real one when tools/ciqual.py has written it, else a tiny stand-in.
  const ROOT = path.join(__dirname, '..');
  const realCiqual = fs.existsSync(path.join(ROOT, 'data', 'ciqual-index.json'));
  if (!realCiqual) {
    const meta = { version: '2025-11-03' };
    const stub = {
      'ciqual-index.json': { ...meta, fields: ['code', 'fr', 'en', 'grp', 'ssgrp', 'ssssgrp', 'kcal', 'protein', 'carbs', 'fat', 'fibre'],
        foods: [[7110, 'Pain, baguette, courante', 'Bread, French bread', '01', '0101', '', 272, 9.5, 56, 1.2, 2.9],
          [25601, 'Steak de soja', 'Soy steak', '04', '0411', '', 210, 17.5, 6, 12, 4.2]] },
      'ciqual-groups.json': { ...meta, groups: [{ code: '01', fr: 'produits céréaliers', en: 'cereal products', n: 1, sub: [] },
        { code: '04', fr: 'œufs et substituts', en: '', n: 1, sub: [] }] },
    };
    await page.route('**/data/ciqual-*.json', (route) => {
      const body = stub[path.basename(new URL(route.request().url()).pathname)];
      return body ? route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body) }) : route.fulfill({ status: 404, body: '' });
    });
  }
  await page.route('https://search.openfoodfacts.org/**', (route) => route.fulfill({ status: 200, contentType: 'application/json', headers: cors,
    body: JSON.stringify({ hits: [
      { code: '5000159407236', product_name: 'Peanut butter crunchy', brands: ['Sun-Pat'], nutriments: { 'energy-kcal_100g': 612, proteins_100g: 25.4, carbohydrates_100g: 12, fat_100g: 50, fiber_100g: 6.8 } },
      { code: '1', product_name: 'Peanut butter smooth', brands: ['Brand'], nutriments: { 'energy-kcal_100g': 600, proteins_100g: 24, carbohydrates_100g: 13, fat_100g: 49 } },
    ] }) }));
  await page.route('https://world.openfoodfacts.org/**', (route) => route.fulfill({ status: 200, contentType: 'application/json', headers: cors,
    body: JSON.stringify({ status: 1, product: { product_name: 'Nutella', brands: 'Ferrero', nutriments: { 'energy-kcal_100g': 539, proteins_100g: 6.3, carbohydrates_100g: 57.5, fat_100g: 30.9 } } }) }));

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
  assert.ok((await page.locator('.note', { hasText: 'Awake' }).count()) === 1, 'energy note');

  // 2. Day view with the seeded data.
  await page.click('[data-a=tab][data-v=day]');
  await page.waitForSelector('#chart');
  const title = await text('.title');
  assert.ok(title.includes('Thu 3 Dec'), title);
  const eatenBefore = await text('.stats .st b');
  // Every food row has a glyph: its first tag's (porridge: breakfast), else the plain food one (coffee has no tag).
  const glyphs = await page.$$eval('.pf .lr', (rows) => rows.map((r) => r.querySelector('.n .si')?.title));
  assert.ok(glyphs.length > 0 && glyphs.every(Boolean), `a glyph on every food row: ${glyphs}`);
  assert.ok(glyphs.includes('Breakfast') && glyphs.includes('Food'), String(glyphs));
  await shot('02-day');

  const synced = () => page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  const save = async () => { await page.click('#dlg button.primary'); };
  const closed = () => page.waitForFunction(() => !document.querySelector('#dlg').open);

  // 3. Add food: a full-screen window on the favourites; a pick asks the amount, then logs it. Undo, then again.
  await page.click('[data-a=add-food]');
  await page.waitForSelector('#dlg[open] #plist [data-a=pick]');
  assert.strictEqual(await page.getAttribute('#ptags [data-v=""]', 'aria-pressed'), 'true', 'favourites first');
  assert.ok(await page.locator('#ptags [data-v="home cooked"]').count() === 1 && await page.locator('#ptags [data-v="~"]').count() === 1, 'the tags, and Other');
  await shot('03-add-food');
  await page.click('#plist [data-a=pick][data-id=skyr]');
  await page.waitForSelector('#dlg #f-qty');
  assert.strictEqual(await page.inputValue('#f-qty'), '150');
  await page.click('#dlg [data-a=step][data-v="5"]');
  assert.strictEqual(await page.inputValue('#f-qty'), '155', '− / + by 5 g');
  await page.click('#dlg [data-a=step][data-v="-5"]');
  assert.strictEqual(await page.inputValue('#f-qty'), '150');
  await save();
  await page.waitForSelector('.toast');
  assert.ok((await text('.toast')).includes('Skyr natural 150 g'), await text('.toast'));
  await synced();
  assert.strictEqual(posts.length, 1);
  assert.strictEqual(posts[0].ops[0].row.datetime, '2026-12-03T14:30:00');
  assert.strictEqual(posts[0].ops[0].row.kcal, 94.5);
  await page.click('.toast [data-a=undo]');
  await synced();
  assert.strictEqual(posts[1].ops[0].op, 'del');
  assert.strictEqual(await text('.stats .st b'), eatenBefore);
  await page.click('[data-a=add-food]');
  await page.click('#plist [data-a=pick][data-id=skyr]');
  await page.fill('#f-qty', '200');
  assert.ok((await text('#f-prev')).includes('126'), 'live preview');
  await save();
  await closed();

  // 3a. Food logged for later today is planned: Eaten so far and the balance leave it out until its time, the
  // row is dimmed, the chart draws it dashed. Undo takes it back.
  const eatenNow = await text('.stats .st b');
  const balNow = await text('.stats .st:nth-child(3) b');
  assert.strictEqual(await text('.stats .st span'), 'Eaten so far');
  await page.click('[data-a=add-food]');
  await page.click('#plist [data-a=pick][data-id=skyr]');
  for (let i = 0; i < 4; i++) await page.click('#dlg [data-a=tp-step][data-v="1"]');
  assert.strictEqual(await page.inputValue('#f-time'), '16:30');
  await save();
  await closed();
  await synced();
  assert.strictEqual(await text('.stats .st b'), eatenNow, 'planned food is not eaten yet');
  assert.strictEqual(await text('.stats .st:nth-child(3) b'), balNow, 'nor in the balance');
  assert.ok((await text('.stats .st i')).includes('planned'), 'its kcal shown as planned');
  assert.strictEqual(await page.locator('.pf .lr.plan').count(), 1, 'one planned row');
  assert.strictEqual(await page.locator('#chart .eaten.proj').count(), 1, 'drawn dashed');
  await shot('03a-planned');
  await page.click('.toast [data-a=undo]');
  await synced();
  assert.strictEqual(await page.locator('.stats .st i').count(), 0);
  assert.strictEqual(await page.locator('.pf .lr.plan').count(), 0);
  assert.strictEqual(await page.locator('#chart .eaten.proj').count(), 0);

  // 3b. Browsing a tag; a food with a unit weight is counted in units, with − and +, or in grams.
  await page.click('[data-a=add-food]');
  await page.click('#ptags [data-v=bread]');
  await page.waitForSelector('#plist [data-id=bread]');
  assert.strictEqual(await page.locator('#plist [data-id=skyr]').count(), 0, 'only the bread');
  await page.click('#plist [data-a=pick][data-id=bag]');
  assert.deepStrictEqual([await page.inputValue('#f-qu'), await page.inputValue('#f-qty')], ['unit', '1']);
  await page.click('#dlg [data-a=step][data-v="1"]');
  assert.strictEqual(await page.inputValue('#f-qty'), '2');
  assert.ok((await text('#f-prev')).includes('1370'), await text('#f-prev'));
  assert.strictEqual(await page.locator('#dlg #f-size').count(), 1, 'a count of units can be smaller or bigger');
  await page.selectOption('#f-qu', 'g');
  assert.strictEqual(await page.inputValue('#f-qty'), '500', 'same amount, in grams');
  await page.click('#dlg [data-a=step][data-v="5"]');
  assert.strictEqual(await page.inputValue('#f-qty'), '505', 'grams step by 5');
  await page.click('#dlg [data-a=step][data-v="-5"]');
  assert.strictEqual(await page.inputValue('#f-qty'), '500');
  assert.strictEqual(await page.locator('#dlg #f-size').count(), 0, 'grams are exact: no portion size');
  await page.selectOption('#f-qu', 'unit');
  assert.strictEqual(await page.inputValue('#f-qty'), '2');
  await page.click('#dlg [data-a=step][data-v="-1"]');
  assert.strictEqual(await page.inputValue('#f-qty'), '1');
  assert.strictEqual(await page.locator('#dlg #f-kcal').count(), 0, 'no kcal to type when logging');
  await shot('03b-units');
  await save();
  await synced();
  assert.ok((await text('.toast')).includes('Baguette ×1 · 685'), await text('.toast'));
  // The same again at the same time: one entry ×2, never two.
  await page.click('[data-a=add-food]');
  await page.click('#ptags [data-v=bread]');
  await page.click('#plist [data-a=pick][data-id=bag]');
  await save();
  await synced();
  assert.ok((await text('.toast')).includes('Baguette ×2 · 1370'), await text('.toast'));
  const bags = db.food_log.filter((x) => x.food === 'Baguette');
  assert.deepStrictEqual(bags.map((x) => [x.quantity, x.unit, x.kcal]), [[2, 'unit', 1370]]);
  assert.ok((await text('.log')).includes('×2'));
  // A portion bigger than usual: +20 %, and its own entry.
  await page.click('[data-a=add-food]');
  await page.click('#ptags [data-v=bread]');
  await page.click('#plist [data-a=pick][data-id=bag]');
  assert.strictEqual(await page.getAttribute('#dlg [data-a=choice][data-v=""]', 'aria-pressed'), 'true', 'usual by default');
  await page.click('#dlg [data-a=choice][data-v=high]');
  assert.strictEqual(await page.inputValue('#f-size'), 'high');
  assert.ok((await text('#f-prev')).includes('822'), await text('#f-prev'));
  await shot('03c-portion');
  await save();
  await synced();
  assert.ok((await text('.toast')).includes('Baguette ×1 +20 % · 822'), await text('.toast'));
  assert.deepStrictEqual(db.food_log.filter((x) => x.food === 'Baguette').map((x) => [x.quantity, x.kcal, x.size]), [[2, 1370, ''], [1, 822, 'high']]);
  assert.ok((await text('.log')).includes('+20 %'));

  // 4. The search covers every food, by name or tag, and offers to create what it does not find.
  await page.click('[data-a=add-food]');
  await page.fill('#pick-q', 'bread');
  await page.waitForSelector('#plist [data-id=bread]');
  assert.ok(await page.locator('#plist [data-id=bag]').count() === 1, 'found by its tag');
  assert.ok((await text('#plist .new')).includes('New food “bread”'));
  assert.ok(await page.locator('#ptags').evaluate((e) => e.hidden), 'the tags step aside');
  assert.ok(await page.locator('#pick-q').evaluate((i) => document.activeElement === i), 'focus kept');
  await page.click('#dlg [data-a=close]');

  // 5. Sport: start follows now − duration (on the half hour) until edited; kcal follow the rate and the intensity.
  await page.click('[data-a=add-sport]');
  await page.click('#plist [data-a=pick][data-id=run]');
  assert.strictEqual(await page.inputValue('#f-time'), '13:30');
  assert.strictEqual(await page.locator('#dlg #f-kcal').count(), 0);
  await page.fill('#f-min', '30');
  assert.strictEqual(await page.inputValue('#f-time'), '14:00');
  assert.ok((await text('#f-prev')).includes('360'));
  // The time picker: half hours only, by ‹ › steps or from the grid.
  await page.click('#dlg [data-a=tp-step][data-v="-1"]');
  assert.strictEqual(await page.inputValue('#f-time'), '13:30');
  await page.click('#f-time-show');
  await page.waitForSelector('#f-time-pick:not([hidden]) [data-a=tp-h]');
  assert.strictEqual(await page.locator('#f-time-pick [data-a=tp-m]').count(), 2, ':00 :30 only');
  await shot('03a-time-picker');
  await page.click('#f-time-pick [data-a=tp-h][data-v="13"]');
  await page.click('#f-time-pick [data-a=tp-m][data-v="0"]');
  assert.strictEqual(await page.inputValue('#f-time'), '13:00');
  assert.strictEqual(await text('#f-time-show'), '13:00');
  assert.ok(await page.locator('#f-time-pick').evaluate((p) => p.hidden), 'grid closes once the minutes are picked');
  await page.fill('#f-min', '60');
  assert.strictEqual(await page.inputValue('#f-time'), '13:00', 'start no longer prefilled once edited');
  assert.ok((await text('#f-prev')).includes('720'));
  // − / + by 15 minutes, and the kcal follow.
  await page.click('#dlg [data-a=step][data-id=f-min][data-v="15"]');
  assert.strictEqual(await page.inputValue('#f-min'), '75');
  assert.ok((await text('#f-prev')).includes('900'), await text('#f-prev'));
  await page.click('#dlg [data-a=step][data-id=f-min][data-v="-15"]');
  assert.strictEqual(await page.inputValue('#f-min'), '60');
  await page.click('#dlg [data-a=choice][data-v=high]');
  assert.ok((await text('#f-prev')).includes('864'), 'a harder session: +20 %');
  assert.strictEqual(await page.getAttribute('#dlg [data-a=choice][data-v=high]', 'aria-pressed'), 'true');
  await shot('03-sport-dialog');
  await save();
  await page.waitForSelector('.sl [data-a=sport]');
  await synced();
  assert.ok(db.sport_log.some((x) => x.activity === 'Run' && x.minutes === 60 && x.kcal === 864 && x.intensity === 'high'));
  assert.ok((await text('.sl')).includes('+20 %'));
  // Again now: the same session once more, ending now, the logged one unchanged; Undo takes it back.
  await page.click('.sl [data-a=sport]:has-text("Run")');
  await shot('03d-again');
  await page.click('#dlg [data-a=again]');
  await closed();
  await synced();
  const todayRuns = () => db.sport_log.filter((x) => x.activity === 'Run' && x.start.startsWith('2026-12-03'));
  const runs = todayRuns().map((x) => [x.start.slice(11, 16), x.minutes, x.kcal, x.intensity]);
  assert.deepStrictEqual(runs, [['13:00', 60, 864, 'high'], ['13:30', 60, 864, 'high']], JSON.stringify(runs));
  assert.ok((await text('.toast')).includes('Run 60 min · 864'), await text('.toast'));
  await page.click('.toast [data-a=undo]');
  await synced();
  assert.strictEqual(todayRuns().length, 1);

  // 6. Something new from the Add window: a food (in the tag browsed, with a unit weight) or an activity,
  //    then its amount, then logged.
  await page.click('[data-a=add-food]');
  await page.click('#ptags [data-v="home cooked"]');
  await page.fill('#pick-q', 'Office cake');
  await page.click('#plist .new');
  assert.ok((await text('#dlg h2')).includes('then log'));
  assert.deepStrictEqual([await page.inputValue('#f-name'), await page.inputValue('#f-tags')], ['Office cake', 'home cooked']);
  await page.fill('#f-kcal', '410');
  await page.fill('#f-protein', '5');
  await page.fill('#f-ug', '80');
  await page.selectOption('#f-dqu', 'unit');
  await page.fill('#f-dq', '1');
  await shot('06-new-food');
  await save();
  await page.waitForSelector('#dlg [data-a=step]');
  assert.strictEqual(await page.inputValue('#f-qty'), '1', 'on to its amount');
  await page.click('#dlg [data-a=step][data-v="1"]');
  await save();
  await synced();
  const cake = db.foods.find((x) => x.name === 'Office cake');
  assert.ok(cake && cake.unit === 'g' && cake.unit_g === 80 && cake.default_portion === 'unit' && cake.kcal === 410 && cake.tags === 'home cooked', JSON.stringify(cake));
  const cakeRow = db.food_log.find((x) => x.food === 'Office cake');
  assert.deepStrictEqual([cakeRow.quantity, cakeRow.unit, cakeRow.kcal], [2, 'unit', 656]);
  await page.click('[data-a=add-sport]');
  await page.fill('#pick-q', 'Hike');
  await page.click('#plist .new');
  assert.ok(!(await text('#dlg')).includes('MET'), 'only kcal per hour is asked');
  assert.strictEqual(await page.inputValue('#f-name'), 'Hike');
  // Its icon, suggested by the name, can be changed.
  assert.strictEqual(await page.inputValue('#f-icon'), 'hike');
  assert.strictEqual(await page.getAttribute('#f-icons [data-v=hike]', 'aria-pressed'), 'true');
  await page.click('#f-icons [data-v=walk]');
  assert.strictEqual(await page.inputValue('#f-icon'), 'walk');
  await page.fill('#f-kph', '450');
  await page.fill('#f-dmin', '120');
  await shot('06b-new-activity');
  await save();
  await page.waitForSelector('#dlg #f-min');
  await save();
  await synced();
  assert.ok(db.activities.some((a) => a.name === 'Hike' && a.kcal_per_hour === 450 && a.met === 6 && a.icon === 'walk'), 'its MET at 75 kg goes to the sheet');
  assert.strictEqual(await page.locator('.sl [data-a=sport] .si').count(), 1, 'the Hike row has its icon');
  assert.ok(db.sport_log.some((x) => x.activity === 'Hike' && x.minutes === 120 && x.kcal === 900));

  // 7. Chart crosshair.
  const box = await page.locator('#chart').boundingBox();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5);
  assert.ok((await text('#chr')).includes('burnt'), 'readout');
  await shot('04-day-after');
  // The screen fits the window: only the logs scroll.
  assert.ok(await page.evaluate(() => document.scrollingElement.scrollHeight <= innerHeight + 1), 'no page scroll');
  assert.ok(await page.locator('.pf .scroll').evaluate((e) => getComputedStyle(e).overflowY === 'auto'));

  // 8. Offline: the change waits, then goes when back online.
  offline = true;
  await page.click('[data-a=add-food]');
  await page.click('#plist [data-a=pick][data-id=porridge]');
  await save();
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('unsent'));
  const n = db.food_log.length;
  offline = false;
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await synced();
  assert.strictEqual(db.food_log.length, n + 1);

  // 9. Month.
  await page.click('[data-a=tab][data-v=month]');
  await page.waitForSelector('.cal .cell.today');
  await shot('05-month');
  await page.click('.cal .cell >> text=/^1$/');
  assert.ok((await text('.title')).includes('Tue 1 Dec'));
  await shot('06-past-day');

  // 10. Foods: the same list as Add food, browsed on its own; a tap opens the food's form.
  await page.click('[data-a=tab][data-v=foods]');
  await page.waitForSelector('main #plist [data-a=edit-food]');
  assert.strictEqual(await page.getAttribute('#ptags [data-v=""]', 'aria-pressed'), 'true', 'favourites first');
  assert.strictEqual(await page.locator('main #plist [data-a=pick]').count(), 0, 'a tap edits, never logs');
  assert.strictEqual(await page.getAttribute('#ptags [data-v=proteins] .si', 'title'), 'Proteins, pulses', 'a tag chip shows its glyph');
  await page.click('#ptags [data-v=proteins]');
  await page.waitForSelector('#plist [data-a=edit-food][data-id=tofu]');
  assert.strictEqual(await page.getAttribute('#plist [data-id=skyr] .si', 'title'), 'Proteins, pulses', 'skyr (proteins, breakfast) shows its first tag');
  assert.strictEqual(await page.locator('#plist [data-id=rice]').count(), 0, 'only the proteins');
  assert.ok(await page.evaluate(() => document.scrollingElement.scrollHeight <= innerHeight + 1), 'no page scroll');
  await shot('07-foods');
  await page.click('#plist [data-id=tofu]');
  assert.strictEqual(await page.inputValue('#dlg #f-name'), 'Tofu, firm');
  await page.click('#dlg [data-a=close]');
  await closed();
  assert.strictEqual(await page.getAttribute('#ptags [data-v=proteins]', 'aria-pressed'), 'true', 'the tab keeps its tag');
  await page.click('#ptags [data-v="*"]');
  await page.waitForSelector('#plist [data-id=rice]');
  assert.strictEqual(await page.locator('#plist [data-a=edit-food]').count(), db.foods.length, 'All: every food');
  // Look up on Open Food Facts, tag it, save.
  await page.click('[data-a=new-food]');
  await page.fill('#f-name', 'peanut butter');
  await page.click('[data-a=off-search]');
  await page.waitForSelector('.offr');
  await shot('08-food-lookup');
  await page.click('.offr >> nth=0');
  assert.strictEqual(await page.inputValue('#f-kcal'), '612');
  await page.click('#f-tagchips [data-a=tag][data-v=breakfast]');
  assert.strictEqual(await page.inputValue('#f-tags'), 'breakfast');
  assert.strictEqual(await page.getAttribute('#f-tagchips [data-v=breakfast]', 'aria-pressed'), 'true');
  await page.fill('#f-dq', '20');
  await page.check('#f-pin');
  await shot('08b-food-form');
  await save();
  await synced();
  const pb = db.foods.find((x) => x.name.startsWith('Peanut butter crunchy'));
  assert.ok(pb && pb.barcode === '5000159407236' && pb.pinned === 'x' && pb.tags === 'breakfast', JSON.stringify(pb));
  // The tab's search: every food, by name or tag; the tags step aside; a way to create what is not there.
  await page.fill('#pick-q', 'peanut');
  await page.waitForSelector('#plist [data-a=edit-food][data-id="' + pb.id + '"]');
  assert.strictEqual(await page.locator('#plist [data-a=edit-food]').count(), 1);
  assert.ok(await page.locator('#ptags').evaluate((e) => e.hidden), 'the tags step aside');
  assert.ok((await text('#plist .new')).includes('New food “peanut”'));
  await page.fill('#pick-q', '');

  // 11. Typed barcode: unknown → prefilled from Open Food Facts, saved, then its amount and logged.
  await page.click('[data-a=tab][data-v=day]');
  await page.click('[data-a=day-today]');
  await page.click('[data-a=add-food]');
  await page.click('[data-a=scan-log]');
  await page.fill('#f-code', '3017624010701');
  await page.click('#dlg .scanbox ~ .fg button');
  await page.waitForSelector('#f-name');
  assert.strictEqual(await page.inputValue('#f-name'), 'Nutella (Ferrero)');
  await page.fill('#f-dq', '15');
  await save();
  await page.waitForSelector('#dlg #f-qty');
  assert.strictEqual(await page.inputValue('#f-qty'), '15');
  await save();
  await synced();
  assert.ok(db.food_log.some((x) => x.food === 'Nutella (Ferrero)' && x.quantity === 15));
  // Known barcode → straight to its amount.
  await page.click('[data-a=add-food]');
  await page.click('[data-a=scan-log]');
  await page.fill('#f-code', '3033490004521');
  await page.click('#dlg .scanbox ~ .fg button');
  await page.waitForSelector('#dlg #f-qty');
  await save();
  await page.waitForFunction(() => (document.querySelector('.toast') || {}).textContent?.includes('Skyr'));

  // A GS1 QR code link carries the same product number.
  await page.click('[data-a=add-food]');
  await page.click('[data-a=scan-log]');
  await page.fill('#f-code', 'https://id.gs1.org/01/03017624010701/10/AB12');
  await page.click('#dlg .scanbox ~ .fg button');
  await page.waitForSelector('#dlg #f-qty');
  await save();
  await page.waitForFunction(() => (document.querySelector('.toast') || {}).textContent?.includes('Nutella'));

  // 11b. No barcode: paste the nutrition table that Google Lens copied (here column by column).
  await page.click('[data-a=add-food]');
  await page.click('[data-a=scan-log]');
  await page.click('#dlg [data-a=scan-new]');
  await page.waitForSelector('#f-name');
  await page.fill('#f-name', 'Galettes de riz');
  await page.click('#dlg [data-a=paste-open]');
  await page.fill('#f-paste', 'Valeurs nutritionnelles\npour 100 g\npar galette (7,5 g)\nÉnergie\nMatières grasses\ndont acides gras saturés\nGlucides\ndont sucres\nFibres\nProtéines\nSel\n1614 kJ\n381 kcal\n2,8 g\n0,6 g\n78 g\n0,5 g\n4,2 g\n8,1 g\n0,02 g');
  assert.strictEqual(await page.inputValue('#f-kcal'), '381');
  assert.strictEqual(await page.inputValue('#f-fibre'), '4.2');
  assert.strictEqual(await page.inputValue('#f-protein'), '8.1');
  assert.deepStrictEqual([await page.inputValue('#f-ug'), await page.inputValue('#f-dqu'), await page.inputValue('#f-dq')], ['7.5', 'unit', '1'], 'a galette is the unit');
  assert.ok((await text('#f-pmsg')).includes('Check them'), await text('#f-pmsg'));
  const order = await page.locator('#dlg .nf input').evaluateAll((l) => l.map((i) => i.id));
  assert.deepStrictEqual(order, ['f-kcal', 'f-fibre', 'f-protein'], 'kcal, fibre and protein only, in the order labels print them');
  await page.fill('#f-dq', '3');
  await shot('11b-paste-label');
  await save();
  await page.waitForSelector('#dlg [data-a=step]');
  assert.strictEqual(await page.inputValue('#f-qty'), '3');
  await save();
  await synced();
  const gal = db.food_log.find((x) => x.food === 'Galettes de riz');
  assert.ok(gal && gal.quantity === 3 && gal.unit === 'unit' && Math.abs(gal.kcal - 85.73) < 0.01, JSON.stringify(gal));
  // Every form fits the phone's width: fields one under the other, nothing wider than the screen.
  await page.click('[data-a=add-food]');
  await page.click('#plist [data-a=pick][data-id=skyr]');
  assert.ok(await page.evaluate(() => [...document.querySelectorAll('#dlg *')].every((e) => e.getBoundingClientRect().right <= innerWidth + 0.5)), 'no field wider than the screen');
  await page.click('#dlg [data-a=close]');

  // 12. Settings: a typed maintenance, then the estimate from the profile; the weight moves every activity.
  await page.click('[data-a=tab][data-v=settings]');
  // The Ciqual table is loaded at start, and credited as its licence asks.
  const ciqualNote = await text('#ciqual');
  assert.ok(ciqualNote.includes('Ciqual table 2025-11-03') && ciqualNote.includes('Etalab'), ciqualNote);
  const ciqualFoods = +ciqualNote.match(/(\d+) foods/)[1];
  assert.ok(realCiqual ? ciqualFoods > 1000 : ciqualFoods === 2, ciqualNote);
  await page.fill('#s-maint', '2400');
  await page.click('form[data-f=settings] button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  assert.strictEqual(db.settings.find((r) => r.key === 'maintenance_kcal').value, '2400');
  await page.fill('#s-weight', '70');
  await page.fill('#s-height', '178');
  await page.fill('#s-age', '35');
  await page.selectOption('#s-sex', 'm');
  await page.selectOption('#s-daily', '1.375');
  assert.ok((await text('#s-est')).includes('2260') && (await text('#s-est')).includes('You typed'), await text('#s-est'));
  await page.fill('#s-maint', '');
  assert.ok((await text('#s-est')).includes('Used as your maintenance'));
  await page.click('#s-from-show');
  await page.click('#s-from-pick [data-a=tp-h][data-v="0"]');
  await page.click('#s-from-pick [data-a=tp-m][data-v="30"]');
  await shot('12-settings');
  await page.click('form[data-f=settings] button.primary');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));
  const setv = (k) => db.settings.find((r) => r.key === k).value;
  assert.deepStrictEqual([setv('maintenance_kcal'), setv('weight_kg'), setv('sex'), setv('sleep_from')], ['auto', '70', 'm', '00:30']);
  const act = (id) => db.activities.find((a) => a.id === id);
  assert.strictEqual(act('bad').kcal_per_hour, 490, '7 MET × 70 kg');
  assert.deepStrictEqual([act('run').kcal_per_hour, act('run').met], [672, 9.6], '720 kcal/h at 75 kg, now at 70 kg');
  assert.ok((await text('.toast')).includes('5 activities'));
  await page.click('[data-a=tab][data-v=sport]');
  const sport = await text('main');
  assert.ok(!sport.includes('MET') && sport.includes('672'), 'the Sport tab shows kcal per hour only');
  await shot('12b-sport');

  // 12c. Settings, App: the browser's install offer turns the button on; only that block is redrawn.
  await page.click('[data-a=tab][data-v=settings]');
  assert.match(await text('#inst'), /Version [0-9a-f]{10}\./);
  await page.fill('#s-height', '191');
  await page.evaluate(() => {
    const e = new Event('beforeinstallprompt', { cancelable: true });
    window.prompted = 0;
    e.prompt = () => { window.prompted++; return Promise.resolve(); };
    e.userChoice = new Promise((r) => { window.answer = r; });
    dispatchEvent(e);
  });
  await page.click('#inst button:not([disabled])');
  assert.strictEqual(await page.evaluate(() => window.prompted), 1);
  assert.ok((await text('#inst')).includes('install dialog'));
  await page.evaluate(() => window.answer({ outcome: 'accepted', platform: 'web' }));
  await page.waitForFunction(() => document.querySelector('#inst').textContent.includes('is installing'));
  await page.evaluate(() => dispatchEvent(new Event('appinstalled')));
  await page.waitForFunction(() => document.querySelector('#inst').textContent.includes('started the install'));
  assert.strictEqual(await page.$('#inst button'), null);
  assert.strictEqual(await page.inputValue('#s-height'), '191', 'a half-typed field survives');
  await shot('12c-install');

  // 13. Reload: comes back from the phone's copy.
  await page.reload();
  await page.waitForSelector('#chart');
  await page.waitForFunction(() => document.querySelector('.sync').textContent.includes('✓'));

  // 14. The day's lists open scrolled to their last entry, and a sync (a full redraw) keeps where they are.
  const today = new Date(2026, 11, 3);
  for (let i = 0; i < 12; i++) db.food_log.push({ id: `late${i}`, datetime: dt(today, `${pad(15 + Math.floor(i / 2))}:${i % 2 ? '30' : '00'}`),
    food_id: 'banana', food: 'Banana', quantity: 1, unit: 'pc', kcal: 105, protein: 1.3, carbs: 27, fat: 0.4, fibre: 3.1 });
  await page.click('.sync');
  await page.waitForFunction(() => document.querySelectorAll('.pf .lr').length >= 16);
  await synced();
  const log = () => page.evaluate(() => { const e = document.querySelector('.pf .scroll'); return { top: e.scrollTop, room: e.scrollHeight - e.clientHeight }; });
  let s = await log();
  assert.ok(s.room > 40, `the food list overflows (${s.room})`);
  assert.ok(Math.abs(s.top - s.room) <= 4, `a list at its end stays there when entries arrive: ${JSON.stringify(s)}`);
  await page.evaluate(() => { document.querySelector('.pf .scroll').scrollTop = 30; });
  await page.click('.sync');
  await synced();
  assert.strictEqual((await log()).top, 30, 'a sync keeps the scroll position');
  await page.click('[data-a=day-prev]');
  await page.click('[data-a=day-next]');
  s = await log();
  assert.ok(Math.abs(s.top - s.room) <= 4, `a day opens at its last entry: ${JSON.stringify(s)}`);
  await shot('14-day-scrolled');

  assert.deepStrictEqual(errors, []);
  console.log('e2e OK:', posts.length, 'batches sent,', db.food_log.length, 'food rows,', db.sport_log.length, 'sport rows');
  await browser.close();
})().catch((e) => { console.error(e); process.exit(1); });
