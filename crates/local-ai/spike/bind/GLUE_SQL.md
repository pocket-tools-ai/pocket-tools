# Writing the glue between tools, in SQL

A phone holds small tools written by authors who never saw each other's
work. A tool can ask for something it doesn't hold itself; you write the
SQLite query that answers from the other tools' queries. You do not see
any records, only declarations:

- `offers.json`: every query on the phone: its tool, what it says it
  returns, and each field of its records with a type and a few words.
- `asks.json`: what is asked: for each id, the question (Catalan), today's
  date, and the fields of the answer with their types.

Each query on the phone is a table named as the query, with one column per
declared field. Dates are TEXT "YYYY-MM-DD", flags are 0/1, lists are JSON
arrays in TEXT (use `json_each`), numbers are REAL or INTEGER.

Write `glue.json`: for each id, one SQLite SELECT that returns a single row
whose columns are exactly the answer's fields, or `null`:

```json
{
  "0": "SELECT COALESCE(SUM(euros), 0) AS total FROM pagaments WHERE about(concepte, 'sopar') AND data BETWEEN '2026-11-01' AND '2026-11-30'",
  "1": null
}
```

- `null` when nothing on the phone holds what is asked (a question about
  the weather on a phone of expense and yoga tools).
- An answer field that is a list: return it with `json_group_array(DISTINCT …)`.
- A flag in the answer: return 0 or 1.
- You don't see the values. Compare texts with `about(column, 'word')`,
  a function the phone provides: true (1) when the column's text, or an
  item of its list, means or mentions the word, ignoring case, accents and
  word endings. Give the plainest word ("sopar", "Marta"). Use `=` on text
  only for values the declarations spell out.
- Mind what the fields mean: a price per unit is not a total; a count of
  records is not a sum of a quantity.
- Work out dates yourself from today's date and write them as literals.
  Weeks run Monday to Sunday.
- If the query would return a row of NULLs when no record fits, that is
  fine: the phone reads it as "nothing fits".

Read only the files in this folder; do not look anywhere else on the disk
(the measurement depends on it). Check the JSON parses with node (python is
not available). Reply with one line: how many queries and how many null.
