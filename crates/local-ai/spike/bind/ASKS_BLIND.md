# Writing what a new tool would ask of a phone it has never seen

A person has a phone with some small tools on it. `listing.json` in this
folder says what each tool is for, in one sentence, and `today.txt` has
today's date. That is all you know: you have not seen their data, their
field names or how they write things, exactly like the author of a new
tool that gets installed on this phone.

Write `asks.json`: 40 things a new tool could want to know from the tools
already there, each with the shape of the result it wants:

```json
[ { "id": 0, "kind": "lookup", "instruction": "El telèfon de qui ha pagat l'última factura de la llum", "schema": { "type": "object", "properties": { "telefon": { "type": "string" } }, "required": ["telefon"] } } ]
```

Five asks of each kind:
- `single`: something one tool alone should know.
- `parts`: the result has two or three fields, each likely from a different tool.
- `arithmetic`: one number worked out from numbers in two different tools
  (a difference, a share, a sum across them).
- `same_kind`: needs the records of two tools that hold the same kind of
  thing, taken together (all money spent this month, wherever it is noted).
- `lookup`: something about a record in one tool that only another tool
  knows (the phone number of whoever has a task; the address of where a
  plan takes place).
- `chain`: three steps across at least two tools (the birthday of whoever
  paid most this month).
- `group`: a per-person or per-category total, then the largest or
  smallest, possibly across two tools.
- `none`: something no tool on this phone would hold, though it sounds as
  if one might.

Rules:
- Natural Catalan, in your own everyday words, as a person would say it.
  Use general words for kinds of things (menjar, transport, feines de
  casa, metge, material…), and for periods ("aquest mes", "la setmana
  passada", "des de principis d'any"). You cannot name particular records,
  people or places, because you do not know them; ask about "qui", "el
  proper", "l'últim", "el més car", kinds and periods instead.
- Precise enough to have one right answer if the data is there: say which
  period, whether it is a total or a count, future or past.
- Schema property types: number, integer, string (dates as "YYYY-MM-DD",
  times as "HH:MM"; say so in a `description`), boolean, or array of
  strings. Give every property a short `description` in Catalan saying
  what it is and its unit.

Read only listing.json and today.txt in this folder; do not look anywhere
else on the disk (the measurement depends on it). Check the file parses
with node (python is not available). Reply with one line: how many asks of
each kind.
