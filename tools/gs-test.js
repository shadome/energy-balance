// Runs apps-script/Code.gs in Node against an in-memory fake of the Sheets API: setup, reads, writes, key check.
// Run: node tools/gs-test.js
const fs = require('fs');
const path = require('path');
const vm = require('vm');
const assert = require('assert');

class Range {
  constructor(sh, r, c, nr, nc) { Object.assign(this, { sh, r, c, nr, nc }); }
  // Like a Sheets table: its typed columns refuse number formats.
  typed() { for (let j = 0; j < this.nc; j++) if (this.sh.typed.has(this.c + j - 1)) throw new Error('Exception: typed column'); }
  cells(f) { const o = []; for (let i = 0; i < this.nr; i++) { const row = []; for (let j = 0; j < this.nc; j++) row.push(f(this.r + i - 1, this.c + j - 1)); o.push(row); } return o; }
  getValues() { return this.cells((i, j) => { const v = (this.sh.data[i] || [])[j]; return v === undefined ? '' : v; }); }
  getFormulas() { return this.cells(() => ''); }
  getNumberFormats() { return this.cells((i, j) => this.sh.fmt[`${i},${j}`] || 'General'); }
  setNumberFormats(f) { this.typed(); f.forEach((row, i) => row.forEach((x, j) => { this.sh.fmt[`${this.r + i - 1},${this.c + j - 1}`] = x; })); return this; }
  setNumberFormat(x) { this.typed(); for (let i = 0; i < this.nr; i++) for (let j = 0; j < this.nc; j++) this.sh.fmt[`${this.r + i - 1},${this.c + j - 1}`] = x; return this; }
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
  constructor(name, data) { this.name = name; this.data = data || []; this.fmt = {}; this.typed = new Set(); }
  getName() { return this.name; }
  setName(n) { this.name = n; }
  getLastRow() { let n = 0; this.data.forEach((r, i) => { if (r.some((v) => v !== '' && v !== undefined)) n = i + 1; }); return n; }
  getLastColumn() { return Math.max(0, ...this.data.map((r) => { let n = 0; r.forEach((v, j) => { if (v !== '' && v !== undefined) n = j + 1; }); return n; })); }
  getMaxRows() { return 1000; }
  getRange(r, c, nr = 1, nc = 1) { return new Range(this, r, c, nr, nc); }
  setFrozenRows() {}
  deleteRow(r) { this.data.splice(r - 1, 1); }
}
const sheets = [new Sheet('Sheet1')];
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
assert.deepStrictEqual(sheets.map((s) => s.name).sort(), ['Sheet1', 'activities', 'food_log', 'foods', 'settings', 'sport_log']);
assert.deepStrictEqual(ss.getSheetByName('activities').data, [['id', 'name', 'kcal_per_hour', 'met', 'default_min', 'pinned', 'icon']]);
assert.ok(props.API_KEY && logs.some((l) => l.includes(props.API_KEY)));
const K = props.API_KEY;
{
  // Nothing is seeded: every list starts empty.
  const t = ctx.doGet({ parameter: { key: K } }).tables;
  assert.deepStrictEqual(Object.keys(t).map((k) => [k, t[k].length]), [['foods', 0], ['activities', 0], ['food_log', 0], ['sport_log', 0], ['settings', 0]]);
}
{
  // A newer version pasted over an older one (no sport_log tab, no met or size column): its first call adds them, no setup.
  sheets.splice(sheets.indexOf(ss.getSheetByName('sport_log')), 1);
  const ash = ss.getSheetByName('activities'), mi = ash.data[0].indexOf('met');
  ash.data = ash.data.map((row) => row.filter((_, j) => j !== mi));
  const fsh = ss.getSheetByName('food_log'), si = fsh.data[0].indexOf('size');
  fsh.data = fsh.data.map((row) => row.filter((_, j) => j !== si));
  props.SCHEMA = 'an older version';
  const t = ctx.doGet({ parameter: { key: K } }).tables;
  assert.deepStrictEqual(t.sport_log, []);
  assert.ok(ss.getSheetByName('sport_log').data[0].includes('intensity') && ash.data[0].includes('met') && fsh.data[0].includes('size'));
  assert.strictEqual(props.SCHEMA, JSON.stringify(vm.runInContext('SCHEMA', ctx)));
}

let r = ctx.doGet({ parameter: { key: 'nope' } });
assert.strictEqual(r.ok, false);
r = ctx.doGet({ parameter: { key: K } });
assert.strictEqual(r.ok, true);

const post = (ops) => ctx.doPost({ postData: { contents: JSON.stringify({ key: K, ops }) } });
r = post([
  { op: 'put', table: 'foods', row: { id: 'f1', name: 'Skyr', unit: 'g', kcal: 63, protein: 11, carbs: 4, fat: 0.2, fibre: 0, default_qty: 150, pinned: 'x', barcode: '0049606042434' } },
  { op: 'put', table: 'food_log', row: { id: 'e1', datetime: '2026-12-03T08:00:00', food_id: 'f1', food: 'Skyr', quantity: 150, unit: 'g', kcal: 94.5, protein: 16.5, carbs: 6, fat: 0.3, fibre: 0 } },
  { op: 'put', table: 'food_log', row: { id: 'e2', datetime: '2026-12-03T09:00:00', food_id: '', food: 'Cake', quantity: 1, unit: 'pc', kcal: 400, protein: 4, carbs: 50, fat: 20, fibre: 1 } },
  { op: 'put', table: 'settings', row: { key: 'maintenance_kcal', value: '2400' } },
  { op: 'put', table: 'settings', row: { key: 'sleep_from', value: '01:00' } },
]);
assert.deepStrictEqual(r, { ok: true, applied: 5 });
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
assert.strictEqual(r.tables.settings.find((s) => s.key === 'sleep_from').value, '01:00', 'times stay text');
assert.strictEqual(r.tables.settings.length, 2);
assert.strictEqual(post([{ op: 'put', table: 'nope', row: { id: 'x' } }]).ok, false);
assert.strictEqual(post([{ op: 'put', table: 'portions', row: { id: 'p1' } }]).ok, false, 'portions are gone: units are a foods column');
r = post([{ op: 'put', table: 'foods', row: { id: 'f1', unit_g: 125, default_portion: 'unit', tags: '1, 2' } }]);
assert.strictEqual(ctx.doGet({ parameter: { key: K } }).tables.foods[0].tags, '1, 2', 'tags stay text');
// The same on a write: a put into a tab the sheet still lacks goes through.
sheets.splice(sheets.indexOf(ss.getSheetByName('sport_log')), 1);
props.SCHEMA = 'an older version';
assert.deepStrictEqual(post([{ op: 'put', table: 'sport_log', row: { id: 's1', start: '2026-12-03T18:00:00', minutes: 60, activity: 'Run', kcal: 700, intensity: 'high' } }]), { ok: true, applied: 1 });
assert.strictEqual(ctx.doGet({ parameter: { key: K } }).tables.sport_log[0].intensity, 'high');
{
  // Tabs turned into Sheets tables (typed columns): the new version's first call, reads and writes all go through.
  const fsh = ss.getSheetByName('foods'), ash = ss.getSheetByName('activities');
  fsh.typed = new Set([0, 1, 3, 10]);
  ash.typed = new Set([0, 2]);
  props.SCHEMA = 'an older version';
  assert.strictEqual(ctx.doGet({ parameter: { key: K } }).ok, true);
  assert.strictEqual(props.SCHEMA, JSON.stringify(vm.runInContext('SCHEMA', ctx)));
  assert.deepStrictEqual(post([
    { op: 'put', table: 'foods', row: { id: 'f2', name: 'Tofu', unit: 'g', kcal: 120, barcode: '0123' } },
    { op: 'put', table: 'activities', row: { id: 'a1', name: 'Badminton', kcal_per_hour: 665, met: 7 } },
  ]), { ok: true, applied: 2 });
  fsh.data.push(['', 'Typed by hand', 'g', 50]);
  const t = ctx.doGet({ parameter: { key: K } }).tables;
  assert.strictEqual(t.foods.find((f) => f.id === 'f2').barcode, '0123', 'untyped text columns still keep text');
  assert.ok(t.foods.find((f) => f.name === 'Typed by hand').id.length > 10);
  assert.strictEqual(t.activities[0].met, 7);
}
console.log('Code.gs OK');
