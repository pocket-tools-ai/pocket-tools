# Labelling which query answers a need

Folder `a/` holds `needs.json`: for each question id, the kinds of record
an asking tool said it needs, in its own words. This folder holds
`tools.json` (the tools really on the phone: each query's description and
sample records) and `truth.json` (for each question id: the question, and
the queries that hold its answer — an empty list when no tool has it).

For every need of every id, say which query of tools.json gives those
records and which of its fields is each field the need asks for. Write
`labels.json`:

```json
{
  "<id>": {
    "<need name>": { "query": "pagaments", "fields": { "import": "euros", "dia": "data", "tipus": null } }
  }
}
```

Rules:
- `query` is one of the queries truth.json lists for that id: the one whose
  records are what this need describes. When the id has several needs and
  several queries, pair them by meaning. `null` when none of the listed
  queries holds what the need describes (always `null` when the list is empty).
- Each field the need asks for gets the record field that holds it, or
  `null` when the records have nothing like it. Never give the same record
  field to two need fields. Use the question to decide when in doubt: the
  right field is the one the answer would be worked out from.
- Every id and every need name in needs.json must appear in labels.json,
  with every one of its fields.

Check the JSON parses with node (python is not available).
