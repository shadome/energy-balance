/** @OnlyCurrentDoc  Limits this script's access to the one spreadsheet it is attached to. */

/**
 * Energy Balance: Google Sheets backend (Apps Script web app).
 *
 * One-time setup, from the spreadsheet: Extensions → Apps Script, paste this file, run `setup`
 * (it archives the old food log, creates the tabs, adds starter foods and activities, and logs the API key), then
 * Deploy → New deployment (or Manage deployments → edit → New version) → Web app,
 * Execute as: Me, Who has access: Anyone. Copy the /exec URL and the key into the app's settings.
 *
 * Updating: paste the new version over the old one, save, then Deploy → Manage deployments → ✎ Edit →
 * Version: New version → Deploy. The URL and the key stay the same, and the first call adds any tab or column the
 * new version needs: no need to run setup again.
 *
 * API (every call carries the key):
 *   GET  <url>?key=K                          → { ok, tables: { foods: [...], portions, activities, food_log, sport_log, settings } }
 *   POST <url>  body {"key":K,"ops":[...]}     → { ok, applied }
 *        op = {"op":"put","table":T,"row":{...}}   insert, or update the row with the same id (only the given columns)
 *           | {"op":"del","table":T,"id":ID}      delete the row with that id (no error if absent)
 * Send the POST body as text/plain so the browser does not need a CORS preflight.
 */

// The spreadsheet's id, from its address (…/spreadsheets/d/<id>/edit). Leave empty when this script was
// opened from the spreadsheet itself (Extensions → Apps Script). A SHEET_ID script property also works.
// Using an id needs access to all your spreadsheets: then also delete the @OnlyCurrentDoc line at the top.
const SHEET_ID = '';

// Starter lists, written by setup() into the foods / activities tabs only while they are empty.
// Vegetarian. Typical table values per 100 g (or per 100 ml for drinks): check against your labels and edit freely.
// Portions say how much one piece, slice, glass… weighs, so the app can log "2 slices" as well as "50 g".
// [name, unit, kcal, protein, carbs, fat, fibre (per 100 g or ml), [[portion, size in g or ml], …], [usual quantity, of what], pinned]
const STARTER_FOODS = [
  ['Porridge oats', 'g', 372, 13.5, 58.7, 7, 10, [['bowl', 60], ['tbsp', 10]], [1, 'bowl'], ''],
  ['Muesli, no added sugar', 'g', 363, 10, 60, 6.5, 8, [['bowl', 60]], [1, 'bowl'], ''],
  ['Semi-skimmed milk', 'ml', 46, 3.4, 4.8, 1.6, 0, [['glass', 200], ['bowl', 250], ['dash', 20]], [1, 'glass'], ''],
  ['Plain yogurt', 'g', 48, 4, 4.8, 1.2, 0, [['pot', 125]], [1, 'pot'], ''],
  ['Skyr / fromage blanc 0%', 'g', 57, 10, 4, 0.2, 0, [['pot', 150], ['tbsp', 30]], [1, 'pot'], ''],
  ['Banana', 'g', 89, 1.1, 22.8, 0.3, 2.6, [['piece', 120]], [1, 'piece'], 'x'],
  ['Apple', 'g', 52, 0.3, 13.8, 0.2, 2.4, [['piece', 180]], [1, 'piece'], 'x'],
  ['Orange', 'g', 47, 0.9, 11.8, 0.1, 2.4, [['piece', 130]], [1, 'piece'], ''],
  ['Baguette', 'g', 274, 9.4, 56, 1.3, 2.9, [['piece', 250], ['half', 125], ['quarter', 62], ['slice', 25]], [1, 'piece'], ''],
  ['Wholemeal bread', 'g', 247, 13, 41, 3.4, 7, [['slice', 35]], [2, 'slice'], ''],
  ['Butter', 'g', 745, 0.7, 0.6, 82, 0, [['portion', 10], ['tbsp', 15]], [1, 'portion'], ''],
  ['Jam', 'g', 250, 0.4, 60, 0.1, 1, [['tsp', 7], ['tbsp', 20]], [1, 'tbsp'], ''],
  ['Honey', 'g', 304, 0.3, 82, 0, 0.2, [['tsp', 7], ['tbsp', 21]], [1, 'tsp'], ''],
  ['Egg', 'g', 143, 12.6, 0.7, 9.5, 0, [['piece', 50]], [2, 'piece'], ''],
  ['Café au lait (half milk)', 'ml', 24, 1.8, 2.5, 0.8, 0, [['cup', 150], ['mug', 250]], [1, 'cup'], ''],
  ['Pasta, cooked', 'g', 158, 5.8, 31, 0.9, 1.8, [['plate', 250]], [1, 'plate'], ''],
  ['Rice, cooked', 'g', 130, 2.7, 28, 0.3, 0.4, [['plate', 200]], [1, 'plate'], ''],
  ['Potatoes, boiled', 'g', 87, 1.9, 20, 0.1, 1.8, [['piece', 150], ['plate', 250]], [1, 'plate'], ''],
  ['Lentils, cooked', 'g', 116, 9, 20, 0.4, 7.9, [['plate', 200]], [1, 'plate'], ''],
  ['Tofu, firm', 'g', 144, 17.3, 2.8, 8.7, 2.3, [['portion', 125]], [1, 'portion'], ''],
  ['Chickpeas, cooked', 'g', 164, 8.9, 27.4, 2.6, 7.6, [['plate', 200], ['can (drained)', 265]], [1, 'plate'], ''],
  ['Emmental / Comté', 'g', 390, 28, 0, 31, 0, [['portion', 30], ['slice', 20]], [1, 'portion'], ''],
  ['Green beans, cooked', 'g', 35, 1.9, 7.9, 0.3, 3.2, [['plate', 150]], [1, 'plate'], ''],
  ['Mixed salad', 'g', 15, 1.4, 2.9, 0.2, 1.3, [['bowl', 80]], [1, 'bowl'], ''],
  ['Tomato', 'g', 18, 0.9, 3.9, 0.2, 1.2, [['piece', 120]], [1, 'piece'], ''],
  ['Olive oil', 'g', 884, 0, 0, 100, 0, [['tbsp', 13.5], ['tsp', 4.5]], [1, 'tbsp'], ''],
  ['Dark chocolate 70%', 'g', 598, 7.8, 46, 43, 11, [['square', 5], ['bar', 100]], [4, 'square'], ''],
  ['Almonds', 'g', 579, 21, 22, 50, 12.5, [['handful', 25]], [1, 'handful'], ''],
  ['Whey protein', 'g', 380, 78, 6, 6, 0, [['scoop', 30]], [1, 'scoop'], ''],
  ['Orange juice', 'ml', 45, 0.7, 10.4, 0.2, 0.2, [['glass', 200]], [1, 'glass'], ''],
  ['Beer 5%', 'ml', 43, 0.5, 3.6, 0, 0, [['demi', 250], ['bottle', 330], ['pint', 500]], [1, 'bottle'], ''],
  ['Wine, red or white', 'ml', 83, 0.1, 2.6, 0, 0, [['glass', 125], ['bottle', 750]], [1, 'glass'], ''],
];
// Earlier starter lists (some values per piece; meat, fish, black coffee). setup() turns those rows into the ones
// above, keeping their ids and pins, as long as their unit and kcal were not changed and they have no portions
// yet: [name, unit, kcal, now called]. An empty "now called" removes the row (meat, fish, drinks without calories)
// even if it has portions; the food log keeps its own values.
const OLD_STARTERS = [
  ['Porridge oats', 'g', 372], ['Muesli, no added sugar', 'g', 363], ['Semi-skimmed milk', 'ml', 46],
  ['Plain yogurt (125 g pot)', 'pc', 60, 'Plain yogurt'], ['Skyr / fromage blanc 0%', 'g', 57], ['Banana', 'pc', 105],
  ['Apple', 'pc', 95], ['Orange', 'pc', 62], ['Baguette', 'g', 274], ['Wholemeal bread', 'g', 247], ['Butter', 'g', 745],
  ['Jam', 'g', 250], ['Honey', 'g', 304], ['Egg', 'pc', 72], ['Coffee, black', 'pc', 2, ''],
  ['Coffee with milk', 'pc', 25, 'Café au lait (half milk)'], ['Pasta, cooked', 'g', 158], ['Rice, cooked', 'g', 130],
  ['Potatoes, boiled', 'g', 87], ['Lentils, cooked', 'g', 116], ['Chicken breast, cooked', 'g', 165, ''],
  ['Minced beef 5%, raw', 'g', 125, ''], ['Salmon fillet, cooked', 'g', 206, ''], ['Tuna in water, drained', 'g', 116, ''],
  ['Ham (jambon blanc)', 'g', 115, ''], ['Emmental / Comté', 'g', 390], ['Green beans, cooked', 'g', 35],
  ['Mixed salad', 'g', 15], ['Tomato', 'pc', 22], ['Olive oil', 'g', 884], ['Dark chocolate 70%', 'g', 598],
  ['Almonds', 'g', 579], ['Whey protein', 'g', 380], ['Orange juice', 'ml', 45], ['Beer 5% (33 cl)', 'pc', 140, 'Beer 5%'],
  ['Wine (12.5 cl glass)', 'pc', 85, 'Wine, red or white'],
];
// Starters added since, written into a sheet whose earlier starters were just removed or upgraded.
const ADDED_STARTERS = ['Tofu, firm', 'Chickpeas, cooked'];
// [name, MET (total energy as a multiple of resting), usual minutes, pinned]
// METs from the Compendium of Physical Activities (Ainsworth et al., 2011; 2024 update). The sheet keeps both:
// kcal_per_hour = MET × the weight in the settings tab (weight_kg, set in the app's ⚙, 75 kg until then). The app
// shows and asks only kcal per hour, and rescales them all when the weight changes. They are averages for the effort
// named: a heart-rate watch gives better per-session figures.
const STARTER_ACTIVITIES = [
  ['Badminton', 7, 90, 'x'],
  ['Cycling ~18 km/h', 6.8, 30, 'x'], // an everyday ride, such as to work
  ['Walking ~5 km/h', 3.5, 30, ''],
  ['Strength training', 5, 60, ''],
  ['Swimming', 5.8, 45, ''],
];
// The first starter activities that are no longer in the list above: [name, MET, now called]. setup() renames them, or
// removes them when "now called" is empty, as long as their kcal per hour is still MET × the weight they were made
// with. The sport log keeps its own names and kcal.
const OLD_ACTIVITIES = [
  ['Badminton (training)', 7, 'Badminton'], ['Badminton (coaching)', 4, ''], ['Running ~10 km/h', 9.8, ''],
  ['Swimming, moderate', 5.8, 'Swimming'], ['Hiking', 6, ''], ['Yoga / stretching', 2.5, ''],
];

const SCHEMA = {
  foods: ['id', 'name', 'unit', 'kcal', 'protein', 'carbs', 'fat', 'fibre', 'default_qty', 'default_portion', 'pinned', 'barcode'],
  // How much one portion of a food weighs, in the food's unit: Baguette · slice · 25.
  portions: ['id', 'food_id', 'food', 'portion', 'size'],
  // met: intensity as a multiple of resting energy. With one, kcal_per_hour = met × weight_kg (the app keeps it so).
  activities: ['id', 'name', 'kcal_per_hour', 'met', 'default_min', 'pinned'],
  food_log: ['id', 'datetime', 'food_id', 'food', 'quantity', 'unit', 'kcal', 'protein', 'carbs', 'fat', 'fibre'],
  sport_log: ['id', 'start', 'minutes', 'activity_id', 'activity', 'kcal'],
  settings: ['key', 'value'],
};
// Columns kept as plain text so Sheets never turns them into dates or numbers (barcodes keep leading zeros).
const TEXT_COLS = ['id', 'datetime', 'start', 'food_id', 'activity_id', 'barcode', 'key', 'value', 'unit', 'name', 'food', 'activity',
  'portion', 'default_portion'];
// maintenance_kcal "auto": estimated by the app from weight_kg, height_cm, age, sex and daily_activity (set in ⚙).
const DEFAULT_SETTINGS = [['maintenance_kcal', 'auto'], ['weight_kg', '75'], ['sleep_from', '01:00'], ['sleep_to', '09:00'], ['sleep_ratio', '0.65']];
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
  ensureSchema_(ss);
  // 3. Default settings, and the starter lists if those tabs are empty.
  const st = ss.getSheetByName('settings');
  const settings = readTable_(ss, 'settings');
  const have = settings.map(r => r.key);
  const acts = readTable_(ss, 'activities');
  // The weight: as set, or the one the first starter activities were computed with (BODY_KG), or 75 kg.
  const set = settings.filter(r => r.key === 'weight_kg').map(r => Number(r.value)).filter(w => w > 0)[0];
  const weight = set || starterWeight_(acts) || 75;
  upgradeActivities_(ss, acts, weight);
  appendRows_(st, headers_(st), DEFAULT_SETTINGS.filter(kv => have.indexOf(kv[0]) < 0)
    .map(kv => ({ key: kv[0], value: kv[0] === 'weight_kg' ? String(weight) : kv[1] })));
  const foods = readTable_(ss, 'foods');
  if (!foods.length) {
    const rows = STARTER_FOODS.map(f => starterFood_(f, Utilities.getUuid()));
    const fsh = ss.getSheetByName('foods'), psh = ss.getSheetByName('portions');
    appendRows_(fsh, headers_(fsh), rows);
    appendRows_(psh, headers_(psh), [].concat.apply([], STARTER_FOODS.map((f, i) => starterPortions_(f, rows[i].id))));
    Logger.log('Added ' + rows.length + ' starter foods and their portions');
  } else {
    upgradeStarters_(ss, foods);
  }
  if (!readTable_(ss, 'activities').length) {
    const sh = ss.getSheetByName('activities');
    const rows = STARTER_ACTIVITIES.map(a => ({ id: Utilities.getUuid(), name: a[0], kcal_per_hour: Math.round(a[1] * weight), met: a[1], default_min: a[2], pinned: a[3] }));
    appendRows_(sh, headers_(sh), rows);
    Logger.log('Added ' + rows.length + ' starter activities');
  }
  // 4. Remove empty extra tabs, such as the default "Sheet1" (whatever its name in your language).
  ss.getSheets().forEach(sh => {
    if (!(sh.getName() in SCHEMA) && sh.getLastRow() === 0 && sh.getLastColumn() === 0) ss.deleteSheet(sh);
  });
  // 5. The API key.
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
    sh.getRange(1, 1, 1, h.length).setFontWeight('bold');
    const rows = sh.getMaxRows() - 1;
    if (rows > 0) {
      h.forEach((c, i) => {
        if (TEXT_COLS.indexOf(c) >= 0) sh.getRange(2, i + 1, rows, 1).setNumberFormat('@');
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

function blank_(v) { return String(v === undefined || v === null ? '' : v).trim() === ''; }

/** The MET of a starter activity, current or first list, by name; 0 for any other. */
function starterMet_(name) {
  const n = String(name).trim();
  const a = STARTER_ACTIVITIES.filter(s => s[0] === n)[0] || OLD_ACTIVITIES.filter(s => s[0] === n)[0];
  return a ? a[1] : 0;
}

/** The weight that starter activities without a MET were made with (the first list's BODY_KG), or 0. */
function starterWeight_(acts) {
  const w = acts
    .filter(r => blank_(r.met) && Number(r.kcal_per_hour) > 0 && starterMet_(r.name) > 0)
    .map(r => Number(r.kcal_per_hour) / starterMet_(r.name))
    .sort((x, y) => x - y);
  return w.length ? Math.round(w[Math.floor(w.length / 2)]) : 0;
}

/**
 * Activities from before the met column. The first starters still at MET × `weight` get their new name or are removed
 * (OLD_ACTIVITIES); then every activity without a MET gets the one of its kcal per hour at `weight` (a starter's own
 * MET when its rate is unchanged), so they all follow the weight from now on. Their kcal per hour stay as they are.
 */
function upgradeActivities_(ss, acts, weight) {
  const ops = [];
  let renamed = 0, removed = 0;
  acts.forEach(r => {
    const kph = Number(r.kcal_per_hour);
    if (!blank_(r.met) || !(kph > 0)) return;
    const name = String(r.name).trim(), met = starterMet_(name);
    const unchanged = met > 0 && Math.abs(kph - Math.round(met * weight)) <= 1;
    const old = OLD_ACTIVITIES.filter(o => o[0] === name)[0];
    if (old && unchanged && !old[2]) {
      ops.push({ op: 'del', table: 'activities', id: r.id });
      removed++;
      return;
    }
    const row = { id: r.id, met: unchanged ? met : Math.round((kph / weight) * 1000) / 1000 };
    if (old && unchanged) {
      row.name = old[2];
      renamed++;
    }
    ops.push({ op: 'put', table: 'activities', row: row });
  });
  if (!ops.length) return;
  applyOps_(ss, ops);
  Logger.log('Activities: ' + (ops.length - removed) + ' now follow your weight (' + weight + ' kg), ' + renamed + ' renamed, ' + removed + ' removed');
}

function starterFood_(f, id) {
  const usual = f[8], isUnit = usual[1] === f[1];
  return {
    id: id, name: f[0], unit: f[1], kcal: f[2], protein: f[3], carbs: f[4], fat: f[5], fibre: f[6],
    default_qty: usual[0], default_portion: isUnit ? '' : usual[1], pinned: f[9],
  };
}

function starterPortions_(f, foodId) {
  return f[7].map(p => ({ id: Utilities.getUuid(), food_id: foodId, food: f[0], portion: p[0], size: p[1] }));
}

/** Rows still exactly as the first starter list wrote them become the new starters (same id, same pin). */
function upgradeStarters_(ss, foods) {
  const portions = readTable_(ss, 'portions');
  const ops = [];
  let changed = 0, removed = 0;
  foods.forEach(r => {
    const old = OLD_STARTERS.filter(o => o[0] === String(r.name).trim())[0];
    if (!old || String(r.unit).trim() !== old[1] || Number(r.kcal) !== old[2]) return;
    const to = old.length > 3 ? old[3] : old[0];
    const mine = portions.filter(p => p.food_id === r.id);
    if (to && (mine.length || String(r.default_portion || '').trim())) return; // already has portions: yours now
    mine.forEach(p => ops.push({ op: 'del', table: 'portions', id: p.id }));
    if (!to) {
      ops.push({ op: 'del', table: 'foods', id: r.id });
      removed++;
      return;
    }
    const f = STARTER_FOODS.filter(s => s[0] === to)[0];
    const row = starterFood_(f, r.id);
    row.pinned = r.pinned;
    ops.push({ op: 'put', table: 'foods', row: row });
    starterPortions_(f, r.id).forEach(p => ops.push({ op: 'put', table: 'portions', row: p }));
    changed++;
  });
  let added = 0;
  if (changed || removed) {
    const names = foods.map(r => String(r.name).trim());
    STARTER_FOODS.filter(f => ADDED_STARTERS.indexOf(f[0]) >= 0 && names.indexOf(f[0]) < 0).forEach(f => {
      const row = starterFood_(f, Utilities.getUuid());
      ops.push({ op: 'put', table: 'foods', row: row });
      starterPortions_(f, row.id).forEach(p => ops.push({ op: 'put', table: 'portions', row: p }));
      added++;
    });
  }
  if (ops.length) applyOps_(ss, ops);
  if (changed || removed) Logger.log('Starter foods: ' + changed + ' now per 100 g with portions, ' + removed + ' removed, ' + added + ' added');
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
