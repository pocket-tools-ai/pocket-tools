# Tool versions

A tool keeps being the same tool, with the same data, while its author changes
how it looks and what its rules are. Anyone who has it can edit it, and the
edit goes back to the author. Or they clone it, and the clone is theirs.

## What a tool is

A tool is named after its **origin**: a small file, `origin.json`, that the
app writes when the tool is made and that every version's bundle carries
byte for byte from then on.

```json
{ "author": "<device public key, 64 hex>", "nonce": "<32 hex>", "rules": "<hash of the rules files it began with>" }
```

- **The tool's network is the hash of that file.** Any version's bundle is
  enough to work it out, the same way.
- `author` is the device that made the tool. Only the author publishes its
  versions.
- `nonce` tells apart two tools the same author makes with the same rules.
- `rules` is what the tool began with. The first version must have those
  rules, so a tool's network can only begin one way. A bundle must still
  hold them, as today's or under `history/`.
- A clone's origin also says `"clonedFrom": "<the original's network>"`. It
  is only a pointer back: nobody checks it.
- `manifest.json` is free to change: name and icon belong to each version.
- A bundle without an origin is nobody's yet: it compiles and can be tried
  out, and becomes somebody's when installed.
- Somebody who puts another author in the origin has made another file, so
  another tool in a network of its own. Nobody can pass a bundle off as a
  version of someone else's tool.

## Versions

Every tool's network has one topic the tool doesn't declare, `$versions`
(no topic type of a tool can have that name). Its rules are the app's own, the
same for every tool:

- Only the author writes there.
- The only operation is `version`: `{ "bundle": <hash of the zip>, "rules": <hash of the files under topics/> }`.

The author's device writes the first one when the tool is made. **The first
version must have the rules the origin names**; every device checks it and
refuses any other, with whatever comes after it.

## Operations

Every operation says which rules it was written under: its envelope carries
`rules`, the hash of the rules files of the bundle its author's device ran.

A device judges a received operation in this order:

1. **Find its rules.** The author must have published a version with those
   rules, and this device's bundle must carry them: as today's `topics/`, or
   as an earlier set in `history/<rules hash>/topics/`.
   - No version with them has arrived, or they aren't in this device's
     bundle (the operation is newer than the bundle): it waits.
   - It names no rules: rejected.
2. Dependencies, as before.
3. **It can't build on what later rules accepted.** Neither what it depends
   on nor its author's previous operation may have been written after more
   rule changes than itself. Otherwise anybody could get around tightened
   rules by writing under the old ones.
4. Schema and `validate.js`, **of the rules it was written under**.

So new rules are never applied to what was written before them, and a device
that hasn't got the newest version keeps writing operations everybody accepts.

A device writes under its bundle's rules. Until a version with them has
arrived, it can't write.

**Rules never come back once replaced.** Each set of rules has one place in
the tool's past, which is how the rules an operation names also say when it
was written. A version that returns to rules the tool had before is refused
by every device, and a bundle whose `history/` holds its own rules doesn't
compile. Undoing a rule change takes rules that differ in something.

## Earlier rules travel in the bundle

```
manifest.json                        name and icon, free to change
origin.json                          the tool's origin, never changes
index.html
topics/<type>/...                    today's rules
history/<rules hash>/topics/<type>/...   each earlier set of rules
```

- The app fills `history/` when the author publishes a version; nobody
  writing a tool's code ever touches it.
- A folder under `history/` must hash to its name, or the bundle doesn't
  compile.
- A version can add and remove topic types. It can't turn a public one
  private or the other way round.

## What a tool sees

- `op.rules` on every operation: the hash of the rules it was accepted under.
  These are the folder names in the tool's own `history/`, so its code can
  tell data written under earlier rules from today's, and do with it whatever
  it wants.
- There is no version number, no upgrade step, and nothing rewrites data.
- An older bundle is never shown operations written after a rule change it
  doesn't have: it can't judge them, so they are not there for it.

## Installing

The link is the hash of the bundle in the mailbox, as before.

1. Fetch the bundle and compile it.
2. Join its network and sync `$versions`.
3. Install only if a version from the author the origin names pins exactly
   this bundle. Otherwise it is refused: anybody can put any look around
   someone's origin, and only the author can publish the version that makes
   it theirs.

Looking at a tool and not installing it leaves nothing behind.

## Updates

While a tool is open (or a push woke the device), its `$versions` topic is
watched. When the author's newest version isn't the bundle the device has:

1. Fetch the bundle that version names.
2. Check it: same origin, its rules are the ones the version states, and it carries every set of rules there has been before
   it.
3. Swap it in the next time the tool opens. If it is open now, the person is
   offered to reload.

A version that fails the check is refused and remembered; the device stays on
what it has, and takes the next sound one.

## Editing

Long-press a tool in the launcher → **Edit**, and pick the whole edited
`.tool` file a coding agent handed back. There is no agent inside the app
yet.

- **The author's edit** is published as the tool's newest version. Everyone
  who has the tool moves to it.
- **Anyone else's edit** goes to the author as a change request, with a
  sentence saying what changed.
  - If it only changes the look (same rules), it also runs on their own
    device straight away, on the same data. It stays until the author's next
    version arrives, which replaces it. What they share is still the author's
    version: an edit of one's own is not something anyone can install.
  - If it changes the rules everyone shares, they stay on the version they
    have until the author accepts it.
- An edit of a tool that is open waits for it to close; the person is offered
  to reload, as with any newer version.
- The app puts the tool's origin and `history/` into every edit, whatever the
  edited files said.

### Change requests

They live in `$versions`, next to the versions:

- `change-request`, from anyone but the author:
  `{ "bundle": <hash of the edited zip>, "rules": <hash of its rules files>, "basedOn": <hash of the version it was made on>, "summary": <up to 500 characters> }`.
  It must build on the version it names. The edited zip goes to the mailbox
  for the author to fetch.
- A `version` may say `"accepts": <hash of a change request>`. It must build
  on that request. A request is open until a version accepts it.
- The author publishes versions and doesn't ask; nobody else publishes
  versions.

The author sees open requests in the launcher's menu and accepts one, which
publishes it as the newest version. Before that the app fetches the zip and
checks it is the one the request names, with the rules it names.

**A request made on the newest version can always be accepted. One made on an
older version only if the rules haven't changed since**: otherwise accepting
it would quietly undo those rule changes. An older request that only differs
in look can be accepted, and the author is told it replaces whatever changed
since.

Requests reach the author while the tool's network runs: while the tool is
open, or its menu is.

## Cloning

Long-press a tool in the launcher → **Clone**, and give it a name.

- The clone is made from the version this device runs, whatever that is: the
  author's, this person's own edit of its look, or the one kept after an
  update was refused.
- It gets a new origin: this device as its author, a new nonce, the rules it
  has now as the ones it begins with, and `clonedFrom`. So it is a tool of
  its own, in a network of its own, with its own versions. It carries none of
  the original's `history/`.
- Nothing goes back to the original, and there are no change requests from a
  clone to the tool it came from.
- **Its data starts empty.** What the original had on this device when it was
  cloned, in its public topics, is offered to the clone through
  `carriedOver()` in the toolkit: `[{ topic: { type, key }, op }]`, oldest
  first, at most 20,000. The clone's own code writes again whatever it wants
  of it, signed by this person and judged by the clone's rules. What was
  written in private topics is not offered.
- It is not shared until this person shares it.

## Left out on purpose

- **Previewing a change request.** The author accepts on the summary alone,
  which a stranger wrote. Until there is a preview, the app says so and tells
  the author to accept only from people they trust.
- **Declining a change request**, and any limit on how many strangers can
  send to a tool anyone can install.
- **Keeping the newest bundle fetchable.** The mailbox keeps a blob for about
  a week. Somebody who installs or updates later than that, with the author
  offline, can't fetch it.
- **Blocking and spam.** Comes with p2panda's own blocking.
- **A lost author key.** The tool can't have new versions; it can be cloned.
- **Who wrote what in a clone.** Whatever a clone writes again from the
  original is signed by whoever cloned it, so a clone's tool has to keep the
  original author in the payload if it matters.
- **An author who signs two conflicting versions.** Two first versions must
  both have the rules the origin names, so they can only differ in look and
  data flows either way. But an author who bypasses the app can still sign
  two later ones with different rules. A device keeps the one it saw first and
  drops the other without telling anybody. Noticing it and freezing the tool
  is its own piece of work.
- **Tools made before this.** They have no author and their operations name no
  version. There is no path from them: development data has to be wiped.
