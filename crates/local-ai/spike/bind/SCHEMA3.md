# Describing what a tool's queries return, as JSON Schema

You are the author of some small phone tools. `tools.json` in this folder
holds them: for each tool, its queries, each with what it says it returns
and the records it holds today. You built these tools and you know how
they are really used: read every record before describing it, so that
your description covers the habits a few samples would hide (a record
that stands for a whole flock with the number written in a note, a name
with the business in brackets, a total that already includes a tip). Treat each tool on its own: its author doesn't
know which other tools exist or what anyone will ask.

For every query write the JSON Schema (draft 2020-12, nothing custom) of
**one record** it returns. Write `schemas.json`:

```json
{
  "<query name>": {
    "title": "…short Catalan name for one record…",
    "description": "…one or two Catalan sentences: what one record is, including any state all records of this query share (\"una tasca que encara no s'ha fet\")…",
    "type": "object",
    "properties": {
      "<field name as in the records>": { "type": "number", "description": "preu per unitat, en euros" },
      "<another>": { "type": "string", "format": "date", "description": "dia d'entrega" }
    },
    "required": ["…"]
  }
}
```

- Every field of the records appears, with its JSON type, a standard
  `format` where one applies (`date`, `time`, `date-time`), and a
  `description` that says what the value means: for numbers, the unit and
  whether it is a total, a count or a per-unit value ("preu per unitat",
  "import total pagat", "minuts que ha durat"); for booleans, what true
  means; for arrays, what the items are.
- Use `enum` only for a field whose values are fixed by the tool itself
  (a status the tool defines), never for things the person types (names,
  categories they invent).
- Do not copy record values into descriptions.

Someone who will never see a single record has to combine your tool with
others from these descriptions alone, so say what they could not guess:

- In the record's `description`, say what **one record** stands for: one
  thing, or several at once (a group of animals, a line with a quantity, a
  shift covering several people). If it is several, name the field that
  says how many. Say too what the tool does *not* hold that one might
  expect from its name.
- For every date or time: which event it marks (ordered, delivered, paid,
  due, done), and whether it can be in the future.
- For every amount: what it is money *for*, whether it has been paid or is
  only planned or owed (and which field says so), per unit or total, with
  or without VAT.
- For every text a person types: how it is typically written (a full name,
  a first name, initials; a product with its weight; a free note) and
  whether several things can be packed into one text. Add `examples`: two
  or three values you invent in the same style. Never copy them from the
  sample records.
- For a status or kind field the tool defines: list the values with
  `enum` and say in the description what each one means.
- For a field that names something another tool might also hold (a person,
  a client, a supplier, a place, a project): say so, and say which of the
  record's people it is when there are several (who paid, who it is for,
  who is the contact).

Read only the files in this folder; do not look anywhere else on the disk.
Check the JSON parses with node (python is not available). Reply with one
line: how many queries.
