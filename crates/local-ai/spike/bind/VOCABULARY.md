# Shared vocabulary

Tools on a phone are written by different authors who never see each other's
tools. So that one tool can use another's data, both describe records the
same way: a **kind** of record and its **fields**, each field with a **role**.

A kind is described by:
- `kind`: a short Catalan noun phrase, singular, the most ordinary name for
  one record ("despesa", "tasca de casa", "llibre llegit", "cita mèdica").
- `description`: one Catalan sentence saying what one record is, including
  any state all records share ("una tasca que encara no s'ha fet").

A field is described by:
- `role`: exactly one of
  - `diners`: an amount of money
  - `quantitat`: any other number (km, units, minutes, pages, a score…)
  - `data`: a day, YYYY-MM-DD
  - `hora`: a time of day
  - `persona`: who (a person's name)
  - `lloc`: where
  - `nom`: what the record is called: its title, the thing itself
  - `categoria`: one of a few repeated values that group records (type, status, genre…)
  - `si_no`: true/false
  - `text`: free text (a note, a comment, a description)
  - `llista`: a list of values
- `description`: a few Catalan words saying what it means in this record
  ("qui ha pagat", "data d'entrega", "cert si ja està fet", "preu en euros").
