# Contrast sets for a tiny Catalan question-answering model

A 0.6B on-device model answers questions in Catalan about the data of small "pocket tools" (apps a family or group of friends share). It reads what each read function ("query") returns and writes a jq filter; code runs the filter. Its main error: it COUNTS records when the question wanted the SUM of a number field (or the reverse), or picks the wrong number field. You write training examples built as *contrast sets* that teach exactly this distinction.

## What to write

One JSON file (path given to you) shaped exactly:

```
{"tools": [{"name": "Nom de l'eina", "queries": [{"name": "snake_case_name", "description": "one Catalan sentence: what it returns and its fields, in words", "records": [ ... 8–12 flat records ... ]}]}],
 "examples": [{"question": "...", "schema": {...}, "queries": ["query_name"], "filter": "jq filter"}]}
```

- 6 tools on the themes given to you, each with 1–2 queries. Records: 4–6 fields, Catalan snake_case names without accents. EVERY query must have: at least one text field naming a person/category, a date field "YYYY-MM-DD" (within 40 days of the "today" given to you), and at least TWO number fields of different nature — one that is naturally added up (euros, km, minuts, litres, unitats, hores, punts…) and one that is not (edat, nota, temperatura, preu_unitari, pis, numero…) or a second summable one with a different unit. Some queries also get a boolean.
- About 130 examples in total.

## The contrast sets (the point of this task)

For each query write at least 4 contrast sets. A contrast set takes ONE selection of records (all of them; or those of one person/category; or those in a date range; or those with a boolean true/false) and asks, in everyday words, for different things about that same selection:

1. how many records there are — count ("Quantes vegades…", "Quants cops…", "Quantes sortides…")
2. the total of a summable field — sum ("Quant he gastat…", "Quants quilòmetres portem…", "Quantes hores hi he dedicat…", "Quants litres…"). NOTE these often start with "Quants/Quantes" + a unit noun, exactly like a count, but they are sums. Write many of these.
3. the total of the OTHER summable field, when the query has two
4. the average of a number field ("de mitjana", "per terme mitjà", "normalment quant…")
5. which ones — a list of a text field
6. the one with the most/least of a number field, or the latest/next by date
7. a yes/no about whether any exists

Not every set needs all seven, but every set needs BOTH a count and a sum over the same selection, worded so only the meaning tells them apart. Vary wording a lot: colloquial, short, indirect, typed on a phone; never name fields or functions; never template-like. Use relative dates in about a fifth ("ahir", "aquesta setmana" = Monday to Sunday of today's week, "la setmana passada", "la setmana que ve", "aquest mes"). No ambiguity: one defensible answer.

Also write ~8 questions that the tools cannot answer (other topic, or a field that doesn't exist): "queries": [], "filter": null.

## Schema

`{"type":"object","properties":{...},"required":[...]}` with 1–2 properties (Catalan snake_case): "integer" for counts, "number" for sums/averages, "string" (add "description":"AAAA-MM-DD" for dates), "boolean", or {"type":"array","items":{"type":"string"}}.

## Filter conventions (follow exactly; the input is an object {query_name: [records]})

- count: `{k: ([.q[] | select(C)] | length)}`  — whole list: `{k: (.q | length)}`
- sum: `{k: (([.q[] | select(C) | .f] | add) // 0)}`
- average: `{k: ([.q[] | select(C) | .f] | add / length)}`
- list: `{k: [.q[] | select(C) | .f]}`
- one record: `first(.q[] | select(C)) | {k: .f}`
- most/least/latest/next: `[.q[] | select(C)] | max_by(.g) | {k: .f}` (or `min_by`; without a condition `.q | max_by(.g) | {k: .f}`)
- yes/no: `{k: (([.q[] | select(C)] | length) > 0)}`
- two answers: `{k1: (...), k2: (...)}` using the forms above
- conditions C, joined with ` and `: text equality `(.f | ascii_downcase) == "lowercase text"`; text containment `(.f | ascii_downcase | contains("lowercase"))`; dates `.d >= "2027-01-04" and .d <= "2027-01-10"` or `.d == "..."`; numbers `.n > 3`; booleans `.b` / `(.b | not)`.
- Without a condition drop the `select(...)`.

## Verify

Run every filter with jq against the records (`nix run nixpkgs#jq -- ...`; write a small script) and make sure each gives a non-null object with the schema's keys and the right types; fix what fails. Check by reasoning that each count/sum pair gives DIFFERENT numbers (if they coincide, change the data). Validate the file parses.

Work only inside the folder of the path given to you, in files starting with your file's name; read no other file under crates/local-ai/spike except this brief. Reply only "done N" with the number of examples and how many are counts, sums, averages; quote no question.
