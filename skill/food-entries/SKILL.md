---
name: food-entries
description: Manage the user's food and sport log (the Energy Balance Google Sheet) through the Google Sheets connector. Use this skill for ANY request that involves viewing, adding, deleting, querying, or analyzing what the user ate or the sport they did, or their food and activity lists. Trigger whenever the user mentions food entries, food log, food diary, meal tracking, "what did I eat", calories or macros eaten, sport sessions, workouts, or any variation thereof — e.g. "I just had an apple", "remove yesterday's lunch", "what have I been eating this week", "log a 45 min run". Also trigger when the user sends a photo of a nutrition label or of a food package, even with no text or just "add this", or asks to estimate, refine or check the micronutrients (vitamins, minerals) of their foods. This skill is the ONLY correct way to interact with this data.
---

# Food Entries Skill (Energy Balance sheet)

The user logs food and sport with the Energy Balance app. Everything lives in one Google Spreadsheet. The app reaches it through an Apps Script web app; you read and write it with the Google Sheets connector (section 2).

## 1. Data model

A **day runs from 04:00 to 04:00**: an entry at `2026-12-04T01:30:00` belongs to **3 December**. Use this rule whenever the user says "today", "yesterday", or names a day. Time zones do not matter: all times are the user's wall clock.

The columns each tab can have (the order in the sheet differs: always go by the header row):

| Tab | Columns |
|---|---|
| `food_log` | `id, datetime, food_id, food, quantity, unit, kcal, protein, fibre, size` (may also have `carbs, fat`) |
| `sport_log` | `id, start, minutes, activity_id, activity, kcal, intensity` |
| `foods` | `id, name, unit, kcal, protein, carbs, fat, fibre, default_qty, default_portion, unit_g, pinned, barcode, tags`, then the estimate columns: `ciqual_code, ciqual_name, sugars_g, sat_fat_g, salt_g, calcium_mg, iron_mg, magnesium_mg, potassium_mg, zinc_mg, iodine_ug, selenium_ug, vit_a_ug, vit_d_ug` (section 5d) |
| `activities` | `id, name, kcal_per_hour, met, default_min, pinned, icon` |
| `settings` | `key, value` (`maintenance_kcal`, `weight_kg`, `height_cm`, `age`, `sex`, `daily_activity`, `sleep_from`, `sleep_to`, `sleep_ratio`) |

- **The dictionary (`foods`) is the source of truth.** A food's values come from its label, its package photo or its barcode (Open Food Facts) when it has one. They are never replaced by values from a database. Keep the product's own name, with the brand in parentheses (`Super Griller 2.0, vegan seitan sausages, organic (Wheaty)`).
- The app's main views follow **kcal, protein and fibre**. `foods` also holds `carbs`, `fat` and the **micronutrient estimates** of section 5d. They use the same basis as `kcal`: per 100 g for a `g` food, per unit for a `unit` food. An empty cell means unknown, never 0.
- `food_log` keeps only the kcal, protein and fibre totals (and `carbs`, `fat` on old rows). The micronutrients of an entry come from its food (`food_id`) × the amount eaten. Never add micronutrient columns to `food_log`.
- The header of a fresh READ is the list of columns that exist. A column the user adds later (for example `vit_b12_ug`) is filled like the others.
- **Two measures only: grams and units.** There are no millilitres (liquids are weighed: a value per 100 ml counts as per 100 g) and no named portions: a croissant, a slice, a bar, an egg, a glass is **1 unit**.
- In `foods`, `unit` is `g` (values **per 100 g**) or `unit` (values **per unit**, for a food whose weight is unknown: an egg, a coffee). Older rows may say `pc`: read it as `unit`.
- `unit_g` is what one unit of a `g` food weighs (Croissant: 55). Blank when the food is only weighed. A food has one unit weight at most: pick the usual size.
- The usual amount is `default_qty` units when `default_portion` is `unit`, else `default_qty` grams (a `unit` food is always counted in units).
- `tags` groups the foods for the app's *Add food* window: comma-separated, lowercase (`proteins, home cooked`). See section 5c.
- In `food_log`, `unit` is `g` or `unit` (`quantity` 2, `unit` `unit` = two croissants). `kcal, protein, fibre` are the **totals for that quantity**, copied when the row was logged. `food_id` is the `foods` id (empty only on old one-off rows).
- `size` (only for `unit` `unit`) is `low` when the portion was smaller than usual (−20 % on the totals), `high` when bigger (+20 %), or empty. A row in grams always has it empty: the weight is exact.
- **One food, one measure, one time = one row.** Never write a second `food_log` row with the same `food_id`, `unit` and `datetime` as an existing one: add to that row instead (quantity and totals summed). The app does the same. A row of another `size` is a different row.
- In `sport_log`, `kcal` is the **total** burnt during the session, basal included, and `start` is when it began. `intensity` is `low` (the session felt easier: −20 % on the activity's rate), `high` (harder: +20 %) or empty (its average).
- `activities.kcal_per_hour` is also a total, basal included, and an **average**: activity names are plain (`Cycling`, not `Cycling 18 km/h`). `met` = `kcal_per_hour` ÷ `weight_kg` (3 decimals): the app keeps it so that a new weight rescales every activity (`kcal_per_hour` = round(`met` × `weight_kg`)). **Never show a MET to the user or ask for one**: talk in kcal per hour. Whenever you write a `kcal_per_hour` (new activity or a changed rate), write its `met` with it.
- `activities.icon` is optional, one of `bike`, `dumbbell`, `badminton`, `table-tennis`, `tennis`, `run`, `walk`, `hike`, `swim`, `yoga`, `football`, `basketball`, `volleyball`, `boxing`, `kayak`, `ski`, `skate`, `golf`, `cardio`, `other`; empty for none. Give a new activity the one that fits its name (Cycling → `bike`, Strength training → `dumbbell`).
- `settings.maintenance_kcal` is a number, or `auto`: then it is the estimate from the profile (section 8).
- The app only offers times on the half hour (13:00, 13:30). Use half hours too: "just now" at 13:12 → `13:00:00`.
- `pinned` is `x` or empty: a favourite, listed first in *Add food* / *Add sport*.
- Grams for protein and fibre.
- An old `portions` tab may still be in the sheet: it is no longer read. Ignore it.

## 2. Access: the Google Sheets connector

`config/config.json` (in this skill's directory) holds `spreadsheet_id`, the Energy Balance spreadsheet. Read it first.

Everything goes through the **Google Sheets connector**: `get_values` to read, `get_spreadsheet` for the tabs' ids, `update_spreadsheet` to write. If these tools are not available in the conversation, ask the user to turn the Google Sheets connector on for this chat, and stop.

## 3. Reading and writing

### READ
- `get_values` with range `<tab>!A1:AZ` (`foods`, `food_log`, `sport_log`, `activities`, `settings`). Read the tabs the task needs, fresh, **right before** any write: the app writes to the same sheet.
- Row 1 is the header. Map columns **by name, never by position**: the order differs between tabs and can change. A row shorter than the header has empty cells at its end.
- Values come as the sheet shows them (French locale). Numbers have a **decimal comma**: `100,8` is 100.8. Text cells keep a dot (settings `sleep_ratio` `0.65`). Datetimes are text, `2026-12-03T13:00:00`. One typed by hand may show as `2026-12-03 13:00:00`, which means the same.
- Row numbers: `values[0]` is the header (sheet row 1), so `values[i]` is sheet row i + 1, and its 0-based `rowIndex` for writes is `i`.
- Tab ids for writes: `get_spreadsheet` with `fields` `["sheets.properties.sheetId", "sheets.properties.title"]`.

### WRITE: one `update_spreadsheet` call
All the changes of one request go in **one** `update_spreadsheet` call, as a list of `requests`. They are applied in order, all or none. Every cell is written **typed**:
- `{"userEnteredValue": {"stringValue": "…"}}` for text: `id`, `food_id`, `activity_id`, `datetime`, `start`, names, `unit`, `tags`, `barcode`, `pinned`, `size`, `intensity`, `icon`, `default_portion`, `ciqual_code`, `ciqual_name`, and every `settings` value;
- `{"userEnteredValue": {"numberValue": 9.3}}` for amounts: `kcal`, `protein`, `carbs`, `fat`, `fibre`, `quantity`, `default_qty`, `unit_g`, `minutes`, `kcal_per_hour`, `met`, `default_min` and the estimate columns;
- `{}` for an empty cell.

**Never use `update_values` or `append_values`**: they read text as if it were typed by hand. A datetime becomes a date, a barcode loses its leading zeros, and `9.3` becomes the 9th of March.

The rest of this skill says `put` and `del`. They mean:
- **`put`, new row:** `appendCells` on the tab's `sheetId`, with `"fields": "userEnteredValue"` and one cell per header column, in header order (`{}` where there is nothing). The `id` is a fresh UUID v4 (`python3 -c "import uuid;print(uuid.uuid4())"`).
- **`put` on an existing row** (same `id`, or same `key` in `settings`): `updateCells` with `"start": {"sheetId": …, "rowIndex": …, "columnIndex": …}` and `"fields": "userEnteredValue"`, for the changed cells only (one request per cell, or per run of adjacent cells).
- **`del`:** `deleteDimension` with `{"range": {"sheetId": …, "dimension": "ROWS", "startIndex": rowIndex, "endIndex": rowIndex + 1}}`. Put the deletions after the other requests of the call, highest row first, so the other row numbers stay right.
- **A column the header lacks:** an older sheet may have no `size` column, for example. Add it first with `updateCells`: its name as a `stringValue` in the first empty cell of row 1. Never write under a column that has no header.

Example: log two croissants at 13:00, when the `food_log` header is `id, datetime, food_id, food, quantity, unit, kcal, protein, carbs, fat, fibre`:
```json
{"requests": [{"appendCells": {"sheetId": <food_log's sheetId>, "fields": "userEnteredValue", "rows": [{"values": [
  {"userEnteredValue": {"stringValue": "<new uuid4>"}},
  {"userEnteredValue": {"stringValue": "2026-12-03T13:00:00"}},
  {"userEnteredValue": {"stringValue": "<the croissant's id>"}},
  {"userEnteredValue": {"stringValue": "Croissant / pain au chocolat"}},
  {"userEnteredValue": {"numberValue": 2}},
  {"userEnteredValue": {"stringValue": "unit"}},
  {"userEnteredValue": {"numberValue": 463.7}},
  {"userEnteredValue": {"numberValue": 8.5}},
  {}, {},
  {"userEnteredValue": {"numberValue": 3}}
]}]}}]}
```
After the call, READ the rows you touched and check them. The app shows the change after its next sync.

## 4. Sacred rules
1. **Datetime format is sacred:** exactly `yyyy-MM-dd'T'HH:mm:ss` (e.g. `2026-03-31T14:30:00`), written as text. No zone, no milliseconds, no date-only strings.
2. **No empty required fields:** a food row needs `id, datetime, food, quantity, unit, kcal`; a sport row needs `id, start, minutes, activity, kcal`. Protein and fibre may be 0 if unknown, but say so.
3. **IDs and row numbers for an update or a delete come from a fresh READ** made right before the write, never from memory or a guess.
4. **Confirm before every write.** Show exactly what will be written or deleted.
5. **Typed cells only** (section 3), in the spreadsheet named by `config/config.json`.

## 5. Adding food
1. Resolve the **datetime**, on the half hour (explicit date/time; "just now" → now; meal words → breakfast 08:00, lunch 12:30, snack 15:00, dinner 19:30, stated in the confirmation; otherwise ask).
2. Look the food up in `foods` (case-insensitive, by name). If it matches:
   - amount: as stated ("2 croissants", "a slice" → units; "80 g" → grams), otherwise its usual amount;
   - units of a `g` food need its `unit_g`; if it has none, ask the weight (and offer to save it as `unit_g`) or log grams;
   - totals: for grams, values × grams / 100; for units of a `g` food, values × quantity × `unit_g` / 100; for a `unit` food, values × quantity;
   - a portion in units the user calls big or small ("a big plate", "a small bowl"): totals × 1.2 with `size` `high`, or × 0.8 with `size` `low`;
   - `food_id` = the food's id, `food` = its name, `unit` = `g` or `unit`.
3. If not in `foods`, **create the food first**, never a log row with typed-in totals: a `foods` row with kcal, protein, carbs, fat and fibre **per 100 g** from the label (or, for a food without one, such as a bakery pastry or a home-cooked dish, from the closest Ciqual food or recipe, section 5d), its `unit_g` when it comes in units, its `tags` (section 5c) and its **micronutrient estimates** (section 5d), all in the same `put`. Say which values are estimates. Then log it as in step 2.
4. **Merge**: if `food_log` already has a row with the same `food_id`, `unit`, `size` and `datetime`, `put` that row with the summed quantity and totals instead of adding one.
5. Confirm, for example: `2026-12-03T13:00:00 — Croissant ×2 (110 g) — 462 kcal, P 9 Fi 2.6. OK?`
6. One write call (section 3) with one `put` per row.

## 5b. A food from a photo of its label
The user sends a photo of a nutrition table (and maybe of the package front).
1. Read from the photo: the product name and brand if visible, and per 100 g (per 100 ml counts as per 100 g): kcal (if only kJ is printed, kJ ÷ 4.184), fat, saturated fat, carbs, sugars, fibre, protein, salt, and any vitamin or mineral line (for example "Calcium 120 mg"). Ignore the per-portion and %RI columns. "Traces" or "<0.5 g" → 0 or 0.5 as printed. Fibre not printed → 0, and say so. Note the portion size if printed ("par biscuit (12,5 g)"): it is the `unit_g`.
2. Fresh READ. If a food with that name or barcode already exists, say so and use it instead of creating a duplicate. If a barcode is visible (or the user types one), write its digits in `barcode` as text, keeping leading zeros: the app's scanner then finds the food.
3. Show what you read and ask in one message: the name to use (propose a short one, e.g. `Galettes de riz (Bjorg)`), the unit weight if one is printed, the usual amount, the tags you propose, the Ciqual food your micronutrient estimate is based on (section 5d, one line), and whether to log some now (how much, when). Values you could not read clearly: ask, never guess silently.
4. One write call: `put` into `foods` (`unit` `g`, label values per 100 g, `unit_g`, `default_qty`/`default_portion`, `tags`, `pinned` empty unless asked, and the estimate columns), and the `food_log` row if the user wants it logged (section 5, step 2).
5. Tell the user the food is now in the app's list after its next sync.

## 5c. Tags
The app's *Add food* window shows ★ Favourites, then one button per tag found in `foods.tags` (A→Z), then *Other* for foods without a tag. Tags are free words, so the set is whatever the foods carry.
- Lowercase, comma-separated, plural where natural: `pastries`, `proteins`, `home cooked`, `fruits & veg`.
- A food can have several (`proteins, home cooked`); every food should have at least one.
- Keep **about ten tags** in all, each holding a fraction of the list. Reuse the existing ones (list them from a fresh READ) before inventing one.
- *Favourites* is not a tag: it is the `pinned` column.
- To refine (rename, merge, split, retag), READ, propose the new tag of each food as a table, and after the user agrees, one `put` per changed food with only `id` and `tags`.

## 5d. Micronutrient estimates
Labels rarely print vitamins and minerals, so every food gets **estimates** of them, based on the closest food of the French Ciqual 2025 table. Ciqual is only a reference here: it never replaces a value the food already has.
- **When:** every time you create a food (sections 5 and 5b), in the same `put`, without a separate question. The confirmation names the basis in one line, e.g. `Micronutrients estimated from Ciqual 25232, Plant-based sausage with wheat or seitan`. The user can refuse it. Also on request (section 5e).
- **Columns:** `sugars_g, sat_fat_g, salt_g, calcium_mg, iron_mg, magnesium_mg, potassium_mg, zinc_mg, iodine_ug, selenium_ug, vit_a_ug, vit_d_ug`, plus any other estimate column the header has (the unit is in its name). Fill them per 100 g (per unit for a `unit` food: Ciqual's value × the unit's weight / 100).
- **What wins:** anything printed on the label (sugars, saturated fat, salt, carbs, fat, a vitamin or mineral line) is copied from the label. Ciqual fills only the rest. For a food without a label, Ciqual also gives kcal, protein, carbs, fat and fibre, and you say they are estimates.
- **Choosing the basis:** the Ciqual food of the same kind and the same state (raw or cooked, dried, prepacked or from a bakery). For a dish, use a weighted mix of its ingredients, or an average of 2–3 close foods.
- **Recording it:** `ciqual_code` is the code, or several codes separated by `, ` (for a mix). `ciqual_name` is the Ciqual name, starting with:
  - `Approximate: ` when the match is loose (a regional pastry estimated from *Brioche (average)*);
  - `Recipe: ` for a weighted mix (`Recipe: green lentils, boiled (200 g) + soy sauce (10 g)`);
  - `Average of: ` for an average of close foods.
- **Ciqual's special values:** a missing value (`-`, empty or `null`) leaves the cell empty, meaning unknown. `traces` (`t`) is 0. `< x` is x ÷ 2.
- **Where to find Ciqual:** the app's repository publishes a vegetarian extract of Ciqual 2025 (Anses, Licence Ouverte / Etalab 2.0):
  - `https://shadome.github.io/energy-balance/data/ciqual-index.json`: `fields` names the columns of each row in `foods`: code, French and English names, group codes, then kcal, protein, carbs, fat and fibre per 100 g.
  - `https://shadome.github.io/energy-balance/data/ciqual-nutrients.json`: all 74 components. `values[k][i]` is component `keys[k]` of food `codes[i]`. The keys are `sugars, sat_fat, salt, calcium, iron, magnesium, potassium, zinc, iodine, selenium, vit_a, vit_d` (and `vit_b12`, `vit_c`, `vit_b9`, `vit_e`…), in g, mg or µg per 100 g like the sheet's columns.

  Fetch them with code when you can (search the French and English names). Otherwise estimate from what you know of Ciqual or of typical compositions, and say the values are from memory.

## 5e. Refining the dictionary's estimates (on request)
When the user asks to refine, complete or check the micronutrients ("estimate the micronutrients of my foods", "add vitamin B12 to the foods"):
1. Fresh READ. List the foods whose estimate columns are empty, all of them if a new column was just added, or the foods the user names.
2. Propose a table: food, the proposed Ciqual basis (code and name, marked *approximate* when loose), and 3 or 4 telling values (for example iron, calcium, vit D). Flag foods with no sensible basis and leave them empty.
3. After the user agrees, one write call with one `put` per food containing only `id`, `ciqual_code`, `ciqual_name` and the estimate columns. Never change the name, kcal, protein, carbs, fat, fibre, tags or barcode while doing this.

## 6. Adding sport
Resolve `start` (on the half hour) and `minutes`; `kcal` always follows: `kcal_per_hour` × minutes / 60, × 0.8 if the user says it was an easy session (`intensity` `low`), × 1.2 if hard (`high`), and `activity_id` is the activity's id. Never put a speed or intensity in an activity's name: use the session's `intensity`. If the activity is not in `activities`, create it first: `kcal_per_hour` = round(MET × `weight_kg` from `settings`), with the MET from the Compendium of Physical Activities, and `met` = `kcal_per_hour` ÷ `weight_kg` (3 decimals). Tell the user the kcal per hour, and that it is an estimate; not the MET. If only an end ("I just ran 45 min") is known, `start` = end − duration. Confirm, then `put` into `sport_log`.

## 7. Deleting and editing
- **Delete:** fresh READ → find the candidates → list them with id, datetime, name, quantity and kcal → if more than one could match, ask → confirm → `del`.
- **Edit:** fresh READ → `put` with the same id and only the changed columns. When the quantity changes, rescale the totals: new = old × new_amount / old_amount (in grams when the unit changes between `g` and `unit`). Same for sport: kcal = old kcal × new minutes / old minutes (and × 1.2 / 0.8 or back when the intensity changes; the same for a food's `size`). If the edited row now has the same food, unit and datetime as another, merge them (section 5, step 4) and `del` the edited one.

## 8. Reading and analysis
- Filter by app day (04:00 → 04:00), name, and so on, after the READ.
- Show results as plain ASCII tables (never an HTML page or a React app), with the id column when rows may be deleted or edited. Include a TOTAL row for kcal, protein and fibre.
- Nutrition comes from the **stored totals** in `food_log`; estimate only for rows whose values are 0 or missing, and say which.
- Micronutrients (asked for a day or a period): for each entry, take its food's estimate columns × the grams eaten / 100 (× the quantity for a `unit` food). Leave out cells that are empty, and say how much of what was eaten has a known value ("iron known for 85 % of the grams"). They are estimates: say so.
- Energy burnt (if asked) counts from the bedtime before the day to its bedtime: maintenance for the day: `maintenance_kcal` from `settings`, or when it is `auto`, (10 × `weight_kg` + 6.25 × `height_cm` − 5 × `age` + 5 for `sex` m, − 161 for f) × `daily_activity`, rounded to 10 kcal (2200 if the profile is incomplete); plus for each sport session max(0, kcal − the basal share of that time). The basal rate while asleep (`sleep_from`→`sleep_to`) is `sleep_ratio` × the awake rate, and the day sums to the maintenance figure.

## 9. Errors
- If the connector can't find or open the spreadsheet, report it as is. Suggest checking `spreadsheet_id` in `config/config.json`, and that the connector is signed in to the Google account that owns the sheet.
- A failed `update_spreadsheet` call applies nothing: report the error and don't retry blindly.
- If the READ after a write doesn't show what you wrote, report the difference.
- Never write after a failed validation: report and ask.
