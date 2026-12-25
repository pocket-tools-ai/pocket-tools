# Connecting what tools need with what other tools offer

A phone holds some small tools written by authors who never saw each
other's work. `offers.json` in this folder says what each query on the
phone returns: its tool, its own description, and for each field of its
records a role and a few words. You do not see any records.

`needs.json` holds, for each id, the kinds of record an asking tool said it
needs, in its own words, with the fields it wants.

For every need decide which query holds those records and which of its
fields is each field the need asks for, or that no query on the phone holds
them. Write `bound.json`:

```json
{ "<id>": { "<need name>": { "query": "pagaments", "fields": { "import": "euros", "dia": "data", "tipus": null } } } }
```

- `query`: a query name from offers.json, or `null` when nothing on the
  phone holds what the need describes. Do not force a match: a need about
  the weather has no answer in a phone of expense and yoga tools.
- `fields`: for each field the need asks for, the query's field that holds
  it, or `null` when the query has nothing like it. Never the same field twice.
- If a field not marked `optional` would be `null`, the query doesn't
  really hold what is needed: consider another query, or `null`.

Every id and need in needs.json must appear. Read only the files in this
folder; do not look anywhere else on the disk. Check the JSON parses with
node (python is not available). Reply with one line: how many needs bound
and how many null.
