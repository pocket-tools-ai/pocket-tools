# A tool's translations

A tool can have its texts in several languages, and each person reads it in
theirs.

## The languages

- The **original language** is the one the tool was made in: `language` in
  `manifest.json`. What the manifest and the definitions of its queries and mutations say is in it.
- A **translation** is all of a tool's texts in one other language.
- The **language for a person** is the first of those they prefer that the tool
  has, whatever the region (`pt-BR` serves who reads `pt-PT`), or else the
  original (`Manifest::language_for`, the one place that chooses). Everything of
  a tool is shown in that one, its dates and numbers too, so that no screen has
  two.

A tool whose manifest has no `language` can't be translated: its texts are in
its code.

## Where each text is

```json
// manifest.json
{
	"name": "Cançoner",
	"icon": "icon.svg",
	"language": "ca",
	"externalDomains": { "lrclib.net": "trobar la lletra de les cançons" },
	"translations": {
		"en": {
			"name": "Songbook",
			"externalDomainPurposes": { "lrclib.net": "find the lyrics of the songs" }
		}
	}
}
```

```json
// translations/en.json
{
	"messages": {
		"add_song": "Add a song",
		"added_by": "Added by {name}",
		"songs": { "one": "{count} song", "other": "{count} songs" }
	},
	"definitionTitles": { "songs": "See the songs" }
}
```

- **What the manifest says is translated in the manifest**, which is all that is
  read of a tool to list it.
- **The messages**, what the page and the notifications say, are in
  `translations/<language>.json`, the original's too. `{name}` stands for a
  value. One that depends on a `count` has a text for each plural form of its
  language, by the names of Unicode's CLDR, and always `other`.
- **The titles of definitions**, its own and those of what it calls, are apart
  from them: two tools meet only on a definition that is word for word the
  same, so that one stays as it is in every language. One copied from a tool in
  another language has its title here in the original language too.

Every language has all the texts of the original and no others, with the same
placeholders. Anything else is a problem that `check` reports, as is code that
asks for a message there is not. Whether a text still says what the original
does, nobody checks.

## Who says what the person reads

- **A tool's page.** Whoever frames it, the app or the web viewer, puts the
  languages of the browser in its address (`?languages=ca-ES,en`).
  `crates/tool-frame` puts `__texts.js` before any code of the page, with the
  messages in the language for them, and `toolkit/api.js` gives them as
  `translate`, `language` and the name in `manifest()`. So they are there from
  the first line of the tool's code.
- **Everything else** of a tool: its name in the launcher, what a permission is
  for, its notifications, what its queries and mutations answer. The runtime keeps the
  person's languages (`ToolsRuntime::set_preferred_languages`), and gives all of
  it in the language for them already. The launcher's page says which they are as
  it opens; until then, as when a push wakes a closed app, they are the
  system's.
- **A notification, a query or a mutation** has `ctx.translate` and `ctx.language`. A
  rule has neither: its verdict has to be everyone's.

## In the tool editor

A tool has one language until the person asks for another: each one makes every
later edit longer. The example tools are in several, and one started from them is
left with the person's alone (`one_language.rs`). From the second on, each edit
keeps them all.

## Renaming

The person renames a tool in one language. Its translated names were of the old
name, so they go (`Manifest::renamed`) and everyone reads the new one, until
somebody translates it. That is why a translation may have no `name`.

## What is never translated

- **The rules.** `translations/` is outside `rules/`: another language leaves
  the tool's rules, and so its data, as they were.
- **What people write.** An operation keeps what was typed, and should keep no
  text of the tool's own: whoever reads it may read another language.
