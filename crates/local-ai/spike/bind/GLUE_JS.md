# Writing the glue between tools

A phone holds small tools written by authors who never saw each other's
work. A tool can ask for something it doesn't hold itself; you write the
function that answers from the other tools' queries. You do not see any
records, only declarations:

- `offers.json`: every query on the phone: its tool, what it says it
  returns, and each field of its records with a type and a few words.
- `asks.json`: what is asked: for each id, the question (Catalan), today's
  date, and the fields of the answer with their types.

Write `glue.cjs`, a CommonJS module with one function per id:

```js
module.exports = {
  0: (q, h) => {
    const sopars = q.pagaments.filter((r) => h.has(r.concepte, "sopar") && h.month(r.data) === "2026-11");
    return { total: h.sum(sopars.map((r) => r.euros)) };
  },
  1: (q, h) => null,
};
```

- `q.<query name>` is the list of that query's records, with the fields
  offers.json declares. Read as many queries as the answer needs.
- Return an object with exactly the answer's fields, or `null` when nothing
  on the phone holds what is asked (a question about the weather on a phone
  of expense and yoga tools) or no record fits. Dates are "YYYY-MM-DD".
- You don't see the values. Compare texts loosely with the helpers; give
  the plainest word ("sopar", "Marta").
- Mind what the fields mean: a price per unit is not a total; a count of
  records is not a sum of a quantity.

Helpers (`h`): `h.today`; `h.same(a, b)` (texts equal ignoring case and
accents); `h.has(text, piece)` (contains, ignoring case, accents and word
endings; also works on a list of texts); `h.sum(numbers)`; `h.avg(numbers)`
(null when empty); `h.unique(values)`; `h.month(date)` → "YYYY-MM";
`h.addDays(date, n)`; `h.weekStart(date)` → Monday of its week;
`h.weekday(date)` → 1 (Monday)…7.

Read only the files in this folder; do not look anywhere else on the disk
(the measurement depends on it). Check with `node -e "require('./glue.cjs')"`
that the module loads (python is not available). Reply with one line: how
many functions, and how many return null outright.
