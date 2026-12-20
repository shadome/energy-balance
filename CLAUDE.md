# Notes for Claude

## This repository is public: keep personal data out
Everything here is public: files, commit messages, issues, issue comments and the site on GitHub Pages. Don't put any of the following in them, and don't put it in tests either:
- the spreadsheet's ID or address, the Apps Script deployment URL, the API key, or any config holding them. Only `skill/food-entries/config/config.example.json`, with placeholders, belongs here;
- the owner's data: their foods, products and brands, their log, body measurements (weight, height, age), sleep, habits, sports, goals, and anything else read from their sheet;
- links to their private pages: Claude Design, artifacts, Drive documents;
- their name or email.

Use made-up examples and made-up test fixtures, never a copy of the real sheet. In a ticket, describe a need in general terms ("a regional pastry", "a brand's range") rather than quoting what the owner eats.

A personal file meant for the owner, such as the skill zip with the real spreadsheet ID, goes to the owner directly and is never committed.
