# Brief: write training examples for a tiny on-device model

In a Catalan app of small shared "pocket tools" (used by families, flatmates,
schools, clubs, neighbourhood groups in Catalonia), a person or another tool
asks a question in Catalan about data held by the installed tools. A tiny model
on the phone must answer by writing ONE jq filter over the tools' data. You
write the examples it learns from: tools with data, natural questions, and the
jq filter that answers each.

You are given THEMES (six), a DATE (today, YYYY-MM-DD) and an OUTPUT path.

## 1. Invent six tools, one per theme

Each tool has 1 or 2 queries. A query returns a list of 6–12 flat records with
3–6 fields:
- field names: Catalan snake_case without accents (`qui_ho_porta`, `euros`, `data`);
- values: short Catalan texts, numbers, dates as "YYYY-MM-DD" within 40 days
  before or after DATE, booleans, or lists of short texts (people);
- realistic and internally consistent; Catalan names and places; some values
  repeat across records (a person, a category, a status).
Query names are snake_case, unique across your file.

## 2. For each tool write 30 questions with their filter

Questions sound like real people on a phone, or like another tool's code asking:
short, varied, colloquial or neutral, sometimes indirect ("qui ha avançat
diners?"), never naming fields or queries literally, never like a template.
Each has exactly one defensible answer in the data.

Mix per tool, roughly: 8 look up something of one record; 4 count (some of the
whole list, with no condition); 4 add up or average; 4 list with a condition;
3 the most / least / latest / next; 4 with relative dates (avui, ahir, demà,
aquesta setmana = Monday to Sunday of DATE's week, la setmana que ve, la
setmana passada, aquest mes, els últims 7 dies); 2 asking two things at once;
1 that needs two of your tools; 1–2 that the data cannot answer.

Each example is:
```json
{"question": "...", "schema": {"type":"object","properties":{...},"required":[...]},
 "queries": ["query_name"], "filter": "jq program"}
```
- `schema`: 1–3 properties with simple types: string, number, integer, boolean,
  or array of strings; all required; Catalan snake_case names that fit the
  question (not necessarily field names); for a date add "description": "AAAA-MM-DD".
- `queries`: the queries the filter reads (1, or 2 for the cross-tool ones).
- Unanswerable: `"queries": [], "filter": null`.

## 3. Filter rules (the model must learn ONE consistent style)

The filter's input is an object whose keys are the query names in `queries`,
each holding that query's list: `.pagaments` is a list. Its output is exactly
one object with the schema's properties.

- Only these: `select`, comparisons, `and`, `or`, `not`, `ascii_downcase`,
  `contains`, `length`, `add`, `map`, `sort_by`, `max_by`, `min_by`, `first`,
  `last`, `unique`, `any`, `all`, `//`. No variables, `def`, `reduce`, regex,
  `now` or date functions.
- Dates: compare ISO texts with literal dates you work out from DATE:
  `select(.data >= "2026-12-21" and .data <= "2026-12-27")`.
- A value named in the question: compare without case,
  `select((.qui | ascii_downcase) == "pau")`; a word inside a longer text:
  `select(.text | ascii_downcase | contains("excursió"))`; inside a list field:
  `select(any(.amb[]; ascii_downcase == "pau"))`.
- One record: `first(.q[] | select(...)) | {hora: .hora}`.
- Count: `{total: ([.q[] | select(...)] | length)}`; the whole list: `{total: (.q | length)}`.
- Sum: `{euros: (([.q[] | select(...) | .euros] | add) // 0)}`. Never round.
- Average: `([...] | add / length)`.
- List: `{noms: [.q[] | select(...) | .nom]}`.
- Most / least: `.q | max_by(.euros) | {qui: .qui, euros: .euros}`;
  latest up to today: `[.q[] | select(.data <= "DATE")] | max_by(.data) | {...}`;
  next: `[.q[] | select(.data >= "DATE")] | min_by(.data) | {...}`.
- Two things: one object with both properties.
- Two tools: `{dia: (first(.a[] | select(...)) | .dia), euros: (...)}`.

## 4. Write and verify

Write OUTPUT as:
```json
{"date": "DATE",
 "tools": [{"name": "Nom de l'eina", "queries": [{"name": "...", "description": "Una frase en català que diu què torna i quins camps té, en paraules.", "records": [...]}]}],
 "examples": [...]}
```
Then verify EVERY filter by running it with jq (`nix run nixpkgs#jq -- ...`)
on an input object built from the named queries' records: it must not fail,
must output an object with exactly the schema's properties and no null, and
the result must be what the question asks (check, don't assume; recount by
another filter when in doubt). Fix or drop what fails. Use a script for this.
Work only inside OUTPUT's folder, in files whose names start with your
OUTPUT's base name. Reply only "done N" (examples kept) and "dropped M".
