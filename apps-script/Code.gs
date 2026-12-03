/**
 * Energy Balance: Google Sheets backend (Apps Script web app).
 *
 * One-time setup, from the spreadsheet: Extensions → Apps Script, paste this file, run `setup`
 * (it archives the old food log, creates the tabs and logs the API key), then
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
  const id = PropertiesService.getScriptProperties().getProperty('SHEET_ID');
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
  // 3. Default settings.
  const st = ss.getSheetByName('settings');
  const have = readTable_(ss, 'settings').map(r => r.key);
  DEFAULT_SETTINGS.filter(kv => have.indexOf(kv[0]) < 0).forEach(kv => appendRow_(st, headers_(st), { key: kv[0], value: kv[1] }));
  // 4. Remove the empty default "Sheet1" if it is still there.
  const s1 = ss.getSheetByName('Sheet1');
  if (s1 && s1.getLastRow() === 0 && ss.getSheets().length > 1) ss.deleteSheet(s1);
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
