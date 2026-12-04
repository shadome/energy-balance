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
2. Replace the script's code with the contents of `apps-script/Code.gs`, then save.
3. Pick `setup` in the function list and press **Run**. Google asks for permission: choose your account, then **Advanced → Go to … (unsafe)** and **Allow**. The warning is shown for any script you add yourself. The only permission asked is to *view and manage spreadsheets that this application has been installed in*: the script's first line, `@OnlyCurrentDoc`, limits it to this one spreadsheet. It sends nothing anywhere else. You can withdraw it at any time in your Google account (Security → Third-party apps with account access). `setup`:
   - renames the old log tab (columns `id, datetime, food, quantity`) to **archive**, without changing it;
   - creates the tabs `foods`, `portions`, `activities`, `food_log`, `sport_log` and `settings`;
   - fills `foods` (values per 100 g or 100 ml, with portions such as *Baguette · piece · 250 g*) and `activities` with a starter list of common items, if they are empty (edit or delete rows freely). The foods are vegetarian (dairy and eggs included), with no drink without calories. The activities' kcal per hour follow your weight;
   - on a sheet set up with an earlier version, turns the earlier starter foods into the new ones (same ids, same pins), as long as you had not changed their unit or kcal; meat, fish and black coffee are removed, tofu and chickpeas are added. Of the earlier starter activities, *Badminton (training)* becomes *Badminton* and *Swimming, moderate* becomes *Swimming*; *Badminton (coaching)*, *Running*, *Hiking* and *Yoga / stretching* are removed, as long as you had not changed their kcal per hour. Every activity left, your own included, keeps its kcal per hour and from then on follows your weight. Your own foods are left alone;
   - writes an **API key** to the execution log, shown below the code. Copy it.
   
   Running it again is safe: it adds nothing that is already there.
4. **Deploy → Manage deployments → ✎ Edit → Version: New version → Deploy** to keep the old URL, or **Deploy → New deployment → Web app** for a new one. Use *Execute as: Me* and *Who has access: **Anyone*** (not "Anyone with a Google account": the app does not sign in to Google). Copy the URL ending in `/exec`. Opening it in a browser should show `{"ok":false,"error":"bad key"}`. If the app later reports a permission error when it syncs, delete the `@OnlyCurrentDoc` line, save, run `setup` again (it then asks for access to all your spreadsheets) and deploy a new version.
5. In the app, open ⚙, paste the URL and the key, then press **Save and sync**.

**Updating the script** later: paste the new `Code.gs` over the old one, save, then **Deploy → Manage deployments → ✎ Edit → Version: New version → Deploy**. The URL and the key stay the same, and the script adds any tab or column the new version needs on its first call, so there is no need to run `setup` again.

If the script is not attached to the spreadsheet, add a script property `SHEET_ID` with the spreadsheet's id (Project settings → Script properties).

The key is what protects the sheet: anyone who has both the URL and the key can read and change your log. To change the key, edit the `API_KEY` script property.

## Using it
- **Day**: what you ate and burnt for the day. A day runs from 04:00 to 04:00, so a midnight snack belongs to the evening before. Swipe your finger over the chart to read values at any time.
  - **One tap on a food** logs its usual amount now (*Baguette 1× piece*, *Rice 200 g*). The bar that pops up offers **Edit** (quantity, time) and **Undo**.
  - **Logging only asks how much**: the quantity, in grams (or ml) or in any portion of the food (*3 slices*, *1 piece*), or the duration for sport. The kcal and macros follow; to change them, edit the food or the activity.
  - **Search** finds any food of your list. If nothing matches, **New food** creates it (values per 100 g) and logs it. **New** above the search does the same.
  - **Scan** reads a barcode, or a QR code that carries the product number (GS1 Digital Link), with the camera. A food you already have is logged at once. An unknown one is looked up on Open Food Facts, and the form opens pre-filled.
  - **No barcode, or a product Open Food Facts doesn't know**: *Scan → No barcode: type it in*, or **New**, then **Paste label**, see below.
  - **Sport**: a tap on an activity asks for the duration and the start. The start follows *now − duration* until you change it. The kcal follow the activity's kcal per hour. **New** creates an activity (its kcal per hour) and logs a session of its usual duration.
  - **Times** go by quarter hours (13:00, 13:15…): ‹ › step by 15 minutes, a tap on the time opens a grid of hours and quarters. A new entry starts at the current quarter (13:12 → 13:00).
  - Tap any logged row to change or delete it.
- **Month**: each day shows its balance (eaten − burnt), the kcal eaten and the sport time. The coloured bar shows a surplus (blue) or a deficit (orange), and is full at 1000 kcal. Tap a day to open it.
- **Foods / Sport**: your lists. A food has its values per 100 g (or per 100 ml) and its portions: what one piece, slice, glass… weighs. Its usual amount can be in grams or in one of its portions. An activity has its total kcal per hour at your weight (from a table or a heart-rate watch). Behind it, the sheet keeps its MET (kcal per hour ÷ your weight), which is never shown, so the rate follows your weight. ★ pins an item so it is always among the one-tap buttons. The rest of the buttons are your most-logged items of the last 30 days. **Look up** fills a food from Open Food Facts.
- **⚙**: your weight, height, age, sex and daily life (for the maintenance estimate), or a maintenance you type; the sleep window and the sleep/awake ratio; the sheet connection. Saving a new weight rescales the kcal per hour of every activity (the bar that pops up offers **Undo**). Past sessions keep their kcal.

### How "burnt" is computed
- **Maintenance** is what you burn on a day without sport. Unless you type one in ⚙, it is estimated: the Mifflin–St Jeor resting rate (10 × kg + 6.25 × cm − 5 × age, + 5 for a man, − 161 for a woman) times a daily-life factor: 1.2 mostly sitting, 1.375 some walking, 1.55 on your feet much of the day, 1.725 physical work. Sport is not in the factor, since it is logged on its own. The estimate follows your weight; expect it to be within about 10 % of the truth. Until the profile is filled in, 2200 kcal is used. It is spread over the day so that an hour asleep (01:00–09:00 by default) burns 0.65× an hour awake. The day adds up to exactly the maintenance figure.
- **Sport** kcal are the *total* burnt during the session, basal included, as given by kcal/hour tables. Only the part above your basal rate for that time is added, spread over the session. The day view shows that part as "+N net".
- For today, burnt is shown *so far* (solid line) and projected to 04:00 (dashed line). The balance uses the burnt-so-far figure.

### Foods from a label
For products that Open Food Facts doesn't know, two ways that cost nothing:
- **Paste label** in the food form. Point Google Lens at the nutrition table (camera app, or the Lens button in Google Photos), choose *Text → Select all → Copy*, then paste into the box. On an iPhone, Live Text does the same. The app reads the kcal (or kJ), fat, carbs, fibre and protein per 100 g or 100 ml, and the portion size when one is printed ("par biscuit (12,5 g)"). It understands French, English, German, Italian, Spanish and Dutch labels, row by row or column by column. Fields it can't find stay empty and are named. Check them against the label, type the name, save.
- **The Claude app with the `food-entries` skill** (no API key: it runs on your Claude plan). Send a photo of the label: Claude reads it, asks you the name and the amount, creates the food (with its portions) in the sheet and logs it. The app picks it up at its next sync.

### Offline
Everything you add is shown and kept on the phone at once, then sent to the sheet in the background. Changes made without signal wait (the top-right badge shows "N unsent") and go out when the connection is back. Edits made directly in the sheet are fetched when the app is opened, or with the badge / **Sync now**.

## The sheet
Edit it freely. Keep the header row, and keep datetimes as text in the form `2026-12-03T13:05:00`. A row added by hand without an `id` gets one on the next sync.

| Tab | Columns |
|---|---|
| `foods` | `id, name, unit` (g or ml; pc for a food from before portions), `kcal, protein, carbs, fat, fibre` (per 100 g or 100 ml), `default_qty, default_portion` (the usual amount: 2 + `slice`, or 150 + blank for 150 g), `pinned` (x or blank), `barcode` |
| `portions` | `id, food_id, food` (the food's name, for reading), `portion` (piece, slice, glass…), `size` (in the food's unit: g or ml) |
| `activities` | `id, name, kcal_per_hour` (total, basal included), `met` (kcal per hour ÷ `weight_kg`, to 3 decimals: never shown, it lets the kcal per hour follow the weight; blank on a row from before, which gets one at the next weight change), `default_min, pinned` |
| `food_log` | `id, datetime, food_id, food, quantity, unit` (g, ml, or a portion name: 3 + `slice`), `kcal, protein, carbs, fat, fibre` (totals for that quantity) |
| `sport_log` | `id, start, minutes, activity_id, activity, kcal` (total) |
| `settings` | `key, value`: `maintenance_kcal` (a number, or `auto` for the estimate), `weight_kg`, `height_cm`, `age`, `sex` (m or f), `daily_activity` (1.2 to 1.725), `sleep_from`, `sleep_to`, `sleep_ratio` |

Each log row keeps its own kcal and macros, copied when it was logged, so editing a food later never rewrites the past. Extra columns you add are left alone.

## Project layout
| Path | What it is |
|---|---|
| `src/` | The app, in Rust compiled to WebAssembly. `web.rs` is the only browser-specific part; everything else is plain Rust with unit tests. |
| `src/time.rs`, `model.rs`, `energy.rs` | Dates and the 04:00 day, the sheet rows, the energy curves |
| `src/state.rs`, `view.rs`, `chart.rs` | What the app can do, the screens as HTML, the SVG day chart |
| `src/off.rs` | Open Food Facts search and barcode lookup; product numbers in QR codes |
| `src/labeltext.rs` | Reads a nutrition table pasted as text |
| `web/` | Sources of the page shell, stylesheet, service worker and manifest |
| `icons/`, `fonts/` | App icons and fonts, served as they are |
| `apps-script/Code.gs` | The Google Sheets backend |
| `skill/food-entries/SKILL.md` | The Claude skill for the sheet (log, query, foods from a label photo) |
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
