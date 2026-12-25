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
  "0": "SELECT COALESCE(SUM(p.euros), 0) AS total FROM pagaments p WHERE p.data BETWEEN '2026-11-01' AND '2026-11-30' AND fits(p._row, 'és el pagament d''un sopar')",
  "1": null
}
```

- `null` when nothing on the phone holds what is asked (a question about
  the weather on a phone of expense and yoga tools).
- A result property that is an array: return it with `json_group_array(DISTINCT …)`.
- A boolean result property: return 0 or 1.
- You don't see the values, but a small model on the phone does. Every
  table has one extra column, `_row`, holding the whole record as JSON.
  When a condition depends on what a record says (what it is about, which
  kind of thing it is, whom it concerns), write it as
  `fits(t._row, 'condition')`: the phone shows the model the whole record
  and your condition, and it answers 1 or 0. Write the condition in
  Catalan as one plain statement about the record that is either true or
  false, with everything from the instruction that the model needs to
  decide: `fits(d._row, 'és una despesa de menjar o beguda')`,
  `fits(a._row, 'és el sopar de Sant Jordi')`,
  `fits(c._row, 'l''ha comprat la Laia')`. One `fits` per condition; do not
  pack two conditions into one. Double any apostrophe inside the text.
- `fits` is slow and it can be wrong. Everything that can be decided
  exactly stays in SQL: dates, numbers, booleans, and text values the
  schemas spell out (use `=` for those). Put the exact conditions first
  in the WHERE and the `fits` last, so that it only judges the rows that
  are left. Never use `fits` to count, add or compare dates.
- Different tools write the same person, place or thing differently
  ("Marta", "Marta Puig", "M. Puig", "la Marta"; "CAP Rambla" and "CAP
  Rambla de Ferran"). To join the records of two tools on who or what they
  are about, use `refers(a, b)`, another function the phone provides: 1
  when the two texts name the same one. Give it the fullest text each tool
  has (`nom || ' ' || cognoms` when a tool splits a name). Never join two
  tools' texts with `=` or `fits`.
- Mind what the fields mean: a price per unit is not a total; a count of
  records is not a sum of a quantity.
- Work out dates yourself from today's date and write them as literals.
  Weeks run Monday to Sunday. Do not restrict to future or past dates
  unless the instruction says so.
- If the query would return a row of NULLs when no record fits, that is
  fine: the phone reads it as "nothing fits".

- One record is not always one thing. Before counting rows, read the
  record's description and its fields: when a field says how many (animals
  in a group, units bought, people signed up), "how many" is the sum of
  that field, not the number of rows.
- The same person, client or place is written differently from one record
  to the next, even inside one tool. Never GROUP BY, count DISTINCT or
  compare a name column as text. The phone provides `who(text)`: the same
  value for every way of writing the same one. Group with
  `GROUP BY who(e.client)`, count people with `COUNT(DISTINCT who(x))`, and
  when the result is a name, return `MAX(e.client)` of the group.
- When a record has several dates or several amounts, choose by what the
  instruction says happened (ordered, delivered, paid, issued, due). "Paid
  to", "spent" and "earned" mean money that has moved: leave out what is
  only planned or still owed, when a field says so.
- When part of an instruction names a kind of thing ("comandes de fruita",
  "feines de l'hort"), that part is a condition too: write it as a `fits`
  unless the tool, by its description, holds nothing else.
- Do not guess. If the instruction can be read in two ways that would
  give different answers with these tools, or it needs something the
  declarations do not let you tell (which of two fields is meant, a kind
  of record no tool says it holds), write
  `{ "unclear": "…one Catalan sentence saying what is missing…" }` in place
  of the query. Use `null` only when no tool holds the subject at all. A
  tool that holds expenses does not thereby hold a particular expense the
  instruction assumes (a rent, a salary): filter for it with `fits`, and
  the phone answers "nothing fits" by itself.

Read only the files in this folder; do not look anywhere else on the disk
(the measurement depends on it). Check the JSON parses with node (python is
not available). Reply with one line: how many queries, how many null and how many unclear.
