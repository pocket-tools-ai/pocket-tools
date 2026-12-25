# Answering asks independently

`world.json` holds the tools on a phone and their data; `asks.json` holds
40 asks (instruction, result schema). Do **not** open `reference.json`.

For each ask write the SQLite SELECT that computes its answer from the
data, or `null` when no tool on the phone holds what is asked. Same
conventions as a tool author would have: each query is a table named as the
query, one column per field; dates are TEXT, booleans 0/1, lists are JSON
arrays in TEXT; `about(text, piece)` is 1 when the text (or an item of a
list) contains the piece ignoring case, accents and word endings. One row,
columns exactly the schema's properties; list properties with
`json_group_array(DISTINCT …)`. Use today's date from world.json; weeks run
Monday to Sunday.

Run each with node (`node:sqlite`, registering `about`) against tables
built from world.json, look at the result and at the data, and make sure
it is what the instruction asks. Write `second.json`: `{ "<id>": "SELECT …" | null }`.

Reply with one line: how many answered and how many null.
