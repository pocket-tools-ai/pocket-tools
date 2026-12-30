# A tool's translations

A tool can have its texts in several languages, and each person reads it in
theirs.

**Built so far:** the files, their checks and choosing the language
(`crates/tool`, `translations`). The page, the notifications, the dialogs, the
launcher and the tool editor don't use them yet.

## The languages

- The **original language** is the one the tool was made in: `language` in
  `manifest.json`. What the manifest and the functions' definitions say is in it.
- A **translation** is all of a tool's texts in one other language.
- The **language for a person** is the first of those they prefer that the tool
  has, whatever the region (`pt-BR` serves who reads `pt-PT`), or else the
  original (`Manifest::language_for`). Everything of a tool is shown in that
  one, its dates and numbers too, so that no screen has two.

A tool whose manifest has no `language` can't be translated: its texts are in
its code.

## Where each text is

```json
// manifest.json
{
	"name": "Cançoner",
	"icon": "icon.svg",
	"language": "ca",
	"httpRequestDomains": { "lrclib.net": "trobar la lletra de les cançons" },
	"translations": {
		"en": {
			"name": "Songbook",
			"httpRequestPurposes": { "lrclib.net": "find the lyrics of the songs" }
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
	"functionTitles": { "songs": "See the songs" }
}
```

- **What the manifest says is translated in the manifest**, which is all that is
  read of a tool to list it.
- **The messages**, what the page and the notifications say, are in
  `translations/<language>.json`, the original's too. `{name}` stands for a
  value. One that depends on a `count` has a text for each plural form of its
  language, by the names of Unicode's CLDR, and always `other`.
- **The titles of functions**, its own and those it calls, are apart from their
  definitions: two tools meet only on a definition that is word for word the
  same, so that one stays as it is in every language.

Every language has all the texts of the original and no others, with the same
placeholders. Anything else is a problem that `check` reports. Whether a text
still says what the original does, nobody checks.

## Renaming

The person renames a tool in one language. Its translated names were of the old
name, so they go (`Manifest::renamed`) and everyone reads the new one, until
somebody translates it. That is why a translation may have no `name`.

## What is never translated

- **The rules.** `translations/` is outside `rules/`: another language leaves
  the tool's rules, and so its data, as they were.
- **What people write.** An operation keeps what was typed, and should keep no
  text of the tool's own: whoever reads it may read another language.
