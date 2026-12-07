/** @OnlyCurrentDoc  Limits this script's access to the one spreadsheet it is attached to. */

/**
 * Energy Balance: Google Sheets backend (Apps Script web app).
 *
 * Install, from the spreadsheet: Extensions → Apps Script, paste this file, run `setup` (it creates the tabs and logs
 * the API key), then Deploy → New deployment → Web app, Execute as: Me, Who has access: Anyone. Copy the /exec URL
 * and the key into the app's settings.
 *
 * Update: paste the new version over the old one, save, then Deploy → Manage deployments → ✎ Edit → Version: New
 * version → Deploy. The URL and the key stay the same; the first call adds any tab or column the new version needs.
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

const SCHEMA = {
  // unit: g (values per 100 g) or unit (values per unit, weight unknown). unit_g: what one unit weighs, for a food in g.
  // default_portion: "unit" when the usual amount (default_qty) is counted in units. tags: "proteins, home cooked".
  foods: ['id', 'name', 'unit', 'kcal', 'protein', 'carbs', 'fat', 'fibre', 'default_qty', 'default_portion', 'unit_g', 'pinned',
    'barcode', 'tags'],
  // met = kcal_per_hour ÷ weight_kg, kept by the app so the rates follow the weight (never shown).
  // icon: bike, dumbbell, badminton… (the app's list), or empty.
  activities: ['id', 'name', 'kcal_per_hour', 'met', 'default_min', 'pinned', 'icon'],
  // size: low (a portion 20 % smaller than usual), high (20 % bigger) or empty; only for a quantity in units.
  food_log: ['id', 'datetime', 'food_id', 'food', 'quantity', 'unit', 'kcal', 'protein', 'carbs', 'fat', 'fibre', 'size'],
  // intensity: low (−20 %), high (+20 %) or empty for the activity's average.
  sport_log: ['id', 'start', 'minutes', 'activity_id', 'activity', 'kcal', 'intensity'],
  settings: ['key', 'value'],
};
// Columns kept as plain text so Sheets never turns them into dates or numbers (barcodes keep leading zeros).
const TEXT_COLS = ['id', 'datetime', 'start', 'food_id', 'activity_id', 'barcode', 'key', 'value', 'unit', 'name', 'food', 'activity',
  'default_portion', 'tags', 'intensity', 'size', 'icon'];

function idCol_(table) { return table === 'settings' ? 'key' : 'id'; }

/** Sets a number format unless Sheets refuses it: a column typed by a table (Format → Convert to table) has its own. */
function tryFormat_(range, f) {
  try { range.setNumberFormat(f); } catch (_) {}
}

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

/** Run once from the editor: creates the tabs and logs the API key. Safe to run again. */
function setup() {
  ensureSchema_(ss_());
  const props = PropertiesService.getScriptProperties();
  if (!props.getProperty('API_KEY')) props.setProperty('API_KEY', Utilities.getUuid().replace(/-/g, ''));
  Logger.log('API key: ' + props.getProperty('API_KEY'));
}

/** Creates the tabs, or adds the columns they miss (at the end), and keeps the text columns as text. */
function ensureSchema_(ss) {
  Object.keys(SCHEMA).forEach(t => {
    const sh = ss.getSheetByName(t) || ss.insertSheet(t);
    const have = headers_(sh);
    const missing = SCHEMA[t].filter(c => have.indexOf(c) < 0);
    if (missing.length) sh.getRange(1, have.length + 1, 1, missing.length).setValues([missing]);
    const h = headers_(sh);
    sh.setFrozenRows(1);
    try { sh.getRange(1, 1, 1, h.length).setFontWeight('bold'); } catch (_) {}
    const rows = sh.getMaxRows() - 1;
    if (rows > 0) {
      h.forEach((c, i) => {
        if (TEXT_COLS.indexOf(c) >= 0) tryFormat_(sh.getRange(2, i + 1, rows, 1), '@');
      });
    }
  });
  PropertiesService.getScriptProperties().setProperty('SCHEMA', JSON.stringify(SCHEMA));
}

/**
 * The first call after a new version is deployed adds the tabs and columns it needs, so updating the script never
 * needs setup. `locked`: the caller already holds the script lock.
 */
function schemaUpToDate_(ss, locked) {
  const props = PropertiesService.getScriptProperties(), want = JSON.stringify(SCHEMA);
  if (props.getProperty('SCHEMA') === want) return;
  const lock = locked ? null : LockService.getScriptLock();
  if (lock) lock.waitLock(25000);
  try {
    if (props.getProperty('SCHEMA') !== want) ensureSchema_(ss);
  } finally {
    if (lock) lock.releaseLock();
  }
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
      const cell = sh.getRange(r + 2, idc + 1);
      tryFormat_(cell, '@');
      cell.setValue(id);
      o[h[idc]] = id;
    }
    out.push(o);
  });
  return out;
}

function appendRow_(sh, h, obj) {
  const r = sh.getLastRow() + 1;
  const range = sh.getRange(r, 1, 1, h.length);
  const base = r > 2 ? sh.getRange(r - 1, 1, 1, h.length).getNumberFormats()[0] : h.map(() => 'General');
  const fmt = h.map((c, i) => (TEXT_COLS.indexOf(c) >= 0 ? '@' : base[i]));
  try {
    range.setNumberFormats([fmt]);
  } catch (_) {
    fmt.forEach((f, i) => tryFormat_(sh.getRange(r, i + 1), f)); // a table's typed columns refuse it: the others one by one
  }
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
    schemaUpToDate_(ss, false);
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
    const ss = ss_();
    schemaUpToDate_(ss, true);
    const applied = applyOps_(ss, body.ops || []);
    return json_({ ok: true, applied });
  } catch (err) {
    return json_({ ok: false, error: String(err) });
  } finally {
    try { lock.releaseLock(); } catch (_) {}
  }
}
