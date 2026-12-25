# Describing what a tool's queries return, as JSON Schema

You are the author of some small phone tools. `tools.json` in this folder
holds them: for each tool, its queries, each with what it says it returns
and a few sample records. Treat each tool on its own: its author doesn't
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

Read only the files in this folder; do not look anywhere else on the disk.
Check the JSON parses with node (python is not available). Reply with one
line: how many queries.
