# Revising views after the phone tried them

Read BIND3.md and LANGUAGE.md first (same folder): they say what a view is.

`previous.json` holds the views written earlier for the needs in
`needs.json` over the offers in `offers.json`. The phone tried them and
wrote `report.json`: for some ids and record names, what it found. The
report never shows data, only:

- a field whose real values are not of the type the need declares;
- how many records a source's `where` kept (0 usually means the wording
  doesn't match the real values, or that the condition was not needed);
- for a `null` view, which queries have fields of all the types the need
  asks for. This is only a hint that a view may exist: most of these
  queries are about something else entirely. Change `null` to a view only
  if, reading the need again, one of them really holds what the need
  describes. A need about the weather stays `null` on a phone of yoga tools.

Write `views.json`: all the views again, in the same format, changed where
the report shows a problem and left as they were otherwise.

Read only the files in this folder. Check the JSON parses with node (python
is not available). Reply with one line: how many views you changed.
