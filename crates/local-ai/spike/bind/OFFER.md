# Describing a tool's queries

You are the author of some small phone tools. `tools.json` in your folder
holds them: for each tool, its queries, each with what it says it returns
and a few sample records.

Read VOCABULARY.md (same folder). For every query of every tool, describe
its records in that vocabulary. Treat each tool on its own: its author
doesn't know which other tools exist or what anyone will ask.

Write `offers.json` in your folder:

```json
{
  "<query name>": {
    "kind": "…",
    "description": "…",
    "fields": { "<field name as in the records>": { "role": "…", "description": "…" } }
  }
}
```

Every field of the records must be described. Read only the files in your
folder; do not look anywhere else on the disk. When done, reply with one
line saying how many queries you described.
