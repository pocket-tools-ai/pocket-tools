# Writing what tools on this phone would ask each other

`world.json` in this folder holds the tools on one phone and their data.
Imagine new tools being added to this phone, each written by an author who
does **not** know the other tools: it only says, in its own words, what it
wants, and the shape of the result. Write 40 such asks, with the answer.

Write two files.

`asks.json`:
```json
[ { "id": 0, "kind": "lookup", "instruction": "El telèfon de qui ha pagat l'última factura de la llum", "schema": { "type": "object", "properties": { "telefon": { "type": "string" } }, "required": ["telefon"] } } ]
```

`reference.json`: for each id, the SQLite SELECT that computes the answer
from the data (or `null` for kind `none`), and the query names it reads:
```json
{ "0": { "sql": "SELECT c.telefon FROM contactes c WHERE about(c.nom, (SELECT pagat_per FROM pagaments WHERE about(concepte,'llum') ORDER BY data DESC LIMIT 1))", "reads": ["pagaments", "contactes"] } }
```

Each query of world.json is a table named as the query, one column per
field. Dates are TEXT, booleans 0/1, lists are JSON arrays in TEXT.
`about(text, piece)` is available: 1 when the text (or an item of a list)
contains the piece ignoring case, accents and word endings. The SELECT
returns one row whose columns are exactly the schema's properties; a list
property with `json_group_array(DISTINCT …)`.

Five asks of each kind:
- `single`: needs one query.
- `parts`: the result has two or three fields, each from a different tool.
- `arithmetic`: one number worked out from numbers in two different tools
  (a difference, a share, a sum across them).
- `same_kind`: needs the records of two tools that hold the same kind of
  thing, taken together (all money spent this month, wherever it is noted).
- `lookup`: something about a record in one tool that only another tool
  knows (the phone number of whoever has a task; the address of where a
  plan takes place), where the two tools write the person or thing
  differently.
- `chain`: three steps across at least two tools (the birthday of whoever
  paid most this month).
- `group`: a per-person or per-category total, then the largest or
  smallest, possibly across two tools.
- `none`: something no tool on this phone holds, though it sounds as if
  one might. The answer is null.

Rules:
- Word each instruction as that asking tool's author would: natural
  Catalan, in the asker's own words, never copying field or query names,
  and precise enough that it has exactly one right answer (say "aquest
  mes", "encara per fer", "en total entre tots dos llocs" when it matters).
- Schema property types: number, integer, string (dates as "YYYY-MM-DD",
  say so in a `description`), boolean, or array of strings.
- Use today's date from world.json for "aquesta setmana" and the like
  (weeks run Monday to Sunday) and write literal dates in the SQL.
- Answers must be definite: avoid ties for "the most", avoid asks whose
  answer is an empty list or zero.
- Run every SELECT with node (`node:sqlite`, registering `about`) against
  tables built from world.json and fix those that fail or return nulls.

Check both files parse. Reply with one line: how many asks of each kind.
