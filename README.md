# Energy Balance

A dense, one-hand food and sport log for Android, with a day chart of energy **eaten** against energy **burnt**. Your data lives in your own Google Sheet, so you can also edit it with any other tool.

**Open it:** https://shadome.github.io/energy-balance/

## Install on Android
1. Open the address above in Chrome.
2. Chrome menu ⋮ → **Install app**, or ⚙ Settings → App → **Install app** in the app. If that button stays off, Chrome does not find the page installable, and its menu only makes a shortcut.
3. Start it from the home screen, where it is called **Shad Energy** (Shad Energy Balance in full). It opens without the browser bar and works offline.

The manifest's `id` is `/energy-balance/`, this app's own address: it names the installed app, so it must stay the same, and another app on the same github.io site must use its own (`/<repository>/`), never `./` or `/`, which would claim the whole site.

## First setup: the Google Sheet (once)
The app talks to your spreadsheet through a small Apps Script web app, [`apps-script/Code.gs`](apps-script/Code.gs).

1. Open the spreadsheet (a new, empty one is fine), then **Extensions → Apps Script**.
2. Replace the script's code with the contents of `apps-script/Code.gs`, then save.
3. Pick `setup` in the function list and press **Run**. Google asks for permission: choose your account, then **Advanced → Go to … (unsafe)** and **Allow**. The warning is shown for any script you add yourself. The only permission asked is to *view and manage spreadsheets that this application has been installed in*: the script's first line, `@OnlyCurrentDoc`, limits it to this one spreadsheet. It sends nothing anywhere else. You can withdraw it at any time in your Google account (Security → Third-party apps with account access). `setup`:
   - creates the tabs `foods`, `activities`, `food_log`, `sport_log` and `settings`, with their column headers. The lists start empty: add foods and activities in the app, or ask Claude with the `food-entries` skill to fill them;
   - writes an **API key** to the execution log, shown below the code. Copy it.
   
   Running it again is safe: it changes nothing that is already there.
4. **Deploy → New deployment → Web app**. Use *Execute as: Me* and *Who has access: **Anyone*** (not "Anyone with a Google account": the app does not sign in to Google). Copy the URL ending in `/exec`. Opening it in a browser should show `{"ok":false,"error":"bad key"}`. If the app later reports a permission error when it syncs, delete the `@OnlyCurrentDoc` line, save, run `setup` again (it then asks for access to all your spreadsheets) and deploy a new version.
5. In the app, open ⚙, paste the URL and the key, then press **Save and sync**.

**Updating the script** later: paste the new `Code.gs` over the old one, save, then **Deploy → Manage deployments → ✎ Edit → Version: New version → Deploy**. The URL and the key stay the same, and the script adds any tab or column the new version needs on its first call, so there is no need to run `setup` again.

If the script is not attached to the spreadsheet, add a script property `SHEET_ID` with the spreadsheet's id (Project settings → Script properties).

The key is what protects the sheet: anyone who has both the URL and the key can read and change your log. To change the key, edit the `API_KEY` script property.

## Using it
Every screen fits the phone: the header, the totals and the chart stay put, and only the lists scroll. Forms open full screen, one field under the other.
- **Day**: what you ate and burnt for the day. A day runs from 04:00 to 04:00, so a midnight snack belongs to the evening before. The chart covers your awake hours (wake-up to bedtime); swipe your finger over it to read values at any time. On it, each food is drawn rising over the half hour after you ate it, about the time it takes to feel full. The **Food** and **Sport** panels share the space below it equally; the day's protein and fibre sit by the Food title, the day's sport time by the Sport title.
  - **Add food** opens your food list full screen, the same list as the **Foods** tab: a **search** over every food (by name or tag) with **Scan** and **New** beside it, then ★ **Favourites** first (your starred foods, then the most logged of the last 30 days), **All**, and the **tags** of your foods (*Pastries*, *Proteins*, *Home cooked*…, and *Other* for foods without one) to browse a fraction of the list. A pick asks the amount, then logs it; the bar that pops up offers **Edit** and **Undo**.
  - **Glyphs**: each tag has a glyph from its words (*Pastries* a croissant, *Proteins* a bean, *Fruits & veg* a carrot, *Frozen* or *Surgelés* a snowflake…, in English or French). A food shows the glyph of its **first** tag that has one, so put the tag that says what the food is first (*proteins, snacks*; *meals, frozen*). A food without one, an entry whose food was deleted and a one-off entry show the plain fork and knife.
  - **Nothing matches?** *New food “…”* (or **New**) creates it (its name is what you typed, its tag the one you were browsing), then asks the amount and logs it.
  - **Amounts** are in grams or in **units**: one croissant, one slice, one bar, one egg is 1 unit, whatever the food. Every amount and duration has − and + around it, so the keyboard is rarely needed: one unit (down to half), 5 g, or 15 minutes. A food with a unit weight can be counted either way, and switching keeps the amount of food (×2 croissants ↔ 110 g). A count of units can also be a **Smaller −20 %** or **Bigger +20 %** portion than usual (a big plate of pasta); grams are exact, so they have none. There are no millilitres: liquids are weighed (a label per 100 ml is read as per 100 g).
  - **The same food, counted the same way, at the same time, is one entry**: logging a second croissant at 08:00 makes *Croissant ×2*, never two rows. Moving an entry onto another of the same food and time merges them too.
  - **Scan** reads a barcode, or a QR code that carries the product number (GS1 Digital Link), with the camera. A food you already have goes to its amount. An unknown one is looked up on Open Food Facts, and the form opens pre-filled.
  - **No barcode, or a product Open Food Facts doesn't know**: *Scan → No barcode: type it in*, or **New food**, then **Paste label**, see below.
  - **Add sport**: your favourites and activities, and a search. A pick asks the duration and the start, which follows *now − duration* until you change it. The kcal follow the activity's kcal per hour; **Low −20 %** or **Extra +20 %** when a session felt easier or harder than usual. Activities have plain names (*Cycling*, not *Cycling 18 km/h*): their rate is an average. Each can have an **icon** (a bicycle, a dumbbell, a shuttlecock…), suggested from its name and changed in its form, shown wherever it is listed.
  - **Times** go by half hours (13:00, 13:30): ‹ › step by 30 minutes, a tap on the time opens a grid of hours and :00 / :30. A new entry starts at the current half hour (13:12 → 13:00).
  - Tap any logged row to change or delete it, or **Again now** to log the same food or session once more at the current time (a session then ends now); the bar that pops up offers **Undo**.
- **Month**: each day shows its balance (eaten − burnt), the kcal eaten and the sport time. The coloured bar shows a surplus (blue) or a deficit (orange), and is full at 1000 kcal. Tap a day to open it.
- **Foods**: the same list as *Add food*, where a tap opens the food's form instead of logging it. It keeps its search and tag while you switch tabs; *New food “…”* and **New** create a food in the tag browsed, without logging it.
- **Foods / Sport**: your lists. A food has its kcal, protein and fibre per 100 g (or per unit when its weight is unknown), the weight of one unit if it has one, its usual amount and its tags. An activity has its total kcal per hour at your weight (from a table or a heart-rate watch). Behind it, the sheet keeps its MET (kcal per hour ÷ your weight), which is never shown, so the rate follows your weight. ★ puts an item among the favourites. **Look up** fills a food from Open Food Facts.
- **⚙**: your weight, height, age, sex and daily life (for the maintenance estimate), or a maintenance you type; the sleep window and the sleep/awake ratio; the sheet connection; installing the app. Saving a new weight rescales the kcal per hour of every activity (the bar that pops up offers **Undo**). Past sessions keep their kcal.

### How "burnt" is computed
- **Maintenance** is what you burn on a day without sport. Unless you type one in ⚙, it is estimated: the Mifflin–St Jeor resting rate (10 × kg + 6.25 × cm − 5 × age, + 5 for a man, − 161 for a woman) times a daily-life factor: 1.2 mostly sitting, 1.375 some walking, 1.55 on your feet much of the day, 1.725 physical work. Sport is not in the factor, since it is logged on its own. The estimate follows your weight; expect it to be within about 10 % of the truth. Until the profile is filled in, 2200 kcal is used. It is spread over the day so that an hour asleep (01:00–09:00 by default) burns 0.65× an hour awake. The day adds up to exactly the maintenance figure.
- **Sport** kcal are the *total* burnt during the session, basal included, as given by kcal/hour tables. Only the part above your basal rate for that time is added, spread over the session. The day view shows that part as "+N net".
- **Burnt counts from bedtime to bedtime**: a day starts with the night before it, so by 09:00 the night's burn is already there, and nothing is added after bedtime. For today, burnt is shown *so far* (solid line) and projected to bedtime (dashed line). The balance uses the burnt-so-far figure.
- **Food logged ahead is planned**: today, food logged after the current time (a meal entered before eating it) isn't counted yet. Eaten shows *so far*, with the planned kcal under it, and the balance is eaten so far minus burnt so far. Planned rows are dimmed and the chart draws them dashed. Each one counts once its time comes.

### Foods from a label
For products that Open Food Facts doesn't know, two ways that cost nothing:
- **Paste label** in the food form. Point Google Lens at the nutrition table (camera app, or the Lens button in Google Photos), choose *Text → Select all → Copy*, then paste into the box. On an iPhone, Live Text does the same. The app reads the kcal (or kJ), fibre and protein per 100 g (per 100 ml is taken as per 100 g), and the portion size when one is printed ("par biscuit (12,5 g)"), which becomes the weight of one unit. It understands French, English, German, Italian, Spanish and Dutch labels, row by row or column by column. Fields it can't find stay empty and are named. Check them against the label, type the name, save.
- **The Claude app with the `food-entries` skill** (no API key: it runs on your Claude plan and reaches the sheet through the Google Sheets connector, so turn that connector on for the chat; `config/config.json` in the skill holds the spreadsheet's ID). Send a photo of the label: Claude reads it, asks you the name and the amount, creates the food (with its unit weight, its tags and estimated micronutrients) in the sheet and logs it. The app picks it up at its next sync.

### Offline
Everything you add is shown and kept on the phone at once, then sent to the sheet in the background. Changes made without signal wait (the top-right badge shows "N unsent") and go out when the connection is back. Edits made directly in the sheet are fetched when the app is opened, or with the badge / **Sync now**.

## The sheet
Edit it freely. Keep the header row, and keep datetimes as text in the form `2026-12-03T13:05:00`. A row added by hand without an `id` gets one on the next sync.

| Tab | Columns |
|---|---|
| `foods` | `id, name, unit` (`g`: values per 100 g; `unit`: values per unit, its weight unknown), `kcal, protein, fibre` (`carbs, fat` may be there too: the app doesn't use them yet), `default_qty, default_portion` (the usual amount: 2 + `unit`, or 150 + blank for 150 g), `unit_g` (what one unit weighs, for a food in g; blank if none), `pinned` (x or blank), `barcode`, `tags` (comma-separated, lowercase: `proteins, home cooked`), then optional micronutrient estimates (below) |
| `activities` | `id, name, kcal_per_hour` (total, basal included), `met` (kcal per hour ÷ `weight_kg`, to 3 decimals: never shown, it lets the kcal per hour follow the weight; blank on a row from before, which gets one at the next weight change), `default_min, pinned`, `icon` (optional: `bike`, `dumbbell`, `badminton`, `table-tennis`, `tennis`, `run`, `walk`, `hike`, `swim`, `yoga`, `football`, `basketball`, `volleyball`, `boxing`, `kayak`, `ski`, `skate`, `golf`, `cardio`, `other`) |
| `food_log` | `id, datetime, food_id, food, quantity, unit` (`g` or `unit`: 3 + `unit`), `kcal, protein, fibre` (totals for that quantity, the size included), `size` (`low` −20 %, `high` +20 % for a portion in units smaller or bigger than usual, blank otherwise) |
| `sport_log` | `id, start, minutes, activity_id, activity, kcal` (total), `intensity` (`low` −20 %, `high` +20 %, blank for the average) |
| `settings` | `key, value`: `maintenance_kcal` (a number, or `auto` for the estimate), `weight_kg`, `height_cm`, `age`, `sex` (m or f), `daily_activity` (1.2 to 1.725), `sleep_from`, `sleep_to`, `sleep_ratio` |

Each log row keeps its own kcal, protein and fibre, copied when it was logged, so editing a food later never rewrites the past. Extra columns you add are left alone, and so is an old `portions` tab: the unit weight is now a column of `foods`.

**Your foods are the source of truth.** Their values come from the label, the barcode (Open Food Facts) or Claude's estimate, and nothing replaces them. Vitamins and minerals are rarely on labels, so the `food-entries` skill adds **estimates** in extra `foods` columns: `sugars_g, sat_fat_g, salt_g, calcium_mg, iron_mg, magnesium_mg, potassium_mg, zinc_mg, iodine_ug, selenium_ug, vit_a_ug, vit_d_ug` (same basis as `kcal`; blank = unknown). It takes them from the closest food of the Ciqual table (below), and `ciqual_code` / `ciqual_name` say which. Claude fills them for every food it creates, and for the others when you ask ("estimate the micronutrients of my foods"). Values printed on the label always win.

**Tags** are free words: whatever the foods carry becomes a choice in *Add food*, sorted A→Z. Keep about ten of them so each shows a fraction of the list; rename or merge them in the sheet (or ask Claude with the `food-entries` skill) whenever the list needs tidying.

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
| `skill/food-entries/SKILL.md` | The Claude skill for the sheet (log, query, foods from a label photo, micronutrient estimates) |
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

Tests: `cargo test` (logic), `python3 -m unittest tools/test_ciqual.py` (the Ciqual import), `node tools/gs-test.js` (Apps Script against a fake sheet), and `node tools/e2e.js` (the built app in a phone-sized Chromium against a fake sheet; first serve the repository root on port 8765, e.g. `python3 -m http.server 8765`).

### The Ciqual food table
The French food composition table **Ciqual 2025** (Anses), vegetarian, is kept in `data/ciqual-*.json` and published with the app (for example `https://shadome.github.io/energy-balance/data/ciqual-index.json`). The app doesn't load it: it is the reference Claude uses to estimate the micronutrients of your foods (see *The sheet*). It is built in two steps:
1. **Fetch:** on GitHub, Actions → *Fetch Ciqual* → *Run workflow* (`tools/ciqual_fetch.py`). It downloads the official files into `data/raw/`, checks them against the published checksums, and commits them with `SOURCES.tsv` (where each came from). It tries Recherche Data Gouv first, then the Ciqual team's Zenodo deposit, which has the English table and the XML files with the French names.
2. **Import:** `pip install openpyxl`, then `python3 tools/ciqual.py`. It writes:
   - `ciqual-index.json`: names, groups, and kcal, protein, carbs, fat and fibre per 100 g;
   - `ciqual-nutrients.json`: every component of every food;
   - `ciqual-groups.json`: the group → subgroup → sub-subgroup tree;
   - `ciqual-components.json`: each component's short key, Ciqual label and unit;
   - `ciqual-excluded.tsv`: the foods left out and the rule that matched, to review.

   Then commit `data/`. Tests: `python3 -m unittest tools/test_ciqual.py`.

The 2025 extract has 2,376 of Ciqual's 3,484 foods, with 74 components each. Meat, fish, seafood and baby food are left out: the meat and fish subgroups whole (eggs and meat substitutes stay), and elsewhere any food whose French or English name has a meat or fish word, unless it says it is plant-based. Dishes, sauces and averages usually made with meat or fish, and sweets made with gelatin, are left out by hand. A wrong call is fixed by hand in `data/ciqual-veg-overrides.tsv` (Ciqual code, `keep` or `drop`, why). In the files, an unknown value is `null`, traces are `"t"` and "less than x" is `"<x"`; both count as 0 in totals.

## Credits
- Food composition data: Anses. 2025. *Table de composition nutritionnelle des aliments Ciqual*. DOI [10.57745/RDMHWY](https://doi.org/10.57745/RDMHWY). [Licence Ouverte / Etalab 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/). The files come from the Ciqual team's deposit on [Zenodo](https://zenodo.org/records/17550133) (CC BY 4.0). Filtered (vegetarian) and reformatted.
- Product data from [Open Food Facts](https://world.openfoodfacts.org), Open Database License.
- Fonts: Big Shoulders Display and Barlow Semi Condensed, SIL Open Font License.
- Activity icons and food glyphs from [Lucide](https://lucide.dev) (ISC License), and one of each from [Tabler Icons](https://tabler.io/icons) (MIT License); the licence texts are in `src/sport_icons.rs` and `src/food_icons.rs`.
