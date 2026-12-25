# Answering asks by reading the data

`world.json` in this folder holds the tools on a phone and all their data;
`asks.json` holds asks written by someone who never saw that data
(instruction, result schema). Work out the right answer to each, as a
careful person would who can read every record. Do not open any file in
this folder other than world.json and asks.json, and nothing elsewhere on
the disk. Do not use subagents.

Write `OUT.json` (the file name you are given with this task):

```json
{ "0": { "answer": { "telefon": "+34 666 214 908" }, "rows": { "despeses_pis": [3], "persones": [0] }, "note": "" },
  "1": { "answer": null, "rows": {}, "note": "cap eina guarda el temps que fa" } }
```

- `answer`: an object with exactly the schema's properties, or `null` when
  no tool on the phone holds what is asked, or when the data cannot settle
  it (say which in `note`).
- `rows`: for each query you used, the zero-based positions of the records
  the answer depends on, as you judged them by reading (which expenses
  count as food, which appointment is "the next one"). Judge by meaning,
  not by matching words: a supermarket purchase is food even if the word
  "menjar" appears nowhere; "M. Puig" and "Marta Puig i Soler" are the
  same person when nothing says otherwise.
- Use `today` from world.json; weeks run Monday to Sunday; "aquest mes" is
  the calendar month of today. Do not restrict to past or future unless
  the instruction says so.
- Do the arithmetic with node, not in your head: write the row positions
  you chose into a small script that reads world.json and computes sums,
  counts and dates from those rows. Round money to cents.
- Lists: each item once, as the data writes it.
- If an instruction can honestly be read two ways that give different
  answers, pick the most natural reading and say so in `note` starting
  with "AMBIGU:".

Check the file parses with node (python is not available). Reply with one
line: how many answered, how many null, how many marked AMBIGU.
