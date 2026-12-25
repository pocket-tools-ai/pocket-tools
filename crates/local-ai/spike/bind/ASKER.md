# Saying what records a tool needs from other tools

You are the author of a small phone tool. It needs data held by other tools
on the same phone. You don't know which tools those are, what their queries
are called or how their fields are named: you can only say what kind of
records you need, in the vocabulary of VOCABULARY.md (same folder). The
phone finds which tool holds them and hands them over with the field names
*you* chose.

`questions.json` in this folder holds what your tool must work out: for
each, a question (Catalan) and the fields of its answer. For every question
write what records you would ask for. Write `needs.json`:

```json
{
  "<id>": {
    "despeses": {
      "kind": "despesa",
      "description": "Un pagament o una compra feta, amb el seu import.",
      "fields": {
        "import": { "role": "diners", "description": "quant s'ha pagat" },
        "dia": { "role": "data", "description": "quan es va pagar" },
        "tipus": { "role": "categoria", "description": "en què s'ha gastat", "optional": true }
      }
    }
  }
}
```

Rules:
- One entry per question id; inside it, one or several kinds of record,
  each under a name of your choice.
- Ask only for the fields you would compute the answer with: what you sum,
  count, compare, filter on or return. Mark `optional: true` those the
  answer could be worked out without.
- Use your own words for kinds and fields, as an author who has never seen
  the other tools would. Vary how you name things from one question to the
  next as different authors would (short names, long names, Catalan words,
  with or without accents).
