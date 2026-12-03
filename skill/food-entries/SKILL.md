---
name: food-entries
description: Manage the user's food and sport log (the Energy Balance Google Sheet) via its REST API. Use this skill for ANY request that involves viewing, adding, deleting, querying, or analyzing what the user ate or the sport they did, or their food and activity lists. Trigger whenever the user mentions food entries, food log, food diary, meal tracking, "what did I eat", calories or macros eaten, sport sessions, workouts, or any variation thereof — e.g. "I just had an apple", "remove yesterday's lunch", "what have I been eating this week", "log a 45 min run". This skill is the ONLY correct way to interact with this data.
---

# Food Entries Skill (Energy Balance sheet)

The user logs food and sport with the Energy Balance app. Everything lives in one Google Spreadsheet, reached through an Apps Script web app.

## 1. Data model

A **day runs from 04:00 to 04:00**: an entry at `2026-12-04T01:30:00` belongs to **3 December**. Use this rule whenever the user says "today", "yesterday", or names a day. Time zones do not matter: all times are the user's wall clock.

| Tab | Columns |
|---|---|
| `food_log` | `id, datetime, food_id, food, quantity, unit, kcal, protein, carbs, fat, fibre` |
| `sport_log` | `id, start, minutes, activity_id, activity, kcal` |
| `foods` | `id, name, unit, kcal, protein, carbs, fat, fibre, default_qty, pinned, barcode` |
| `activities` | `id, name, kcal_per_hour, default_min, pinned` |
| `settings` | `key, value` (`maintenance_kcal`, `sleep_from`, `sleep_to`, `sleep_ratio`) |

- `unit` is `g`, `ml` or `pc` (piece).
- In `foods`, the nutrition values are **per 100 g / 100 ml, or per piece** for `pc`. `default_qty` is the usual quantity, in the same unit.
- In `food_log`, `kcal…fibre` are the **totals for that quantity**, copied when the row was logged. `food_id` is the `foods` id, or empty for a one-off.
- In `sport_log`, `kcal` is the **total** burnt during the session, basal included, and `start` is when it began.
- `activities.kcal_per_hour` is also a total, basal included.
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
→ `{"ok":true,"tables":{"foods":[…],"activities":[…],"food_log":[…],"sport_log":[…],"settings":[…]}}`. Each row is an object keyed by column name. It always returns **everything**; filter afterwards.

### WRITE (create, update, delete)
```bash
curl -sL -X POST -H "Content-Type: text/plain" --data @ops.json "$URL"
```
with `ops.json`:
```json
{"key":"<KEY>","ops":[
  {"op":"put","table":"food_log","row":{"id":"<new uuid4>","datetime":"2026-12-03T13:05:00","food_id":"","food":"apple","quantity":1,"unit":"pc","kcal":95,"protein":0.5,"carbs":25,"fat":0.3,"fibre":4.4}},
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
   - quantity: as stated, otherwise the food's `default_qty`;
   - totals: values × quantity / 100 for `g`/`ml`, values × quantity for `pc`;
   - `food_id` = the food's id, `food` = its name, `unit` = its unit.
3. If not in `foods`, it is a **one-off**: `food_id` empty, `quantity` 1, `unit` `pc`, and totals you estimate from general knowledge. Say they are estimates.
4. Confirm, for example: `2026-12-03T13:05:00 — Skyr natural, 150 g — 95 kcal, P 16.5 C 6 F 0.3 Fi 0. OK?`
5. One POST with one `put` per entry.

## 6. Adding sport
Resolve `start`, `minutes` and `kcal`. If the activity is in `activities`, `kcal` = `kcal_per_hour` × minutes / 60 unless the user gives a figure, and `activity_id` is the activity's id. If only an end ("I just ran 45 min") is known, `start` = end − duration. Confirm, then `put` into `sport_log`.

## 7. Deleting and editing
- **Delete:** fresh READ → find the candidates → list them with id, datetime, name, quantity and kcal → if more than one could match, ask → confirm → `del`.
- **Edit:** fresh READ → `put` with the same id and only the changed columns. When the quantity changes, rescale the totals: new = old × new_qty / old_qty.

## 8. Reading and analysis
- Filter by app day (04:00 → 04:00), name, and so on, after the READ.
- Show results as plain ASCII tables (never an HTML page or a React app), with the id column when rows may be deleted or edited. Include a TOTAL row for kcal and macros.
- Nutrition comes from the **stored totals** in `food_log`; estimate only for rows whose values are 0 or missing, and say which.
- Energy burnt (if asked): maintenance from `settings` (`maintenance_kcal`) for the day, plus for each sport session max(0, kcal − the basal share of that time). The basal rate while asleep (`sleep_from`→`sleep_to`) is `sleep_ratio` × the awake rate, and the day sums to the maintenance figure.

## 9. Errors
- `{"ok":false,"error":…}` or a non-JSON answer: report it as is and suggest checking the URL and key in `config/config.json`.
- If `applied` differs from the number of ops sent, report the discrepancy.
- Never write after a failed validation: report and ask.
