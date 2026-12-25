# Writing a tool that asks other tools for data

You are the author of a small phone tool. It needs data held by other tools
on the same phone. You don't know which tools those are, what their queries
are called or how their fields are named: you can only say what kind of
records you need, in the shared vocabulary of VOCABULARY.md (same folder).
The phone finds which tool holds them and hands you the records with the
field names *you* chose. Your code then computes the answer.

`questions.json` in your folder holds the things your tool must work out:
for each, the question (Catalan), today's date, and the fields of the
answer with their types.

Write `asks.cjs` in your folder, a CommonJS module:

```js
module.exports = [
  {
    id: 0,
    needs: {
      despeses: {                       // any name you like: you get d.despeses
        kind: "despesa",
        description: "Un pagament o una compra feta, amb el seu import.",
        fields: {
          import: { role: "diners", description: "quant s'ha pagat" },
          dia: { role: "data", description: "quan es va pagar" },
          tipus: { role: "categoria", description: "en què s'ha gastat", optional: true },
        },
      },
    },
    compute: (d, h) => {
      const sopars = d.despeses.filter((r) => h.mentions(r, "sopar") && h.month(r.dia) === "2026-11");
      return { total: h.sum(sopars.map((r) => r.import)) };
    },
  },
  …one entry per question, same ids…
];
```

Rules:
- One entry per question. `needs` may name one or several kinds of record.
- Ask only for the fields you compute with. A field the answer can't be
  worked out without is required; mark others `optional: true` (they come
  as `null` when the other tool has nothing like them).
- You do not know how the other tool words its values: it may say
  "restaurants" where the question says "sopars", "Marta Puig" for "la
  Marta", or keep the dress and its owner in fields you didn't expect. So
  compare loosely, with the helpers, and prefer `h.mentions(r, "…")`, which
  looks for a word in every text the original record holds, over exact
  comparison of one field, unless the question is clearly about one field.
- `compute` returns an object with exactly the answer's fields, or `null`
  when the records can't answer it. Dates in answers are "YYYY-MM-DD".
- The code computes: count, sum, average, pick the latest… No guessing of
  values.

Helpers (`h`):
- `h.today` — "YYYY-MM-DD"
- `h.same(a, b)` — texts equal, ignoring case and accents
- `h.has(text, piece)` — `text` contains `piece`, ignoring case and accents;
  also true when a word of `text` starts with the first 4+ letters of `piece`
  ("sopars" ~ "sopar")
- `h.mentions(record, piece)` — `h.has` over every text value of the
  original record (all its fields, not only the ones you asked for)
- `h.sum(numbers)`, `h.avg(numbers)` (null when empty), `h.unique(values)`
- `h.month(date)` → "YYYY-MM"; `h.addDays(date, n)` → date;
  `h.weekStart(date)` → the Monday of its week; `h.weekday(date)` → 1 (Monday)…7

Read only the files in your folder; do not look anywhere else on the disk
(the answers would be there, and the measurement would be worthless). When
done, check with `node -e "require('./asks.cjs')"` that the module loads,
and reply with one line saying how many entries you wrote.
