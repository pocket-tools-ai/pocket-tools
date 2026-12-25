# Inventing the tools on one person's phone

Write `world.json` in this folder: the small tools one household has on a
phone, each built separately by a different author, with the data they
hold right now. Everything in Catalan.

```json
{
  "today": "2027-04-14",
  "tools": [
    { "name": "Comptes del pis",
      "queries": [
        { "name": "pagaments", "description": "Retorna els pagaments compartits del pis: concepte, import en euros, qui ha pagat i la data.",
          "records": [ { "concepte": "Llum", "euros": 64.2, "pagat_per": "Marta", "data": "2027-04-02" } ] } ] }
  ]
}
```

Requirements:
- 6 tools, 8 to 10 queries in all, 14 to 24 records per query. Query names
  are unique across the phone, lowercase with underscores, no accents.
  Records are flat: values are text, numbers, true/false, dates as
  "YYYY-MM-DD", times as "HH:MM", or lists of texts.
- Each tool is its own author's work: different naming habits, different
  field names for the same idea (`euros` / `import` / `preu_total`;
  `data` / `dia` / `quan`), different levels of detail.
- **The same kind of thing in two tools**: at least two pairs of queries
  from different tools that hold the same kind of record (for example
  money spent, in a shared-expenses tool and in a personal budget tool;
  dated plans in a calendar tool and in a club tool). Their records must
  not duplicate each other.
- **The same people across tools, named differently**: 5 to 7 people who
  each appear in at least three tools, written as each tool would
  ("Marta", "Marta Puig", "M. Puig", "la Marta"). One tool is a
  contacts-like tool holding, per person, things other tools lack (phone,
  birthday, address, relation).
- **Other shared things across tools**: places, projects or items that one
  tool references by name and another describes.
- At least one query with a per-unit price next to a quantity, one with a
  status that has three or more values, one with a true/false field, one
  with a list field.
- Dates spread from about six weeks before `today` to four weeks after.
- Realistic and specific, no placeholder names. Numbers with decimals
  where money is involved.

The theme of this phone is given to you with this task. Check the file
parses with node (python is not available). Reply with one line: tools,
queries, records in total.
