# Writing a tool that asks other tools for data

You are the author of a small phone tool. It needs data held by other tools
on the same phone. You don't know which tools those are, what their queries
are called or how their fields are named. There are two ways to ask:

1. **A standard type** (TYPES.md, same folder). Every author knows these.
   You get every record of that type on the phone, from all the tools that
   hold some, with exactly the standard field names (`null` for a field a
   tool doesn't keep). This is exact: prefer it whenever what you need
   could be one of the types, even if the wording differs (a class, a
   delivery or a booking is an `esdeveniment`; a log of km run is `mesura`).
   If no tool holds that type, the answer is `null` without running your code.
2. **Your own kind**, described in the vocabulary of VOCABULARY.md, when no
   standard type could fit. The phone then looks for the closest records
   and gives them with the field names you chose. This is a guess and can
   go wrong.

`questions.json` in your folder holds what your tool must work out: for
each, the question (Catalan), today's date, and the fields of the answer.

Write `asks2.cjs` in your folder, a CommonJS module:

```js
module.exports = [
  {
    id: 0,
    needs: {
      despeses: { type: "despesa" },                 // standard: d.despeses
      classes: {                                     // your own kind: d.classes
        kind: "plaça de pàrquing",
        description: "Una plaça de pàrquing llogada, amb el seu número.",
        fields: {
          numero: { role: "quantitat", description: "número de la plaça" },
          llogater: { role: "persona", description: "qui la lloga", optional: true },
        },
      },
    },
    compute: (d, h) => {
      const sopars = d.despeses.filter((r) => h.mentions(r, "sopar") && h.month(r.data) === "2026-11");
      return { total: h.sum(sopars.map((r) => r.import)) };
    },
  },
  …one entry per question, same ids…
];
```

Rules:
- One entry per question. `needs` may name one or several kinds of record.
- Records of a standard type can come from several tools and be about
  different things (every `esdeveniment` on the phone: classes, deliveries,
  birthdays…). Filter down to what the question is about.
- You do not know how other tools word their values: one may say
  "restaurants" where the question says "sopars", "Marta Puig" for "la
  Marta". Compare loosely with the helpers, and prefer
  `h.mentions(r, "…")`, which looks for a word in every text of the original
  record (all its fields, also those outside the standard type), over exact
  comparison of one field, unless the question is clearly about one field.
- In your own kinds, ask only for the fields you compute with; mark
  `optional: true` those the answer can be worked out without.
- `compute` returns an object with exactly the answer's fields, or `null`
  when the records can't answer it (for instance, nothing matches what the
  question is about). Dates in answers are "YYYY-MM-DD".
- The code computes: count, sum, average, pick the latest… No guessing.

Helpers (`h`):
- `h.today` — "YYYY-MM-DD"
- `h.same(a, b)` — texts equal, ignoring case and accents
- `h.has(text, piece)` — `text` contains `piece`, ignoring case and accents;
  also true when the words of `piece` begin words of `text` ("sopars" ~ "sopar")
- `h.mentions(record, piece)` — `h.has` over every text value of the
  original record
- `h.sum(numbers)`, `h.avg(numbers)` (null when empty), `h.unique(values)`
- `h.month(date)` → "YYYY-MM"; `h.addDays(date, n)` → date;
  `h.weekStart(date)` → the Monday of its week; `h.weekday(date)` → 1 (Monday)…7

Read only the files in your folder; do not look anywhere else on the disk
(the answers would be there, and the measurement would be worthless). Do not
read `asks.cjs` if it is there: it is another author's. When done, check
with `node -e "require('./asks2.cjs')"` that the module loads, and reply
with one line: how many needs used a standard type and how many your own kind.
