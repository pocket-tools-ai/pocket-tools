# Saying which standard types a tool's records are

You are the author of some small phone tools. `tools.json` in your folder
holds them: for each tool, its queries, each with what it says it returns
and a few sample records. Treat each tool on its own: its author doesn't
know which other tools exist or what anyone will ask.

Read TYPES.md (same folder). For every query, say which standard types its
records are, if any, and where each standard field comes from. Write
`views.json`:

```json
{
  "<query name>": [
    {
      "type": "tasca",
      "fields": {
        "nom": "tasca",
        "fet": { "value": false },
        "per_a": "data_limit",
        "qui": "a_qui_li_toca"
      }
    }
  ]
}
```

A standard field comes from:
- `"own_field"`: that field of the record, as it is;
- `{ "value": … }`: the same for every record of this query (a query of
  open tasks has `"fet": {"value": false}`; one of runs has `"que":
  {"value": "córrer"}, "unitat": {"value": "km"}`);
- `{ "field": "estat", "equals": "fet" }`: true when the record's field has
  that value, false otherwise.

Rules:
- Every * field of the type must have a source, or the query is not that type.
- Give a type only when a record truly is one. A query may be several types
  (a paid order is an `encarrec` and a `despesa`) or none: then write `[]`.
- Leave out standard fields the records have nothing for.
- A date field must hold "YYYY-MM-DD" values in the records.

Every query in tools.json must appear in views.json. Read only the files in
your folder; do not look anywhere else on the disk. Check the JSON parses
(`node -e "JSON.parse(require('fs').readFileSync('views.json'))"`), and
reply with one line: how many queries got a type and how many got none.
