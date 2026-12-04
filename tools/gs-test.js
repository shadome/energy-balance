// Runs apps-script/Code.gs in Node against an in-memory fake of the Sheets API: migration, reads, writes, key check.
// Run: node tools/gs-test.js
const fs = require('fs');
const path = require('path');
const vm = require('vm');
const assert = require('assert');

class Range {
  constructor(sh, r, c, nr, nc) { Object.assign(this, { sh, r, c, nr, nc }); }
  cells(f) { const o = []; for (let i = 0; i < this.nr; i++) { const row = []; for (let j = 0; j < this.nc; j++) row.push(f(this.r + i - 1, this.c + j - 1)); o.push(row); } return o; }
  getValues() { return this.cells((i, j) => { const v = (this.sh.data[i] || [])[j]; return v === undefined ? '' : v; }); }
  getFormulas() { return this.cells(() => ''); }
  getNumberFormats() { return this.cells((i, j) => this.sh.fmt[`${i},${j}`] || 'General'); }
  setNumberFormats(f) { f.forEach((row, i) => row.forEach((x, j) => { this.sh.fmt[`${this.r + i - 1},${this.c + j - 1}`] = x; })); return this; }
  setNumberFormat(x) { for (let i = 0; i < this.nr; i++) for (let j = 0; j < this.nc; j++) this.sh.fmt[`${this.r + i - 1},${this.c + j - 1}`] = x; return this; }
  setValues(v) {
    v.forEach((row, i) => row.forEach((x, j) => {
      const ri = this.r + i - 1, cj = this.c + j - 1;
      while (this.sh.data.length <= ri) this.sh.data.push([]);
      // Like Sheets: text typed into a General cell that looks like a number becomes a number.
      const f = this.sh.fmt[`${ri},${cj}`];
      this.sh.data[ri][cj] = f !== '@' && typeof x === 'string' && /^\d+(\.\d+)?$/.test(x) ? Number(x) : x;
    }));
    return this;
  }
  setValue(x) { return this.setValues([[x]]); }
  setFontWeight() { return this; }
}
class Sheet {
  constructor(name, data) { this.name = name; this.data = data || []; this.fmt = {}; }
  getName() { return this.name; }
  setName(n) { this.name = n; }
  getLastRow() { let n = 0; this.data.forEach((r, i) => { if (r.some((v) => v !== '' && v !== undefined)) n = i + 1; }); return n; }
  getLastColumn() { return Math.max(0, ...this.data.map((r) => { let n = 0; r.forEach((v, j) => { if (v !== '' && v !== undefined) n = j + 1; }); return n; })); }
  getMaxRows() { return 1000; }
  getRange(r, c, nr = 1, nc = 1) { return new Range(this, r, c, nr, nc); }
  setFrozenRows() {}
  deleteRow(r) { this.data.splice(r - 1, 1); }
}
const sheets = [new Sheet('Sheet1', [['id', 'datetime', 'food', 'quantity'], ['u1', '2026-03-31T08:00:00', 'oatmeal', '1 bowl']]), new Sheet('Feuille 1')];
const ss = {
  getSheets: () => sheets.slice(),
  getSheetByName: (n) => sheets.find((s) => s.name === n) || null,
  insertSheet: (n) => { const s = new Sheet(n); sheets.push(s); return s; },
  deleteSheet: (s) => sheets.splice(sheets.indexOf(s), 1),
  getSpreadsheetTimeZone: () => 'UTC',
};
const props = {};
let uuid = 0;
const logs = [];
const ctx = {
  SpreadsheetApp: { getActiveSpreadsheet: () => ss, openById: () => ss },
  PropertiesService: { getScriptProperties: () => ({ getProperty: (k) => props[k] || null, setProperty: (k, v) => { props[k] = v; } }) },
  Utilities: { getUuid: () => `00000000-0000-4000-8000-${String(++uuid).padStart(12, '0')}`, formatDate: (d, tz, f) => (f === 'HH:mm' ? d.toISOString().slice(11, 16) : d.toISOString().slice(0, 19)) },
  Logger: { log: (m) => logs.push(m) },
  LockService: { getScriptLock: () => ({ waitLock() {}, releaseLock() {} }) },
  ContentService: { MimeType: { JSON: 'json' }, createTextOutput: (t) => ({ setMimeType: () => JSON.parse(t) }) },
};
vm.createContext(ctx);
vm.runInContext(fs.readFileSync(path.join(__dirname, '..', 'apps-script', 'Code.gs'), 'utf8'), ctx);

ctx.setup();
ctx.setup(); // safe twice
const names = sheets.map((s) => s.name).sort();
assert.strictEqual(ss.getSheetByName('foods').getLastRow() - 1, vm.runInContext('STARTER_FOODS.length', ctx), 'setup twice adds no duplicates');
assert.deepStrictEqual(names, ['activities', 'archive', 'food_log', 'foods', 'portions', 'settings', 'sport_log']);
assert.strictEqual(ss.getSheetByName('archive').data[1][2], 'oatmeal');
assert.ok(props.API_KEY && logs.some((l) => l.includes(props.API_KEY)));
const starterFoods = ss.getSheetByName('foods').getLastRow() - 1;
{
  // Starter activities carry their MET; kcal per hour = MET × 75 kg until the weight is set in the app.
  const a = ctx.doGet({ parameter: { key: props.API_KEY } }).tables.activities;
  assert.deepStrictEqual(a.map((x) => x.name), ['Badminton', 'Cycling ~18 km/h', 'Walking ~5 km/h', 'Strength training', 'Swimming']);
  const bad = a.find((x) => x.name === 'Badminton');
  assert.deepStrictEqual([bad.met, bad.kcal_per_hour, bad.pinned], [7, 525, 'x']);
  // A sheet set up with the first starter list, made with BODY_KG = 68 and no met column: the unchanged first starters
  // are renamed or removed, and every activity left gets a MET (its kcal per hour ÷ 68), edited and own ones included.
  const ash = ss.getSheetByName('activities'), sset = ss.getSheetByName('settings');
  ash.data = [['id', 'name', 'kcal_per_hour', 'default_min', 'pinned'],
    ['a1', 'Running ~10 km/h', 666, 45, ''], ['a2', 'Hiking', 408, 120, ''], ['a3', 'Walking ~5 km/h', 238, 30, 'x'],
    ['a4', 'Badminton (training)', 476, 90, 'x'], ['a5', 'My climbing', 500, 90, ''], ['a6', 'Swimming, moderate', 400, 45, ''],
    ['a7', 'Badminton (coaching)', 272, 120, '']];
  const keep = sset.data;
  sset.data = keep.filter((r) => r[0] !== 'weight_kg');
  ctx.setup();
  const t = ctx.doGet({ parameter: { key: props.API_KEY } }).tables;
  assert.deepStrictEqual(t.activities.map((x) => [x.id, x.name, x.met, x.kcal_per_hour]), [
    ['a3', 'Walking ~5 km/h', 3.5, 238], ['a4', 'Badminton', 7, 476], ['a5', 'My climbing', 7.353, 500],
    ['a6', 'Swimming, moderate', 5.882, 400]]);
  assert.strictEqual(t.settings.find((x) => x.key === 'weight_kg').value, '68');
  const before = JSON.stringify(t.activities);
  ctx.setup(); // again: nothing changes
  assert.strictEqual(JSON.stringify(ctx.doGet({ parameter: { key: props.API_KEY } }).tables.activities), before);
  ash.data.splice(1);
  ctx.setup();
  assert.strictEqual(ctx.doGet({ parameter: { key: props.API_KEY } }).tables.activities.find((x) => x.name === 'Badminton').kcal_per_hour, 476, 'starters at the set weight');
}
{
  // Every starter food is per 100 g or 100 ml, with portions; no meat, no drink without calories.
  const t = ctx.doGet({ parameter: { key: props.API_KEY } }).tables;
  assert.ok(t.foods.every((f) => f.unit === 'g' || f.unit === 'ml'));
  assert.ok(t.foods.every((f) => f.kcal > 10), 'no calorie-free food');
  assert.ok(!t.foods.some((f) => /chicken|beef|ham|pork|salmon|tuna|fish|coffee, black/i.test(f.name)), 'vegetarian, no zero-calorie drinks');
  assert.ok(t.foods.some((f) => f.name === 'Tofu, firm'));
  assert.ok(t.foods.every((f) => t.portions.some((p) => p.food_id === f.id)), 'each food has a portion');
  const bag = t.foods.find((f) => f.name === 'Baguette');
  assert.strictEqual(bag.default_portion, 'piece');
  assert.strictEqual(bag.default_qty, 1);
  assert.deepStrictEqual(t.portions.filter((p) => p.food_id === bag.id).map((p) => [p.portion, p.size]), [['piece', 250], ['half', 125], ['quarter', 62], ['slice', 25]]);
  const usualOk = t.foods.every((f) => f.default_portion === '' || t.portions.some((p) => p.food_id === f.id && p.portion === f.default_portion));
  assert.ok(usualOk, 'each usual portion exists');
}
{
  // A sheet set up with the first starter list: unchanged rows are upgraded in place, edited and own rows are kept.
  const fsh = ss.getSheetByName('foods'), psh = ss.getSheetByName('portions');
  fsh.data.splice(1);
  psh.data.splice(1);
  const h = fsh.data[0];
  const row = (o) => h.map((c) => (c in o ? o[c] : ''));
  fsh.data.push(row({ id: 'o1', name: 'Banana', unit: 'pc', kcal: 105, default_qty: 1, pinned: 'x' }));
  fsh.data.push(row({ id: 'o2', name: 'Chicken breast, cooked', unit: 'g', kcal: 165, default_qty: 150 }));
  fsh.data.push(row({ id: 'o3', name: 'Coffee, black', unit: 'pc', kcal: 2, default_qty: 1, pinned: 'x' }));
  fsh.data.push(row({ id: 'o4', name: 'Wine (12.5 cl glass)', unit: 'pc', kcal: 85, default_qty: 1 }));
  fsh.data.push(row({ id: 'o5', name: 'Apple', unit: 'pc', kcal: 80, default_qty: 1 })); // edited: kept
  fsh.data.push(row({ id: 'o6', name: 'My granola', unit: 'g', kcal: 450, default_qty: 50 }));
  fsh.data.push(row({ id: 'o7', name: 'Salmon fillet, cooked', unit: 'g', kcal: 206, default_qty: 1, default_portion: 'fillet' }));
  psh.data.push(psh.data[0].map((c) => ({ id: 'q7', food_id: 'o7', food: 'Salmon fillet, cooked', portion: 'fillet', size: 130 })[c]));
  fsh.data.push(row({ id: 'o8', name: 'Porridge oats', unit: 'g', kcal: 372, default_qty: 1, default_portion: 'bowl' }));
  psh.data.push(psh.data[0].map((c) => ({ id: 'q8', food_id: 'o8', food: 'Porridge oats', portion: 'bowl', size: 45 })[c]));
  ctx.setup();
  let t = ctx.doGet({ parameter: { key: props.API_KEY } }).tables;
  const added = t.foods.filter((f) => !/^o\d$/.test(f.id)).map((f) => f.name);
  assert.deepStrictEqual(added, ['Tofu, firm', 'Chickpeas, cooked'], 'new vegetarian starters added once');
  t = { foods: t.foods.filter((f) => /^o\d$/.test(f.id)), portions: t.portions.filter((p) => /^o\d$/.test(p.food_id)) };
  assert.deepStrictEqual(t.foods.map((f) => f.id), ['o1', 'o4', 'o5', 'o6', 'o8'], 'fish removed even with portions');
  assert.deepStrictEqual(t.portions.filter((p) => p.food_id === 'o8').map((p) => p.size), [45], 'portions you set are kept');
  const banana = t.foods[0];
  assert.deepStrictEqual([banana.unit, banana.kcal, banana.default_portion, banana.pinned], ['g', 89, 'piece', 'x']);
  assert.deepStrictEqual([t.foods[1].name, t.foods[1].unit, t.foods[1].default_portion], ['Wine, red or white', 'ml', 'glass']);
  assert.deepStrictEqual([t.foods[2].unit, t.foods[2].kcal], ['pc', 80]);
  assert.deepStrictEqual(t.portions.filter((p) => p.food_id !== 'o8').map((p) => [p.food_id, p.portion]), [['o1', 'piece'], ['o4', 'glass'], ['o4', 'bottle']]);
  const before = JSON.stringify(ctx.doGet({ parameter: { key: props.API_KEY } }).tables);
  ctx.setup(); // again: nothing changes
  assert.strictEqual(JSON.stringify(ctx.doGet({ parameter: { key: props.API_KEY } }).tables), before);
}
const starterActs = ss.getSheetByName('activities').getLastRow() - 1;
assert.ok(starterFoods > 20 && starterActs === 5, 'starter lists written once');
ss.getSheetByName('foods').data.splice(1); // start the write tests from empty lists
ss.getSheetByName('portions').data.splice(1);
ss.getSheetByName('activities').data.splice(1);
const K = props.API_KEY;
{
  // A newer version pasted over an older one (no portions tab, no met column): its first call adds them, no setup.
  sheets.splice(sheets.indexOf(ss.getSheetByName('portions')), 1);
  const ash = ss.getSheetByName('activities'), mi = ash.data[0].indexOf('met');
  ash.data = ash.data.map((row) => row.filter((_, j) => j !== mi));
  props.SCHEMA = 'an older version';
  const t = ctx.doGet({ parameter: { key: K } }).tables;
  assert.deepStrictEqual(t.portions, []);
  assert.ok(ss.getSheetByName('portions') && ash.data[0].includes('met'));
  assert.strictEqual(props.SCHEMA, JSON.stringify(vm.runInContext('SCHEMA', ctx)));
}

let r = ctx.doGet({ parameter: { key: 'nope' } });
assert.strictEqual(r.ok, false);
r = ctx.doGet({ parameter: { key: K } });
assert.strictEqual(r.ok, true);
assert.strictEqual(r.tables.settings.length, 5);
assert.strictEqual(r.tables.settings.find((s) => s.key === 'sleep_from').value, '01:00');
assert.strictEqual(r.tables.settings.find((s) => s.key === 'maintenance_kcal').value, 'auto');

const post = (ops) => ctx.doPost({ postData: { contents: JSON.stringify({ key: K, ops }) } });
r = post([
  { op: 'put', table: 'foods', row: { id: 'f1', name: 'Skyr', unit: 'g', kcal: 63, protein: 11, carbs: 4, fat: 0.2, fibre: 0, default_qty: 150, pinned: 'x', barcode: '0049606042434' } },
  { op: 'put', table: 'food_log', row: { id: 'e1', datetime: '2026-12-03T08:00:00', food_id: 'f1', food: 'Skyr', quantity: 150, unit: 'g', kcal: 94.5, protein: 16.5, carbs: 6, fat: 0.3, fibre: 0 } },
  { op: 'put', table: 'food_log', row: { id: 'e2', datetime: '2026-12-03T09:00:00', food_id: '', food: 'Cake', quantity: 1, unit: 'pc', kcal: 400, protein: 4, carbs: 50, fat: 20, fibre: 1 } },
  { op: 'put', table: 'settings', row: { key: 'maintenance_kcal', value: '2400' } },
]);
assert.deepStrictEqual(r, { ok: true, applied: 4 });
r = post([{ op: 'put', table: 'food_log', row: { id: 'e1', quantity: 200, kcal: 126 } }, { op: 'del', table: 'food_log', id: 'e2' }, { op: 'del', table: 'food_log', id: 'missing' }]);
assert.strictEqual(r.ok, true);
// A row typed by hand, without an id, gets one.
ss.getSheetByName('food_log').data.push(['', '2026-12-03T12:00:00', '', 'Apple', 1, 'pc', 52]);
r = ctx.doGet({ parameter: { key: K } });
const log = r.tables.food_log;
assert.strictEqual(log.length, 2);
assert.strictEqual(log[0].quantity, 200);
assert.strictEqual(log[0].kcal, 126);
assert.strictEqual(log[0].datetime, '2026-12-03T08:00:00');
assert.ok(log[1].id.length > 10 && log[1].food === 'Apple');
assert.strictEqual(r.tables.foods[0].barcode, '0049606042434', 'barcode keeps its leading zero');
assert.strictEqual(r.tables.settings.find((s) => s.key === 'maintenance_kcal').value, '2400');
assert.strictEqual(r.tables.settings.length, 5);
assert.strictEqual(post([{ op: 'put', table: 'nope', row: { id: 'x' } }]).ok, false);
r = post([{ op: 'put', table: 'portions', row: { id: 'p1', food_id: 'f1', food: 'Skyr', portion: '1', size: 150 } }]);
assert.strictEqual(ctx.doGet({ parameter: { key: K } }).tables.portions[0].portion, '1', 'portion names stay text');
// The same on a write: a put into a tab the sheet still lacks goes through.
sheets.splice(sheets.indexOf(ss.getSheetByName('portions')), 1);
props.SCHEMA = 'an older version';
assert.deepStrictEqual(post([{ op: 'put', table: 'portions', row: { id: 'p2', food_id: 'f1', food: 'Skyr', portion: 'pot', size: 150 } }]), { ok: true, applied: 1 });
assert.strictEqual(ctx.doGet({ parameter: { key: K } }).tables.portions[0].size, 150);
console.log('Code.gs OK');
