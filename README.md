# Energy Balance

A dense, one-hand food and sport log for Android, with a day chart of energy **eaten** against energy **burnt**. Your data lives in your own Google Sheet, so you can also edit it with any other tool.

**Open it:** https://shadome.github.io/energy-balance/

## Install on Android
1. Open the address above in Chrome.
2. Chrome menu ⋮ → **Install app** (or **Add to Home screen**).
3. Start it from the home screen. It opens without the browser bar and works offline.

## First setup: the Google Sheet (once)
The app talks to your spreadsheet through a small Apps Script web app, [`apps-script/Code.gs`](apps-script/Code.gs).

1. Open the spreadsheet that held the old food log, then **Extensions → Apps Script**.
2. Replace the script's code with the contents of `apps-script/Code.gs`. Set `BODY_KG` near the top to your weight, then save. The starter activities' kcal/hour are computed once from it (MET × kg): after `setup`, changing your weight means editing those rates in the Sport tab or the sheet.
3. Pick `setup` in the function list and press **Run**. Google asks for permission: choose your account, then **Advanced → Go to … (unsafe)** and **Allow**. The warning is shown for any script you add yourself. The only permission asked is to *view and manage spreadsheets that this application has been installed in*: the script's first line, `@OnlyCurrentDoc`, limits it to this one spreadsheet. It sends nothing anywhere else. You can withdraw it at any time in your Google account (Security → Third-party apps with account access). `setup`:
   - renames the old log tab (columns `id, datetime, food, quantity`) to **archive**, without changing it;
   - creates the tabs `foods`, `portions`, `activities`, `food_log`, `sport_log` and `settings`;
   - fills `foods` (values per 100 g or 100 ml, with portions such as *Baguette · piece · 250 g*) and `activities` with a starter list of common items, if they are empty (edit or delete rows freely). The list has no meat and no drink without calories;
   - on a sheet set up with an earlier version, turns the earlier starter foods into the new ones (same ids, same pins), as long as you had not changed their unit or kcal; meat and black coffee are removed. Your own foods are left alone;
   - writes an **API key** to the execution log, shown below the code. Copy it.
   
   Running it again is safe: it adds nothing that is already there.
4. **Deploy → Manage deployments → ✎ Edit → Version: New version → Deploy** to keep the old URL, or **Deploy → New deployment → Web app** for a new one. Use *Execute as: Me* and *Who has access: **Anyone*** (not "Anyone with a Google account": the app does not sign in to Google). Copy the URL ending in `/exec`. Opening it in a browser should show `{"ok":false,"error":"bad key"}`. If the app later reports a permission error when it syncs, delete the `@OnlyCurrentDoc` line, save, run `setup` again (it then asks for access to all your spreadsheets) and deploy a new version.
5. In the app, open ⚙, paste the URL and the key, then press **Save and sync**.

If the script is not attached to the spreadsheet, add a script property `SHEET_ID` with the spreadsheet's id (Project settings → Script properties).

The key is what protects the sheet: anyone who has both the URL and the key can read and change your log. To change the key, edit the `API_KEY` script property.

## Using it
- **Day**: what you ate and burnt for the day. A day runs from 04:00 to 04:00, so a midnight snack belongs to the evening before. Swipe your finger over the chart to read values at any time.
  - **One tap on a food** logs its usual amount now (*Baguette 1× piece*, *Rice 200 g*). The bar that pops up offers **Edit** (quantity, time) and **Undo**.
  - **Logging only asks how much**: the quantity, in grams (or ml) or in any portion of the food (*3 slices*, *1 piece*), or the duration for sport. The kcal and macros follow; to change them, edit the food or the activity.
  - **Search** finds any food of your list. If nothing matches, **New food** creates it (values per 100 g) and logs it. **New** above the search does the same.
  - **Scan** reads a barcode, or a QR code that carries the product number (GS1 Digital Link), with the camera. A food you already have is logged at once. An unknown one is looked up on Open Food Facts, and the form opens pre-filled.
  - **Label photo** (in Scan and in the food form): photograph the nutrition table and Claude fills the form (name, per 100 g or 100 ml values, portion size). This is optional and needs your own Claude API key, see below.
  - **Sport**: a tap on an activity asks for the duration and the start. The start follows *now − duration* until you change it. The kcal follow the activity's kcal per hour. **New** creates an activity (kcal per hour) and logs a session of its usual duration.
  - Tap any logged row to change or delete it.
- **Month**: each day shows its balance (eaten − burnt), the kcal eaten and the sport time. The coloured bar shows a surplus (blue) or a deficit (orange), and is full at 1000 kcal. Tap a day to open it.
- **Foods / Sport**: your lists. A food has its values per 100 g (or per 100 ml) and its portions: what one piece, slice, glass… weighs. Its usual amount can be in grams or in one of its portions. An activity has its total kcal per hour. ★ pins an item so it is always among the one-tap buttons. The rest of the buttons are your most-logged items of the last 30 days. **Look up** fills a food from Open Food Facts.
- **⚙**: your maintenance kcal, sleep window and the sleep/awake ratio, plus the sheet connection.

### How "burnt" is computed
- **Maintenance** is what you burn on a day without sport (default 2200 kcal). It is spread over the day so that an hour asleep (01:00–09:00 by default) burns 0.65× an hour awake. The day adds up to exactly the maintenance figure.
- **Sport** kcal are the *total* burnt during the session, basal included, as given by kcal/hour tables. Only the part above your basal rate for that time is added, spread over the session. The day view shows that part as "+N net".
- For today, burnt is shown *so far* (solid line) and projected to 04:00 (dashed line). The balance uses the burnt-so-far figure.

### Label photos (optional, Claude API)
For products that Open Food Facts doesn't know. In ⚙ → *Label photos*, paste a Claude API key and pick a model.
- Get a key at [console.anthropic.com](https://console.anthropic.com). It is billed per use, separately from any Claude subscription. Set a monthly spend limit there.
- The key stays on the phone (like the sheet key). The photo goes straight from the phone to Anthropic's API; nothing passes through the sheet.
- Before sending, the phone shrinks the photo to at most 1280 px on its long side, in greyscale, as WebP, and never more than 250 KB. A typical label photo goes out at 30–100 KB.
- After each read, the form shows the tokens used and the estimated cost. With Claude Opus 5.5 (the default), a read costs about 2 ¢. With Claude Sonnet 5.5 it's about half that, and with Claude Haiku 5.5 well under 0.1 ¢.
- Always check the values against the label before saving.

### Offline
Everything you add is shown and kept on the phone at once, then sent to the sheet in the background. Changes made without signal wait (the top-right badge shows "N unsent") and go out when the connection is back. Edits made directly in the sheet are fetched when the app is opened, or with the badge / **Sync now**.

## The sheet
Edit it freely. Keep the header row, and keep datetimes as text in the form `2026-12-03T13:05:00`. A row added by hand without an `id` gets one on the next sync.

| Tab | Columns |
|---|---|
| `foods` | `id, name, unit` (g or ml; pc for a food from before portions), `kcal, protein, carbs, fat, fibre` (per 100 g or 100 ml), `default_qty, default_portion` (the usual amount: 2 + `slice`, or 150 + blank for 150 g), `pinned` (x or blank), `barcode` |
| `portions` | `id, food_id, food` (the food's name, for reading), `portion` (piece, slice, glass…), `size` (in the food's unit: g or ml) |
| `activities` | `id, name, kcal_per_hour` (total, basal included), `default_min, pinned` |
| `food_log` | `id, datetime, food_id, food, quantity, unit` (g, ml, or a portion name: 3 + `slice`), `kcal, protein, carbs, fat, fibre` (totals for that quantity) |
| `sport_log` | `id, start, minutes, activity_id, activity, kcal` (total) |
| `settings` | `key, value`: `maintenance_kcal`, `sleep_from`, `sleep_to`, `sleep_ratio` |

Each log row keeps its own kcal and macros, copied when it was logged, so editing a food later never rewrites the past. Extra columns you add are left alone.

## Project layout
| Path | What it is |
|---|---|
| `src/` | The app, in Rust compiled to WebAssembly. `web.rs` is the only browser-specific part; everything else is plain Rust with unit tests. |
| `src/time.rs`, `model.rs`, `energy.rs` | Dates and the 04:00 day, the sheet rows, the energy curves |
| `src/state.rs`, `view.rs`, `chart.rs` | What the app can do, the screens as HTML, the SVG day chart |
| `src/off.rs` | Open Food Facts search and barcode lookup; product numbers in QR codes |
| `src/label.rs` | Label photos: the Claude API request, its answer and cost |
| `web/` | Sources of the page shell, stylesheet, service worker and manifest |
| `icons/`, `fonts/` | App icons and fonts, served as they are |
| `apps-script/Code.gs` | The Google Sheets backend |
| `skill/food-entries/SKILL.md` | Updated Claude skill for the new sheet layout |
| `index.html`, `sw.js`, `style.css`, `manifest.webmanifest`, `pkg/` | The built app served by GitHub Pages (generated by `build.sh`: do not edit) |
| `tools/` | Browser test, Apps Script test, icon renderer |

Crates: `wasm-bindgen`, `web-sys`, `js-sys`, `wasm-bindgen-futures` (the browser bridge) and `serde_json`. There is no UI framework.

## Making a change
```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
npm install -g binaryen          # optional: wasm-opt shrinks the app by ~45 %
./build.sh                       # tests, then builds the app at the repository root
```
Commit and push. GitHub Pages (Settings → Pages → Deploy from a branch: `main`, folder `/ (root)`) republishes within a minute or two. Installed copies update the next time they are opened with a connection, then show the new version on the following start.

Tests: `cargo test` (logic), `node tools/gs-test.js` (Apps Script against a fake sheet), and `node tools/e2e.js` (the built app in a phone-sized Chromium against a fake sheet; first serve the repository root on port 8765, e.g. `python3 -m http.server 8765`).

## Credits
- Product data from [Open Food Facts](https://world.openfoodfacts.org), Open Database License.
- Fonts: Big Shoulders Display and Barlow Semi Condensed, SIL Open Font License.
