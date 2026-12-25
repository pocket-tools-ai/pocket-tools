# Writing the glue between tools declared as MCP servers

A phone holds small tools written by authors who never saw each other's
work. Each one exposes what it can answer as an MCP server. A tool can ask
for something it doesn't hold itself; you write the SQLite query that
answers from the other tools. You do not see any data, only declarations:

- `servers.json`: for each tool on the phone, the `tools` its MCP server
  lists (as `tools/list` returns them): `name`, `description`,
  `inputSchema` and `outputSchema`. Every one of them takes no arguments
  and returns `structuredContent` of the form `{ "records": [ … ] }`.
- `asks.json`: what is asked: for each id, an `instruction` (Catalan),
  today's date, and `resultSchema`, the JSON Schema of the result wanted.

On the phone each MCP tool is a table named as the tool, with one row per
record and one column per property of the record's schema. Dates are TEXT
"YYYY-MM-DD", booleans are 0/1, arrays are JSON arrays in TEXT (use
`json_each`), numbers are REAL or INTEGER.

Write `glue.json`: for each id, one SQLite SELECT that returns a single row
whose columns are exactly the properties of `resultSchema`, or `null`:

```json
{
  "0": "SELECT COALESCE(SUM(euros), 0) AS total FROM pagaments WHERE about(concepte, 'sopar') AND data BETWEEN '2026-11-01' AND '2026-11-30'",
  "1": null
}
```

- `null` when nothing on the phone holds what is asked (a question about
  the weather on a phone of expense and yoga tools).
- A result property that is an array: return it with `json_group_array(DISTINCT …)`.
- A boolean result property: return 0 or 1.
- You don't see the values. Compare texts with `about(column, 'word')`,
  a function the phone provides: true (1) when the column's text, or an
  item of its array, means or mentions the word, ignoring case, accents and
  word endings. Give the plainest single word ("sopar", "Marta"); one
  `about` per word. Use `=` on text only for values the schemas spell out.
- Different tools write the same person, place or thing differently
  ("Marta", "Marta Puig", "M. Puig", "la Marta"; "CAP Rambla" and "CAP
  Rambla de Ferran"). To join the records of two tools on who or what they
  are about, use `refers(a, b)`, another function the phone provides: 1
  when the two texts name the same one. Give it the fullest text each tool
  has (`nom || ' ' || cognoms` when a tool splits a name). Never join two
  tools' texts with `=` or `about`.
- Mind what the fields mean: a price per unit is not a total; a count of
  records is not a sum of a quantity.
- Work out dates yourself from today's date and write them as literals.
  Weeks run Monday to Sunday. Do not restrict to future or past dates
  unless the instruction says so.
- If the query would return a row of NULLs when no record fits, that is
  fine: the phone reads it as "nothing fits".

Read only the files in this folder; do not look anywhere else on the disk
(the measurement depends on it). Check the JSON parses with node (python is
not available). Reply with one line: how many queries and how many null.
