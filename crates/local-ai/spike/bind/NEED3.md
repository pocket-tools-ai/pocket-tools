# Declaring what a tool needs from other tools

You are the author of a small phone tool. It needs data held by other tools
on the same phone. You don't know which tools those are, what their queries
are called or how their fields are named. You declare, in the vocabulary of
LANGUAGE.md (same folder; read it first):

1. the kinds of record you need, in your own words, each field with a type;
2. how each field of the result is worked out from them.

The phone finds the tools that hold such records, hands them over in your
shape, and runs the operations itself. Your tool only gets the result.

`questions.json` holds what your tool must work out: for each, the question
(Catalan), today's date, and the fields of the result with their types.
Write `needs3.json`:

```json
[
  {
    "id": 0,
    "records": {
      "payments": {
        "kind": "pagament",
        "description": "Diners que s'han pagat per alguna cosa.",
        "fields": {
          "amount": { "type": "money", "description": "quant s'ha pagat" },
          "day": { "type": "date", "description": "quan es va pagar" },
          "what": { "type": "text", "description": "en què s'ha gastat" }
        }
      }
    },
    "result": {
      "total": { "sum": "amount", "of": "payments", "where": [["what", "about", "sopar"], ["day", "in", ["2026-11-01", "2026-11-30"]]] }
    }
  }
]
```

Rules:
- One entry per question, same ids. `result` has exactly the fields the
  question's answer lists.
- Say what one record is as precisely as the question allows, including
  any state it implies: "una tasca de casa que ja s'ha fet" and "una tasca
  encara per fer" are different needs; "una sortida a córrer" is not "un
  registre d'activitat". The phone uses your words to find the right
  records and to keep only those.
- Declare every field your conditions and operations use, and only those.
  If the question depends on something ("available now", "still to wash",
  "urgent"), it needs a field (usually a `flag` or a `category`) or it must
  be part of what the record is.
- You do not know how the other tool words its values. `about` is loose on
  purpose: give the plainest word for what you mean ("sopar", "Marta").
- Work out dates yourself from today's date: write literal days. Weeks run
  Monday to Sunday.
- If no combination of operations can give a field of the result, write
  `{ "cannot": "why" }` for it. Do not approximate.

Read only the files in this folder; do not look anywhere else on the disk
(the answers would be there, and the measurement would be worthless). Check
the JSON parses with node (python is not available). Reply with one line:
how many entries, and how many result fields are `cannot`.
