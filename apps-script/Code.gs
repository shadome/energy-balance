/** @OnlyCurrentDoc  Limits this script's access to the one spreadsheet it is attached to. */

/**
 * Energy Balance: Google Sheets backend (Apps Script web app).
 *
 * One-time setup, from the spreadsheet: Extensions → Apps Script, paste this file, set BODY_KG below, run `setup`
 * (it archives the old food log, creates the tabs, adds starter foods and activities, and logs the API key), then
 * Deploy → New deployment (or Manage deployments → edit → New version) → Web app,
 * Execute as: Me, Who has access: Anyone. Copy the /exec URL and the key into the app's settings.
 *
 * API (every call carries the key):
 *   GET  <url>?key=K                          → { ok, tables: { foods: [...], activities, food_log, sport_log, settings } }
 *   POST <url>  body {"key":K,"ops":[...]}     → { ok, applied }
 *        op = {"op":"put","table":T,"row":{...}}   insert, or update the row with the same id (only the given columns)
 *           | {"op":"del","table":T,"id":ID}      delete the row with that id (no error if absent)
 * Send the POST body as text/plain so the browser does not need a CORS preflight.
 */

// The spreadsheet's id, from its address (…/spreadsheets/d/<id>/edit). Leave empty when this script was
// opened from the spreadsheet itself (Extensions → Apps Script). A SHEET_ID script property also works.
// Using an id needs access to all your spreadsheets: then also delete the @OnlyCurrentDoc line at the top.
const SHEET_ID = '';

// Your weight, used only by setup() to work out the starter activities' kcal per hour (MET × kg).
const BODY_KG = 75;

// Starter lists, written by setup() into the foods / activities tabs only while they are empty.
// Typical table values per 100 g (or 100 ml, or per piece for "pc"): check against your labels and edit freely.
// [name, unit, kcal, protein, carbs, fat, fibre, usual quantity, pinned]
const STARTER_FOODS = [
  ['Porridge oats', 'g', 372, 13.5, 58.7, 7, 10, 60, ''],
  ['Muesli, no added sugar', 'g', 363, 10, 60, 6.5, 8, 60, ''],
  ['Semi-skimmed milk', 'ml', 46, 3.4, 4.8, 1.6, 0, 200, ''],
  ['Plain yogurt (125 g pot)', 'pc', 60, 5, 6, 1.5, 0, 1, ''],
  ['Skyr / fromage blanc 0%', 'g', 57, 10, 4, 0.2, 0, 150, ''],
  ['Banana', 'pc', 105, 1.3, 27, 0.4, 3.1, 1, 'x'],
  ['Apple', 'pc', 95, 0.5, 25, 0.3, 4.4, 1, 'x'],
  ['Orange', 'pc', 62, 1.2, 15.4, 0.2, 3.1, 1, ''],
  ['Baguette', 'g', 274, 9.4, 56, 1.3, 2.9, 60, ''],
  ['Wholemeal bread', 'g', 247, 13, 41, 3.4, 7, 60, ''],
  ['Butter', 'g', 745, 0.7, 0.6, 82, 0, 10, ''],
  ['Jam', 'g', 250, 0.4, 60, 0.1, 1, 20, ''],
  ['Honey', 'g', 304, 0.3, 82, 0, 0.2, 15, ''],
  ['Egg', 'pc', 72, 6.3, 0.4, 4.8, 0, 2, ''],
  ['Coffee, black', 'pc', 2, 0.3, 0, 0, 0, 1, 'x'],
  ['Coffee with milk', 'pc', 25, 1.3, 1.9, 1.3, 0, 1, ''],
  ['Pasta, cooked', 'g', 158, 5.8, 31, 0.9, 1.8, 250, ''],
  ['Rice, cooked', 'g', 130, 2.7, 28, 0.3, 0.4, 200, ''],
  ['Potatoes, boiled', 'g', 87, 1.9, 20, 0.1, 1.8, 250, ''],
  ['Lentils, cooked', 'g', 116, 9, 20, 0.4, 7.9, 200, ''],
  ['Chicken breast, cooked', 'g', 165, 31, 0, 3.6, 0, 150, ''],
  ['Minced beef 5%, raw', 'g', 125, 21, 0, 5, 0, 125, ''],
  ['Salmon fillet, cooked', 'g', 206, 22, 0, 13, 0, 130, ''],
  ['Tuna in water, drained', 'g', 116, 26, 0, 1, 0, 100, ''],
  ['Ham (jambon blanc)', 'g', 115, 20, 1, 3.5, 0, 45, ''],
  ['Emmental / Comté', 'g', 390, 28, 0, 31, 0, 30, ''],
  ['Green beans, cooked', 'g', 35, 1.9, 7.9, 0.3, 3.2, 150, ''],
  ['Mixed salad', 'g', 15, 1.4, 2.9, 0.2, 1.3, 80, ''],
  ['Tomato', 'pc', 22, 1.1, 4.8, 0.2, 1.5, 1, ''],
  ['Olive oil', 'g', 884, 0, 0, 100, 0, 10, ''],
  ['Dark chocolate 70%', 'g', 598, 7.8, 46, 43, 11, 20, ''],
  ['Almonds', 'g', 579, 21, 22, 50, 12.5, 25, ''],
  ['Whey protein', 'g', 380, 78, 6, 6, 0, 30, ''],
  ['Orange juice', 'ml', 45, 0.7, 10.4, 0.2, 0.2, 200, ''],
  ['Beer 5% (33 cl)', 'pc', 140, 1.5, 11, 0, 0, 1, ''],
  ['Wine (12.5 cl glass)', 'pc', 85, 0.1, 2.6, 0, 0, 1, ''],
];
// [name, MET (total energy as a multiple of resting), usual minutes, pinned]
// METs from the Compendium of Physical Activities (Ainsworth et al., 2011; 2024 update). kcal per hour = MET × BODY_KG,
// written once by setup(). They are averages for the effort named: a heart-rate watch gives better per-session figures.
const STARTER_ACTIVITIES = [
  ['Badminton, training', 7, 90, 'x'],
  ['Badminton, coaching', 4, 120, ''],
  ['Running ~10 km/h', 9.8, 45, ''],
  ['Cycling 16-19 km/h, easy', 6.8, 30, ''],
  ['Cycling 19-22 km/h, moderate', 8, 30, ''],
  ['Walking ~5 km/h', 3.5, 30, 'x'],
  ['Strength training', 5, 60, ''],
  ['Swimming crawl, slow', 5.8, 45, ''],
  ['Swimming crawl, fast', 9.8, 45, ''],
  ['Hiking', 6, 120, ''],
  ['Yoga / stretching', 2.5, 30, ''],
];

const SCHEMA = {
  foods: ['id', 'name', 'unit', 'kcal', 'protein', 'carbs', 'fat', 'fibre', 'default_qty', 'pinned', 'barcode'],
  activities: ['id', 'name', 'kcal_per_hour', 'default_min', 'pinned'],
  food_log: ['id', 'datetime', 'food_id', 'food', 'quantity', 'unit', 'kcal', 'protein', 'carbs', 'fat', 'fibre'],
  sport_log: ['id', 'start', 'minutes', 'activity_id', 'activity', 'kcal'],
  settings: ['key', 'value'],
};
// Columns kept as plain text so Sheets never turns them into dates or numbers (barcodes keep leading zeros).
const TEXT_COLS = ['id', 'datetime', 'start', 'food_id', 'activity_id', 'barcode', 'key', 'value', 'unit', 'name', 'food', 'activity'];
const DEFAULT_SETTINGS = [['maintenance_kcal', '2200'], ['sleep_from', '01:00'], ['sleep_to', '09:00'], ['sleep_ratio', '0.65']];
const OLD_LOG_HEADER = 'id,datetime,food,quantity';

function idCol_(table) { return table === 'settings' ? 'key' : 'id'; }

function ss_() {
  const id = PropertiesService.getScriptProperties().getProperty('SHEET_ID') || SHEET_ID;
  return id ? SpreadsheetApp.openById(id) : SpreadsheetApp.getActiveSpreadsheet();
}

function headers_(sh) {
  const n = sh.getLastColumn();
  if (n < 1) return [];
  const h = sh.getRange(1, 1, 1, n).getValues()[0].map(v => String(v).trim().toLowerCase());
  while (h.length && !h[h.length - 1]) h.pop();
  return h;
}

/** Run once from the editor. Safe to run again. */
function setup() {
  const ss = ss_();
  // 1. The old food log (columns id, datetime, food, quantity) becomes the "archive" tab, untouched.
  ss.getSheets().forEach(sh => {
    const name = sh.getName();
    if (name.indexOf('archive') === 0) return;
    if (headers_(sh).join(',') !== OLD_LOG_HEADER) return;
    let target = 'archive', i = 2;
    while (ss.getSheetByName(target)) target = 'archive ' + i++;
    sh.setName(target);
    Logger.log('Old log "' + name + '" renamed to "' + target + '" (' + Math.max(0, sh.getLastRow() - 1) + ' rows)');
  });
  // 2. Create the tabs, or add the columns they miss.
  Object.keys(SCHEMA).forEach(t => {
    const sh = ss.getSheetByName(t) || ss.insertSheet(t);
    const have = headers_(sh);
    const missing = SCHEMA[t].filter(c => have.indexOf(c) < 0);
    if (missing.length) sh.getRange(1, have.length + 1, 1, missing.length).setValues([missing]);
    const h = headers_(sh);
    sh.setFrozenRows(1);
    sh.getRange(1, 1, 1, h.length).setFontWeight('bold');
    const rows = sh.getMaxRows() - 1;
    if (rows > 0) {
      h.forEach((c, i) => {
        if (TEXT_COLS.indexOf(c) >= 0) sh.getRange(2, i + 1, rows, 1).setNumberFormat('@');
      });
    }
  });
  // 3. Default settings, and the starter lists if those tabs are empty.
  const st = ss.getSheetByName('settings');
  const have = readTable_(ss, 'settings').map(r => r.key);
  appendRows_(st, headers_(st), DEFAULT_SETTINGS.filter(kv => have.indexOf(kv[0]) < 0).map(kv => ({ key: kv[0], value: kv[1] })));
  const starters = {
    foods: STARTER_FOODS.map(f => ({ name: f[0], unit: f[1], kcal: f[2], protein: f[3], carbs: f[4], fat: f[5], fibre: f[6], default_qty: f[7], pinned: f[8] })),
    activities: STARTER_ACTIVITIES.map(a => ({ name: a[0], kcal_per_hour: Math.round(a[1] * BODY_KG), default_min: a[2], pinned: a[3] })),
  };
  Object.keys(starters).forEach(t => {
    if (readTable_(ss, t).length) return;
    const sh = ss.getSheetByName(t);
    appendRows_(sh, headers_(sh), starters[t].map(o => Object.assign({ id: Utilities.getUuid() }, o)));
    Logger.log('Added ' + starters[t].length + ' starter rows to ' + t);
  });
  // 4. Remove empty extra tabs, such as the default "Sheet1" (whatever its name in your language).
  ss.getSheets().forEach(sh => {
    if (!(sh.getName() in SCHEMA) && sh.getLastRow() === 0 && sh.getLastColumn() === 0) ss.deleteSheet(sh);
  });
  // 5. The API key.
  const props = PropertiesService.getScriptProperties();
  if (!props.getProperty('API_KEY')) props.setProperty('API_KEY', Utilities.getUuid().replace(/-/g, ''));
  Logger.log('API key: ' + props.getProperty('API_KEY'));
}

function cellOut_(v, tz) {
  if (v instanceof Date) {
    return v.getFullYear() < 1900
      ? Utilities.formatDate(v, tz, 'HH:mm') // a time typed into a cell
      : Utilities.formatDate(v, tz, "yyyy-MM-dd'T'HH:mm:ss");
  }
  return v;
}

/** All non-empty rows of a tab as objects keyed by header. Rows typed in by hand without an id get one. */
function readTable_(ss, t) {
  const sh = ss.getSheetByName(t);
  if (!sh) return [];
  const h = headers_(sh), n = sh.getLastRow() - 1;
  if (n < 1 || !h.length) return [];
  const tz = ss.getSpreadsheetTimeZone();
  const vals = sh.getRange(2, 1, n, h.length).getValues();
  const idc = h.indexOf(idCol_(t));
  const out = [];
  vals.forEach((row, r) => {
    if (row.every(v => v === '' || v === null)) return;
    const o = {};
    h.forEach((c, i) => { if (c) o[c] = cellOut_(row[i], tz); });
    if (idc >= 0 && String(o[h[idc]]).trim() === '' && t !== 'settings') {
      const id = Utilities.getUuid();
      sh.getRange(r + 2, idc + 1).setNumberFormat('@').setValue(id);
      o[h[idc]] = id;
    }
    out.push(o);
  });
  return out;
}

/** Appends several rows at once (text columns formatted as text first). */
function appendRows_(sh, h, objs) {
  if (!objs.length) return;
  const range = sh.getRange(sh.getLastRow() + 1, 1, objs.length, h.length);
  range.setNumberFormats(objs.map(() => h.map(c => (TEXT_COLS.indexOf(c) >= 0 ? '@' : 'General'))));
  range.setValues(objs.map(o => h.map(c => (c in o ? o[c] : ''))));
}

function appendRow_(sh, h, obj) {
  const r = sh.getLastRow() + 1;
  const range = sh.getRange(r, 1, 1, h.length);
  const base = r > 2 ? sh.getRange(r - 1, 1, 1, h.length).getNumberFormats()[0] : h.map(() => 'General');
  range.setNumberFormats([h.map((c, i) => (TEXT_COLS.indexOf(c) >= 0 ? '@' : base[i]))]);
  range.setValues([h.map(c => (c in obj ? obj[c] : ''))]);
}

function applyOps_(ss, ops) {
  const cache = {};
  const tab = t => {
    if (cache[t]) return cache[t];
    if (!SCHEMA[t]) throw new Error('unknown table ' + t);
    const sh = ss.getSheetByName(t);
    if (!sh) throw new Error('missing tab ' + t + ' (run setup)');
    const h = headers_(sh), n = sh.getLastRow() - 1, idc = h.indexOf(idCol_(t));
    const ids = n > 0 ? sh.getRange(2, idc + 1, n, 1).getValues().map(r => String(r[0]).trim()) : [];
    return (cache[t] = { sh, h, ids });
  };
  let applied = 0;
  ops.forEach(op => {
    const T = tab(op.table);
    if (op.op === 'put') {
      const row = op.row || {};
      const id = String(row[idCol_(op.table)] || '').trim();
      if (!id) throw new Error('put without ' + idCol_(op.table));
      const i = T.ids.indexOf(id);
      if (i < 0) {
        appendRow_(T.sh, T.h, row);
        T.ids.push(id);
      } else {
        // Update only the named columns; formulas in other columns are kept.
        const range = T.sh.getRange(i + 2, 1, 1, T.h.length);
        const vals = range.getValues()[0], f = range.getFormulas()[0];
        const out = vals.map((v, k) => f[k] || v);
        T.h.forEach((c, k) => { if (c in row) out[k] = row[c]; });
        range.setValues([out]);
      }
      applied++;
    } else if (op.op === 'del') {
      const i = T.ids.indexOf(String(op.id).trim());
      if (i >= 0) {
        T.sh.deleteRow(i + 2);
        T.ids.splice(i, 1);
      }
      applied++;
    } else {
      throw new Error('unknown op ' + op.op);
    }
  });
  return applied;
}

function json_(o) {
  return ContentService.createTextOutput(JSON.stringify(o)).setMimeType(ContentService.MimeType.JSON);
}

function keyOk_(k) {
  const want = PropertiesService.getScriptProperties().getProperty('API_KEY');
  return !!want && k === want;
}

function doGet(e) {
  try {
    if (!keyOk_(e.parameter.key)) return json_({ ok: false, error: 'bad key' });
    const ss = ss_();
    const tables = {};
    Object.keys(SCHEMA).forEach(t => (tables[t] = readTable_(ss, t)));
    return json_({ ok: true, tables });
  } catch (err) {
    return json_({ ok: false, error: String(err) });
  }
}

function doPost(e) {
  const lock = LockService.getScriptLock();
  try {
    const body = JSON.parse(e.postData.contents);
    if (!keyOk_(body.key)) return json_({ ok: false, error: 'bad key' });
    lock.waitLock(25000);
    const applied = applyOps_(ss_(), body.ops || []);
    return json_({ ok: true, applied });
  } catch (err) {
    return json_({ ok: false, error: String(err) });
  } finally {
    try { lock.releaseLock(); } catch (_) {}
  }
}
