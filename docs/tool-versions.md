# Tool versions

A tool keeps being the same tool, with the same data, while its author changes
how it looks and what its rules are. Anyone who has it can edit it: the
author's edit is a new version, anyone else's goes to the author, who
accepts it or not. Or they clone it, and the clone is theirs.

## What a tool is

A tool is named after its **genesis**: a small file, `genesis.json`, that the
app writes when the tool is made and that every version's bundle carries
byte for byte from then on.

```json
{ "author": "<device public key, 64 hex>", "nonce": "<32 hex>", "rules": "<hash of the rules files it began with>" }
```

- **The tool's network is the hash of that file.** Any version's bundle is
  enough to work it out, the same way.
- **The tool's id is its network's**, written as 64 lowercase hex: the same
  on every device that has it. Its data's folder, its record in the
  personal space and its URLs (`tool://localhost/<id>/…`) go by it. A
  tool and its network are one: a device can't install the same network
  twice, and a clone has a network of its own.
- `author` is the device that made the tool. Only the author publishes its
  versions.
- `nonce` tells apart two tools the same author makes with the same rules.
- `rules` is what the tool began with. The first version must have those
  rules, so a tool's network can only begin one way. A bundle must still
  hold them, as today's or under `history/`.
- `manifest.json` is free to change: name and icon belong to each version.
- A bundle without a genesis is nobody's yet: it compiles and can be tried
  out, and becomes somebody's when installed.
- Somebody who puts another author in the genesis has made another file, so
  another tool in a network of its own. Nobody can pass a bundle off as a
  version of someone else's tool.

## Versions

Every tool's network has one topic the tool doesn't declare, `$versions`
(no topic type of a tool can have that name). Its rules are the app's own, the
same for every tool:

- The author writes `version`: `{ "bundle": <hash of the bundle>, "rules": <hash of the files under topics/> }`,
  naming the bundle as its one blob (see [Blobs](blobs.md)): the bundle travels
  with the version.
- Anyone else writes `change-request` (see [Change requests](#change-requests)).

The author's device writes the first one when the tool is made. **The first
version must have the rules the genesis names**; every device checks it and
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
4. Schema and `validate.js`, **of the rules it was written under**. One
   named like a change of who is in a private topic (`create-group`,
   `add-member`, `remove-member`, `promote`, `demote`) is refused, written
   here or received: those changes are p2panda's spaces' alone, and reach
   a tool as who is in the space, never as its operations. A tool may still
   have a `notify.js` for them.

So new rules are never applied to what was written before them, and a device
that hasn't got the newest version keeps writing operations everybody accepts.

A device writes under its bundle's rules. Until a version with them has
arrived, it can't write: the write is refused straight away, the person is
told, and tries again in a moment. Nothing waits for the author's versions.

**Rules never come back once replaced.** Each set of rules has one place in
the tool's past, which is how the rules an operation names also say when it
was written. A version that returns to rules the tool had before is refused
by every device, and a bundle whose `history/` holds its own rules doesn't
compile. Undoing a rule change takes rules that differ in something.

## Earlier rules travel in the bundle

```
manifest.json                        name and icon, free to change
genesis.json                          the tool's genesis, never changes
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
- Only today's rules name topics. A topic of a type the newest rules
  removed can't be opened any more, as if the type never was, and is not
  listed among the tool's; what was written in it is still judged by the
  rules it was written under.

## What a tool sees

- `op.rules` on every operation: the hash of the rules it was accepted under.
  These are the folder names in the tool's own `history/`, so its code can
  tell data written under earlier rules from today's, and do with it whatever
  it wants.
- There is no version number, no upgrade step, and nothing rewrites data.
- An older bundle is never shown operations written after a rule change it
  doesn't have: it can't judge them, so they are not there for it.

## Installing

The link is the hash of a bundle, which reached the mailbox with the version
that names it.

1. Fetch the bundle from the mailbox, file by file, and compile it.
2. Join its network and sync `$versions`.
3. Install only if a version from the author the genesis names pins exactly
   this bundle. Otherwise it is refused: anybody can put any look around
   someone's genesis, and only the author can publish the version that makes
   it theirs. This is the one place that waits for the author's versions, a
   few seconds at most: they come from the mailbox into a network that was
   only just joined.

Looking at a tool and not installing it leaves nothing behind.

A bundle that is nobody's yet has no id until it is installed: installing
gives it its genesis, and so its network, and so its id. While the person
decides, it waits under a number that means nothing else.

## Updates

When a tool is opened, before it shows, the device looks at the author's
versions it has. If the newest isn't the bundle the device runs:

1. Take the bundle that version names, which the tool's node fetched when the
   version arrived, like any blob an operation names: only the files that
   changed travel, since the others keep their hash. If it hasn't arrived yet,
   the device stays on what it has and looks again the next time.
2. Check it: same genesis, its rules are the ones the version states, and it carries every set of rules there has been before
   it.
3. Swap it in, and start the tool's network on it.

A version that arrives while the tool is open is taken the next time it is
opened. One that fails the check is refused and logged; the device stays on
what it has, and looks again the next time.

## Editing

Long-press a tool in the launcher → **Edit** opens it in the tool editor.

- **The author's edit** is published as the tool's newest version. Everyone
  who has the tool moves to it the next time they open it.
- **Anyone else's edit** goes to the author as a change request, with a
  sentence saying what changed. Every one waits for the author, even one that
  only changes the look: until the author accepts it, nothing changes on
  anybody's device, theirs included. Once accepted, it is a version like
  any other.
- The app puts the tool's genesis and `history/` into every edit, whatever the
  edited files said.

### Change requests

They live in `$versions`, next to the versions:

- `change-request`, from anyone but the author:
  `{ "bundle": <hash of the edited bundle>, "rules": <hash of its rules files>, "basedOn": <hash of the version it was made on>, "summary": <up to 500 characters> }`,
  naming the edited bundle as its one blob. It must build on the version it
  names. The bundle travels with the request: the author's device fetches it
  as the request arrives, from whoever asked or from the mailbox.
- A `version` may say `"accepts": <hash of a change request>`. It must build
  on that request. A request is open until a version accepts it.
- The author publishes versions and doesn't ask; nobody else publishes
  versions.

A request is made on the version the device runs. If that version hasn't
arrived from the author yet, the edit is refused straight away, and the
person tries again in a moment.

The author sees open requests in the launcher's menu and accepts one, which
publishes it as the newest version. Before that the app waits for the bundle and
checks it has the rules the request names: a bundle's hash says which files it
is, so the files that arrived are the ones named.

**A request made on the newest version can always be accepted. One made on an
older version only if the rules haven't changed since**: otherwise accepting
it would quietly undo those rule changes. An older request that only differs
in look can be accepted, and the author is told it replaces whatever changed
since.

Requests reach the author while the tool's network runs: while the tool is
open, or its menu is.

## Cloning

Long-press a tool in the launcher → **Clone**, and give it a name.

- The clone is made from the version this device runs: the author's, or the
  one kept after an update was refused.
- It gets a new genesis: this device as its author, a new nonce, and the
  rules it has now as the ones it begins with. So it is a tool of its own, in
  a network of its own, with its own versions. Nothing points back at the
  original, and it carries none of its `history/`.
- Nothing goes back to the original, and there are no change requests from a
  clone to the tool it came from.
- **Its data starts empty.** Nothing the original had comes with it.
- It is not shared until this person shares it.

## Left out on purpose

- **Previewing a change request.** The author accepts on the summary alone,
  which a stranger wrote. Until there is a preview, the app says so and tells
  the author to accept only from people they trust.
- **Declining a change request**, and any limit on how many strangers can
  send to a tool anyone can install.
- **Keeping the newest bundle fetchable.** The mailbox keeps a blob for about
  a week. Somebody who installs later than that, with the author offline,
  can't fetch it, until the author shares the tool again; one who updates
  can also fetch it from anyone else in the network.
- **Blocking and spam.** Comes with p2panda's own blocking.
- **A lost author key.** The tool can't have new versions; it can be cloned.
- **Carrying data into a clone.** Writing the original's operations again
  loses who wrote them and breaks the hashes payloads refer to each other
  by; keeping them as they were means a network accepting another's
  operations. Moving data between tools is a design of its own, for later.
- **An author who signs two conflicting versions.** Two first versions must
  both have the rules the genesis names, so they can only differ in look and
  data flows either way. But an author who bypasses the app can still sign
  two later ones with different rules. A device keeps the one it saw first and
  drops the other without telling anybody. Noticing it and freezing the tool
  is its own piece of work.
- **Tools made before this.** They have no author and their operations name no
  version. There is no path from them: development data has to be wiped.
