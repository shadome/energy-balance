---
name: food-entries
description: Manage the user's food and sport log (the Energy Balance Google Sheet) via its REST API. Use this skill for ANY request that involves viewing, adding, deleting, querying, or analyzing what the user ate or the sport they did, or their food and activity lists. Trigger whenever the user mentions food entries, food log, food diary, meal tracking, "what did I eat", calories or macros eaten, sport sessions, workouts, or any variation thereof — e.g. "I just had an apple", "remove yesterday's lunch", "what have I been eating this week", "log a 45 min run". Also trigger when the user sends a photo of a nutrition label or of a food package, even with no text or just "add this". This skill is the ONLY correct way to interact with this data.
---

# Food Entries Skill (Energy Balance sheet)

The user logs food and sport with the Energy Balance app. Everything lives in one Google Spreadsheet, reached through an Apps Script web app.

## 1. Data model

A **day runs from 04:00 to 04:00**: an entry at `2026-12-04T01:30:00` belongs to **3 December**. Use this rule whenever the user says "today", "yesterday", or names a day. Time zones do not matter: all times are the user's wall clock.

| Tab | Columns |
|---|---|
| `food_log` | `id, datetime, food_id, food, quantity, unit, kcal, protein, carbs, fat, fibre` |
| `sport_log` | `id, start, minutes, activity_id, activity, kcal` |
| `foods` | `id, name, unit, kcal, protein, carbs, fat, fibre, default_qty, default_portion, pinned, barcode` |
| `portions` | `id, food_id, food, portion, size` |
| `activities` | `id, name, kcal_per_hour, met, default_min, pinned` |
| `settings` | `key, value` (`maintenance_kcal`, `weight_kg`, `height_cm`, `age`, `sex`, `daily_activity`, `sleep_from`, `sleep_to`, `sleep_ratio`) |

- In `foods`, `unit` is `g` or `ml` and the nutrition values are **per 100 g / 100 ml**. (A few foods from before portions may have `pc`: values per piece.)
- `portions` gives named amounts of a food, in its unit: `Baguette · piece · 250`, `Baguette · slice · 25`. `food_id` links it to the food; `food` repeats the name for reading.
- The usual amount of a food is `default_qty` of `default_portion` (e.g. 1 × `piece`), or `default_qty` g/ml when `default_portion` is empty.
- In `food_log`, `unit` is `g`, `ml`, or the name of one of the food's portions (`quantity` 3, `unit` `slice`); old rows may say `pc`. `kcal…fibre` are the **totals for that quantity**, copied when the row was logged. `food_id` is the `foods` id (empty only on old one-off rows).
- In `sport_log`, `kcal` is the **total** burnt during the session, basal included, and `start` is when it began.
- `activities.kcal_per_hour` is also a total, basal included. `met` = `kcal_per_hour` ÷ `weight_kg` (3 decimals): the app keeps it so that a new weight rescales every activity (`kcal_per_hour` = round(`met` × `weight_kg`)). **Never show a MET to the user or ask for one**: talk in kcal per hour. Whenever you write a `kcal_per_hour` (new activity or a changed rate), write its `met` with it.
- `settings.maintenance_kcal` is a number, or `auto`: then it is the estimate from the profile (section 8).
- The app only offers times on the quarter hour (13:00, 13:15…). Use quarter hours too: "just now" at 13:12 → `13:00:00`.
- `pinned` is `x` or empty.
- Grams for protein, carbs, fat and fibre.

## 2. Endpoint and key

`config/config.json` (relative to this skill's directory) holds `endpoint_url` and `key`. Read both before any call:

```bash
CFG=<skill-directory>/config/config.json
URL=$(python3 -c "import json;print(json.load(open('$CFG'))['endpoint_url'])")
KEY=$(python3 -c "import json;print(json.load(open('$CFG'))['key'])")
```

Always follow redirects (`curl -L`). Send POST bodies as `text/plain`.

## 3. API

### READ
```bash
curl -sL "$URL?key=$KEY"
```
→ `{"ok":true,"tables":{"foods":[…],"portions":[…],"activities":[…],"food_log":[…],"sport_log":[…],"settings":[…]}}`. Each row is an object keyed by column name. It always returns **everything**; filter afterwards.

### WRITE (create, update, delete)
```bash
curl -sL -X POST -H "Content-Type: text/plain" --data @ops.json "$URL"
```
with `ops.json`:
```json
{"key":"<KEY>","ops":[
  {"op":"put","table":"food_log","row":{"id":"<new uuid4>","datetime":"2026-12-03T13:05:00","food_id":"<apple's id>","food":"Apple","quantity":1,"unit":"piece","kcal":94,"protein":0.5,"carbs":24.8,"fat":0.4,"fibre":4.3}},
  {"op":"del","table":"food_log","id":"<existing id>"}
]}
```
→ `{"ok":true,"applied":2}`.
- `put` inserts the row, or **updates** the row with the same `id` (only the columns given). For `settings`, the identifying column is `key`.
- `del` removes the row with that id. It is not an error if the row does not exist.
- **You must create the id** for new rows: a fresh UUID v4 (`python3 -c "import uuid;print(uuid.uuid4())"`).
- Ops are applied in order. Retrying a whole batch is safe.

## 4. Sacred rules
1. **Datetime format is sacred:** exactly `yyyy-MM-dd'T'HH:mm:ss` (e.g. `2026-03-31T14:30:00`). No zone, no milliseconds, no date-only strings.
2. **No empty required fields:** a food row needs `id, datetime, food, quantity, unit, kcal`; a sport row needs `id, start, minutes, activity, kcal`. Macros may be 0 if unknown, but say so.
3. **IDs for update/delete come from a fresh READ**, never from memory or a guess.
4. **Confirm before every write.** Show exactly what will be written or deleted.
5. **Use the URL and key from `config/config.json`.** If calls fail with `bad key` or non-JSON output, tell the user that the config may need updating (after a redeployment the URL can change).

## 5. Adding food
1. Resolve the **datetime** (explicit date/time; "just now" → now; meal words → breakfast 08:00, lunch 12:30, snack 15:00, dinner 19:30, stated in the confirmation; otherwise ask).
2. Look the food up in `foods` (case-insensitive, by name). If it matches:
   - amount: as stated ("2 slices" → 2 of the food's `slice` portion; "80 g" → 80 `g`), otherwise its usual amount (`default_qty` of `default_portion`);
   - grams (or ml) = quantity × the portion's `size`, or the quantity itself for `g`/`ml`;
   - totals: values × grams / 100 (for an old `pc` food: values × quantity);
   - `food_id` = the food's id, `food` = its name, `unit` = `g`/`ml` or the portion name as written in `portions`.
   - A portion the food does not have (e.g. "a bowl" of rice with no `bowl`): ask for the weight, or log it in grams.
3. If not in `foods`, **create the food first**, never a log row with typed-in totals: a `foods` row with values **per 100 g** (or 100 ml for drinks) from the label or general knowledge, and a `portions` row for the amount the user means (e.g. `piece` = 120 g). Say which values are estimates. Then log it as in step 2.
4. Confirm, for example: `2026-12-03T13:05:00 — Baguette, 3× slice (75 g) — 206 kcal, P 7 C 42 F 1 Fi 2.2. OK?`
5. One POST with one `put` per row.

## 5b. A food from a photo of its label
The user sends a photo of a nutrition table (and maybe of the package front).
1. Read from the photo: the product name and brand if visible, whether the table is per 100 g or per 100 ml, and per 100 g/ml: kcal (if only kJ is printed, kJ ÷ 4.184), fat, carbohydrate, fibre, protein. Ignore the per-portion and %RI columns and the "of which" rows (sugars, saturates). "Traces" or "<0.5 g" → 0 or 0.5 as printed. Fibre not printed → 0, and say so. Note the portion size if printed ("par biscuit (12,5 g)").
2. Fresh READ. If a food with that name or barcode already exists, say so and use it instead of creating a duplicate.
3. Show what you read and ask in one message: the name to use (propose a short one, e.g. `Galettes de riz (Bjorg)`), the portion name if one is printed (`biscuit` = 12.5 g), the usual amount, and whether to log some now (how much, when). Values you could not read clearly: ask, never guess silently.
4. One POST: `put` into `foods` (`unit` `g` or `ml`, values per 100, `default_qty`/`default_portion`, `pinned` empty unless asked), one `put` into `portions` per portion (`id` new uuid, `food_id`, `food` = name, `portion`, `size`), and the `food_log` row if the user wants it logged (section 5, step 2).
5. Tell the user the food is now in the app's list after its next sync.

## 6. Adding sport
Resolve `start` and `minutes`; `kcal` always follows: `kcal_per_hour` × minutes / 60, and `activity_id` is the activity's id. If the activity is not in `activities`, create it first: `kcal_per_hour` = round(MET × `weight_kg` from `settings`), with the MET from the Compendium of Physical Activities, and `met` = `kcal_per_hour` ÷ `weight_kg` (3 decimals). Tell the user the kcal per hour, and that it is an estimate; not the MET. If only an end ("I just ran 45 min") is known, `start` = end − duration. Confirm, then `put` into `sport_log`.

## 7. Deleting and editing
- **Delete:** fresh READ → find the candidates → list them with id, datetime, name, quantity and kcal → if more than one could match, ask → confirm → `del`.
- **Edit:** fresh READ → `put` with the same id and only the changed columns. When the quantity changes, rescale the totals: new = old × new_amount / old_amount (in grams when the unit changes between `g` and a portion). Same for sport: kcal = old kcal × new minutes / old minutes.

## 8. Reading and analysis
- Filter by app day (04:00 → 04:00), name, and so on, after the READ.
- Show results as plain ASCII tables (never an HTML page or a React app), with the id column when rows may be deleted or edited. Include a TOTAL row for kcal and macros.
- Nutrition comes from the **stored totals** in `food_log`; estimate only for rows whose values are 0 or missing, and say which.
- Energy burnt (if asked): maintenance for the day: `maintenance_kcal` from `settings`, or when it is `auto`, (10 × `weight_kg` + 6.25 × `height_cm` − 5 × `age` + 5 for `sex` m, − 161 for f) × `daily_activity`, rounded to 10 kcal (2200 if the profile is incomplete); plus for each sport session max(0, kcal − the basal share of that time). The basal rate while asleep (`sleep_from`→`sleep_to`) is `sleep_ratio` × the awake rate, and the day sums to the maintenance figure.

## 9. Errors
- `{"ok":false,"error":…}` or a non-JSON answer: report it as is and suggest checking the URL and key in `config/config.json`.
- If `applied` differs from the number of ops sent, report the discrepancy.
- Never write after a failed validation: report and ask.
