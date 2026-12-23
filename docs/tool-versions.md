# Tool versions

A tool keeps being the same tool, with the same data, while its author changes
how it looks and what its rules are. Anyone who has it can edit it: the
author's edit is a new version. Anyone else's is their own, on their device
alone, or goes to the author, who accepts it or not. Or they clone it, and
the clone is theirs.

## What a tool is

A tool is named after its **genesis**: a small file, `genesis.json`, that the
app writes when the tool is made and that every version's bundle carries
byte for byte from then on.

```json
{ "author": "<device public key, 64 hex>", "nonce": "<32 hex>", "rules": "<hash of the rules files it began with>" }
```

- **The tool's network is the hash of what that file says**: its author's
  key, its nonce and its rules, as bytes, one after the other. Any
  version's bundle is enough to work it out, the same way, and the same
  genesis written with other spaces is the same tool.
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
  hold them, as today's or under `history/`. Rules with no topic type have
  no files to keep there, so every tool carries them: one that began with
  no topics, or dropped them all for a while, can still get topics later.
- What the tool is called is not here, nor in any other of its files: each
  version says it (see [Versions](#versions)).
- Files without a genesis are not a tool, only files: they do not compile.
  Whoever makes a tool of them writes its genesis first: the editor when a
  tool is created in it, the app when a tool file that has none is opened,
  and a check or a test with a made-up author.
- Somebody who puts another author in the genesis has made another file, so
  another tool in a network of its own. Nobody can pass a bundle off as a
  version of someone else's tool.

## Where its files are

A tool's files go in these places, and nowhere else:

```
genesis.json                             the tool's genesis, never changes
AGENTS.md                                how it is built, for whoever changes it
scenarios.json                           what its rules are meant to accept and refuse
ui/...                                   the page: all its frame can load
ui/icon.svg                              its icon, always this file and always an SVG
rules/topics/<type>/...                  what judges operations, the same for everyone
notifications/<type>/<op>.js             how an operation shows as a notification
mcp/                                     what other tools may ask it: nothing yet
history/<rules hash>/topics/<type>/...   each earlier set of rules
```

- **They are one flat list**: the bundle is an iroh-blobs collection of
  every file by its path, whose hash is what a link carries. Folders only
  say what each file is for.
- **The rules hash** is worked out from the files under `rules/`, and nothing
  else counts in it: changing how the tool looks or notifies, or saying more
  in its scenarios, changes no rules.
- **A page reads only what is in `ui/`**, never the rules, the scenarios or
  the history.
- A file anywhere else keeps the tool from compiling. `mcp/` has no use yet,
  so a file there does too.
- In the code, only `ToolBundle` and what compiles it
  (`crates/tool/src/bundle/`) know where each file is. A compiled `Tool`
  answers with what the files mean, already checked: `tool.genesis()`,
  `tool.ui().icon()`, `tool.ui().file("index.html")`, its topic types with
  their schemas and scripts. Tests make theirs with
  `tool::testing::TestTool`, which says what a tool has, not where it goes.

## Versions

Every tool's network has one topic the tool doesn't declare, `$versions`
(no topic type of a tool can have that name). Its rules are the app's own, the
same for every tool:

- The author writes `version`:
  `{ "name": <what the tool is called>, "bundle": <hash of the bundle>, "rules": <hash of its rules> }`,
  naming the bundle as its one blob (see [Blobs](blobs.md)): the bundle travels
  with the version. A version whose bundle has other rules is refused.
- **The name is the version's and in no file**, so it is the same for everyone
  who has the tool. Giving it another is publishing a version with the same
  bundle: nothing travels but the name. The tool's page asks the app what it
  is called (`toolName()`), and the personal space keeps it for the
  launcher.
- Anyone else writes `change-request` (see [Change requests](#change-requests)).

The author's device writes the first one when the tool is made. **The first
version must have the rules the genesis names**; every device checks it and
refuses any other, with whatever comes after it.

## Operations

Every operation says which rules it was written under: its envelope carries
`rules`, the hash of the rules of the bundle its author's device ran.

A device judges a received operation in this order:

1. **Find its rules.** The author must have published a version with those
   rules, and this device's bundle must carry them: as today's `rules/`, or
   as an earlier set in `history/<rules hash>/topics/`.
   - No version with them has arrived, or they aren't in this device's
     bundle (the operation is newer than the bundle): it waits.
   - It names no rules: rejected.
2. Its author's previous operation in the topic must be valid; until it
   has arrived and been judged, this one waits.
3. **It can't build on what later rules accepted.** Neither its author's
   previous operation nor one its rule reads with `ctx.get` or `ctx.getLog`
   may have been written after more rule changes than itself. Otherwise
   anybody could get around tightened rules by writing under the old ones.
4. Schema and `validate.js`, **of the rules it was written under**. One
   named like a change of who is in a private topic (`create-group`,
   `add-member`, `remove-member`, `promote`, `demote`) is refused, written
   here or received: those changes are p2panda's spaces' alone, and reach
   a tool as who is in the space, never as its operations. A tool may still
   notify of them.

Every reason an operation is refused is listed in one place, under "When
an operation is refused" in the tool editor's instructions
(`crates/tool-editor/src/instructions.md`).

A notification is not part of the rules: today's shows whatever was written,
under any rules. It must be for an operation type today's rules have.

So new rules are never applied to what was written before them, and a device
that hasn't got the newest version keeps writing operations everybody accepts.

A device writes under its bundle's rules. Until a version with them has
arrived, it can't write: the write is refused straight away, the person is
told, and tries again in a moment. Nothing waits for the author's versions.

**Rules never come back once replaced.** Each set of rules has one place in
the tool's past, which is how the rules an operation names also say when it
was written. A version that returns to rules the tool had before is refused
by every device, and a bundle whose `history/` holds its own rules doesn't
compile. Undoing a rule change takes rules that differ in something. The
one exception is having no topic type at all: nothing can be written under
those rules, so where they come in the tool's past says nothing, and a tool
may drop all its topics more than once.

## Earlier rules travel in the bundle

The bundle carries each earlier set of rules in `history/<rules hash>/`. They
are the same files a device already has from the version that brought them, so
they neither travel nor take room again.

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

The link is the hash of a bundle, which reached the relay with the version
that names it.

1. Fetch the bundle from the relay, file by file, and compile it.
2. Join its network and sync `$versions`.
3. Install only if a version from the author the genesis names pins exactly
   this bundle. Otherwise it is refused: anybody can put any look around
   someone's genesis, and only the author can publish the version that makes
   it theirs. This is the one place that waits for the author's versions, a
   few seconds at most: they come from the relay into a network that was
   only just joined.

Looking at a tool and not installing it leaves nothing behind.

A tool file without a genesis is nobody's: before it is checked, this device
makes a tool of it, with itself as the author and a new nonce. It is called
what the person types as they install it, which starts as the file's name. Installing it
publishes its first version; if the person does not, the tool is dropped,
and nothing of it was ever anywhere. While the person decides, either kind
waits under a number that means nothing else.

## Updates

When a tool is opened, before it shows, the device looks at the author's
versions it has. If the newest isn't the bundle the device runs:

1. Take the bundle that version names, which the tool's node fetched when the
   version arrived, like any blob an operation names: only the files that
   changed travel, since the others keep their hash. If it hasn't arrived yet,
   the device stays on what it has and looks again the next time.
2. Check it: it lists its files as the app does, same genesis, its rules are
   the ones the version states, and it carries every set of rules there has
   been before it.
3. Swap it in, with whatever this person changed for themselves brought onto
   it (see [One's own version](#ones-own-version)), and start the tool's
   network on it.

A version that arrives while the tool is open is taken the next time it is
opened. One that fails the check is refused and logged; the device stays on
what it has, and looks again the next time.

## Editing

Long-press a tool in the launcher → **Edit** opens it in the tool editor.

- **The author's edit** is published as the tool's newest version. Everyone
  who has the tool moves to it the next time they open it.
- **Anyone else** says who their edit is for as they save it. **Just for
  them**: it is their [own version](#ones-own-version), at once. **For
  everyone**: it goes to the author as a change request, and changes nothing
  on anybody's device, theirs included, until the author accepts it. It is
  then a version like any other.
- **A change of the rules or the name can only be for everyone.** Whoever has
  other rules is not on the same data any more.
- The app puts the tool's genesis and `history/` into every edit, whatever the
  edited files said.

### One's own version

Anyone who has a tool they didn't make can have a version of it that is
theirs alone. Its rules and its name are always the author's, so they go on
writing and reading the same data as everyone else, in a tool everyone calls
the same.

**What a tool runs is then not a version its author published.** The device
keeps the two apart:

- The **author's version**, which the tool's record in the personal space
  names. It is what updates are compared with, what a change request says it
  was made on, and what a link or a `.tool` file carries: nobody could
  install anything else.
- The **person's own**, a whole bundle like any other, which runs in its
  place. It has the same genesis, so the tool is in the same network. Its
  files that are also the author's are the same blobs. Nobody else is told
  of it: a tool's node hands other devices only what the operations of its
  network name.

The personal space says so, in two operations. The last one is the one that
counts:

```
useOwn { tool, bundle, basedOn, rules, asked }
useOfficial { tool }
```

`basedOn` is the author's version it was made from, `rules` those it was made
for, and `asked` what the person asked the coding agent for.

**When the author publishes a version**, what the person changed is brought
onto it as the tool moves to it, with the merge change requests use (see
[Requests made on an older version](#requests-made-on-an-older-version)):

| The version | What happens |
| --- | --- |
| Changed other files | The person's own has both. Nobody is asked anything |
| Has already what the person had changed | It is the author's now: nothing is the person's own any more |
| Changed the same files | The person's own goes on as it was, without anything of the new version, and the manage page offers to put both together |
| Has other rules | The author's runs, since the person's own could misread what is written or write what is refused. The manage page offers to adapt it |

**Putting both together** is the coding agent's work, in the tool editor: the
draft is the author's version with everything that could be brought over by
itself, and the agent is given what the person had asked for, the rules that
changed and the files both changed. Until it finishes, the draft can't be
kept. Closing the editor leaves everything as it was, to try again.

A version that arrives while the person edits is not undone by what they
keep: that is brought onto it in the same way.

**Back to the original**, on the manage page, goes back to the author's
version and lets go of the person's. The data stays: it was always the same.

The author has no version of their own of a tool they made: what they
change is everyone's.

### Change requests

They live in `$versions`, next to the versions:

- `change-request`, from anyone but the author:
  `{ "name": <what it would have the tool called>, "bundle": <hash of the edited bundle>, "rules": <hash of its rules>, "basedOn": <hash of the version it was made on> }`,
  naming the edited bundle as its one blob. It must build on the version it
  names. The bundle travels with the request: the author's device fetches it
  as the request arrives, from whoever asked or from the relay.
  **It says nothing of what it changes in words**: those would be a
  stranger's, and could say one thing while the files do another. The
  author's own coding agent tells them what it does, from its files (see
  [Looking at one](#looking-at-one)).
- A `version` may say `"accepts": <hash of a change request>`.
- `decline`, from the author: `{ "declines": <hash of a change request> }`,
  naming no blob.
- A version that accepts and a decline must both build on the request they
  name, and it must be open. **A request is open until a version accepts it
  or a decline declines it.** Only the author's log answers requests, and
  one log has one order, so each request is answered once.
- The author publishes versions and declines and doesn't ask; nobody else
  publishes versions or declines.

A request is made on the version the device runs. If that version hasn't
arrived from the author yet, the edit is refused straight away, and the
person tries again in a moment.

#### Hearing of them

A device hears of requests, and of their answers, by syncing `$versions`,
which happens only while the tool's network runs. So the app also catches up
by itself: **when it starts, and each time it comes back to the
foreground**, it opens for a moment the network of every tool it has, a
few at a time: which ones have requests waiting, or answers to its own, it
can't know before. Each one closes once `$versions` has caught up from
the relay, or after a few seconds.

What it hears this way, and whatever an open tool's network hears, goes
into one live list per tool, which the launcher subscribes to:

- **For the author, the open requests.** The tool's tile has a badge with
  how many there are, and so does the **Manage** entry of its menu, which
  opens the tool's **manage page**. Under **Suggested changes** it lists
  one item per open request, newest first, each with what the app can tell from it for
  sure: when it was sent, what it would call the tool, which files it touches, and whether it changes
  the rules or was made on an older version. The list
  is live: a request that arrives shows up, and one that is answered goes.
- **For anyone else, their own newest request** and whether it is waiting,
  accepted or declined, on the tool's manage page. An accepted one
  reaches them as any version does, the next time they open the tool.

#### Looking at one

Tapping a request on the manage page opens that request in the tool
editor, once its bundle has arrived
(see [A change request](tool-editor.md#a-change-request)). It opens there
the way any edit does, with the request on the newest version as the draft
(see [Requests made on an older version](#requests-made-on-an-older-version)):
the author tries it on a copy of their own data, under the draft's rules,
and nothing they write is kept. Before that, the app checks that the bundle
has the rules the request names: a bundle's hash says which files it is, so
the files that arrived are the ones named. One that doesn't is refused and
can't be opened.

- The author can keep changing it, by typing or talking, as with any edit.
- **Accept** publishes the draft as the tool's newest version, with
  `accepts` naming the request: as it was asked, or as the author changed
  it. Everyone who has the tool moves to it the next time they open it, the
  person who asked included.
- **Decline** publishes a `decline` naming the request, and the person who
  asked sees it declined.
- **Close** leaves the request open.

#### Requests made on an older version

A request names the version it was made on, and the author may have
published others since: their own edits, or other requests they accepted.
Accepting must not undo them. So **the draft is always the request brought
onto the newest version**, never the request's bundle as it came, and every
request can be accepted, whatever changed since, rules included.

The author's device has all it takes: it keeps the bundle of every version it
published, so it has the version the request was made on (its *base*), the
newest version, and the request. It merges them file by file, leaving out
`genesis.json` and `history/`, which are the app's:

- A file the request didn't change stays as it is in the newest version.
- A file only the request changed, added or deleted is taken from the
  request.
- A file the request and the newest version both changed, differently, is a
  **conflict**. So is one that one side deleted and the other changed.

It has the name they ask for, unless the author gave the tool another since.

A request made on the newest version has nothing to merge: the draft is its
bundle.

With conflicts, the coding agent resolves them as the editor's first change,
before the author looks: it is given each conflicting file as it was in the
base, in the newest version and in the request, and asked to keep what both
sides changed. If it can't, or is stopped, the draft keeps the newest version's file,
and the conversation says which files of the request didn't come over; the
author can ask for them by typing or talking, or decline.

The merged rules are new rules, judged like any version's: if they happen to
be rules the tool had before, Accept is refused, as for any edit.

## Cloning

Long-press a tool in the launcher → **Manage** → **Clone**, and give it a
name.

- The clone is made from what this device runs: the author's version, or the
  one kept after an update was refused, with whatever is the person's own.
- It gets a new genesis: this device as its author, a new nonce, and the
  rules it has now as the ones it begins with. So it is a tool of its own, in
  a network of its own, with its own versions. Nothing points back at the
  original, and it carries none of its `history/`.
- Nothing goes back to the original, and there are no change requests from a
  clone to the tool it came from.
- **Its data starts empty.** Nothing the original had comes with it.
- It is not shared until this person shares it.

## Left out on purpose

- **Who asked for a change.** The app has no names for people yet, so a
  request shows what it changes, not who asked.
- **Why a request was declined.** A decline carries no words.
- **Hearing of requests while the app is closed.** The author hears of them
  when the app starts or comes back to the foreground. Anything sooner
  needs a push service.
- **Blocking and spam**, and any limit on how many strangers can send
  requests to a tool anyone can install. Comes with p2panda's own blocking.
- **A lost author key.** The tool can't have new versions; it can be cloned.
- **Carrying data into a clone.** Writing the original's operations again
  loses who wrote them and breaks the hashes payloads refer to each other
  by; keeping them as they were means a network accepting another's
  operations. Moving data between tools is a design of its own, for later.
- **An author who signs two conflicting versions.** Two operations at one
  place in an author's log, in `$versions` or in any of the tool's topics,
  are both refused, with everything after them in that log: which one
  counts can't depend on which a device got first. But one a device already
  judged valid before the other arrived stays valid there, since others may
  have built on it. Telling anybody, and freezing the tool, is its own piece
  of work.
- **Tools made before this.** They have no author and their operations name no
  version. There is no path from them: development data has to be wiped.
