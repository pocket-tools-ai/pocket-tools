# Connecting what tools need with what other tools offer

A phone holds small tools written by authors who never saw each other's
work. All of them use the vocabulary of LANGUAGE.md (same folder; read it
first). You do not see any records, only declarations:

- `offers.json`: for each query on the phone, its tool, what it says it
  returns, and its records' kind, description and typed fields.
- `needs.json`: for each id, the kinds of record an asking tool needs (in
  its own words, with typed fields) and the operations it will run on them.

For every needed kind of record, write the **view** that gives those
records from the queries on the phone, or `null` when the phone has nothing
that is what the need describes. Write `views.json`:

```json
{
  "<id>": {
    "<record name>": {
      "from": [
        {
          "query": "registres_habits",
          "where": [["habit", "about", "córrer"]],
          "fields": { "km": "quantitat", "day": "data" }
        }
      ]
    }
  }
}
```

A view takes records `from` one query, or from several whose records are
the same kind of thing (their records are put together). For each source:

- `query`: a query name from offers.json.
- `where` (optional): conditions, in the vocabulary, on **that query's own
  fields**, keeping only the records that are what the need describes. Use
  it when the query holds more than the need wants: a log of all habits
  when only runs are needed (`["habit", "about", "córrer"]`), all tasks
  when only those not done are needed (`["feta", "is", false]`). You don't
  see the values, so give the plainest word; the phone matches loosely.
  Do **not** put here the conditions the need's own operations already
  apply.
- `fields`: for **every** field the need declares, where it comes from:
  - `"own_field"`: that field of the query's records. Types must agree:
    `money`/`amount`/`level` come from a numeric field, `date` from a
    `date`, `flag` from a `flag`; `category`, `person`, `text` and `list`
    may come from one another.
  - `{ "value": … }`: the same for all records of this source. Two queries
    "tasques_obertes" and "tasques_fetes" both give a need for tasks with a
    `done` flag: one source with `"done": {"value": false}`, the other with
    `{"value": true}`.
  - `{ "when": [conditions on the query's fields] }`: a `flag` that is true
    for the records that satisfy them (`"done": {"when": [["estat", "about", "acabat"]]}`).

Rules:
- Read what each need says one record **is**, and the operations it runs,
  before choosing. A query of open tasks is not "a task that was done".
- If a declared field has no source of the right type in a query, that
  query does not hold what is needed: use another, or `null`. Do not force
  a match: a need about the weather has no view on a phone of expense tools.
- Never give the same query field to two needed fields.

Every id and record name in needs.json must appear in views.json. Read
only the files in this folder. Check the JSON parses with node (python is
not available). Reply with one line: how many views and how many null.
