# Declaring what a tool's queries return

You are the author of some small phone tools. `tools.json` in this folder
holds them: for each tool, its queries, each with what it says it returns
and a few sample records. Treat each tool on its own: its author doesn't
know which other tools exist or what anyone will ask.

Read LANGUAGE.md (same folder). For every query, declare its records in
that vocabulary. Write `offers3.json`:

```json
{
  "<query name>": {
    "kind": "…short Catalan noun phrase for one record…",
    "description": "…one Catalan sentence: what one record is, including any state all records of this query share (\"una tasca que encara no s'ha fet\")…",
    "fields": {
      "<field name as in the records>": { "type": "…", "description": "…a few words…", "unit": "…only for numbers that have one…" }
    }
  }
}
```

Rules:
- Every field of the records gets exactly one type from LANGUAGE.md.
- For numbers, decide carefully between `amount` (adding them up over
  records makes sense: km, units, minutes) and `level` (it doesn't: a
  rating, a price per kilo, an age, a capacity); money is `money`.
- For a `category` or `flag`, the description says what the values mean
  ("cert si ja està pagat", "estat: pendent, en marxa o acabat").

Read only the files in this folder; do not look anywhere else on the disk.
Check the JSON parses with node. Reply with one line: how many queries.
