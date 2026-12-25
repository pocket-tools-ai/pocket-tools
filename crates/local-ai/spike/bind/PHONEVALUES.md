# What a tool might ask about, against this phone's real values

`world.json` in this folder holds the tools on one phone and their data.
Other tools ask these for records "about" something, in a plain Catalan
word or two, without knowing how values are written here. The phone must
decide which stored values are about what was asked.

Write `about.json`: 45 entries. Each picks one text field of one query
(a concept, category, title, name, place, status, or a list field) and
something a tool might ask about it:

```json
[ { "query": "despeses_pis", "field": "concepte", "asked": "sopar",
    "kind": "broader",
    "yes": ["Sopar a Can Roca", "Àpat de comiat"], 
    "arguable": ["Restaurant La Riera"] } ]
```

- `asked`: one or two plain words, as an outsider would say it — not copied
  from the values. Mix: the same word inflected, a synonym the data never
  uses, a broader word for several values ("menjar", "subministraments",
  "esport"), a narrower one, a person or place said differently from how
  this tool writes it (first name only, nickname, full name, initials).
- `yes`: **every** distinct value of that field, copied exactly, that is
  about what was asked — including values that are a broader category
  containing it (asked "sopar", stored "Àpats") and specific cases of it.
  Not siblings: asked "sopar" does not include "Dinar de feina".
- `arguable`: values a reasonable person could count either way. Keep
  this short.
- Every other distinct value of the field is a "no".
- `kind`: one of `inflection`, `synonym`, `broader`, `narrower`, `name`.
  Nine entries of each.
- Choose fields with at least six distinct values, and asks where `yes`
  is neither empty nor most of the field. Spread the entries over many
  queries and fields.

Check the file parses with node (python is not available) and that every
value in `yes` and `arguable` exists in that field of world.json. Reply
with one line: entries per kind.
