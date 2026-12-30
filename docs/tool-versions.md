# Tool versions

A tool keeps being the same tool, with the same data, while its author changes
how it looks and what its rules are. Anyone who has it can edit it: the
author's edit is a new version. Anyone else's is their customization, on
their devices alone, and can also go to the author, who accepts it or not.
Or they clone it, and the clone is theirs.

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
  personal space and its URLs (`tool://<id>.localhost/…`) go by it. A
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
- `manifest.json` is free to change: name and icon belong to each version.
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
manifest.json                            its name and its icon
icon.svg                                 the icon the manifest names, always an SVG
genesis.json                             the tool's genesis, never changes
AGENTS.md                                how it is built, for whoever changes it
README.md                                what it can do
scenarios.json                           what its rules are meant to accept and refuse
ui/...                                   the page: all its frame can load
rules/topics/<type>/...                  what judges operations, the same for everyone
notifications/<type>/<op>.js             how an operation shows as a notification
functions/<name>/                        what other tools can call
external-functions/<name>.json           what it calls of other tools
history/<rules hash>/topics/<type>/...   each earlier set of rules
```

- **They are one flat list**: the bundle is an iroh-blobs collection of
  every file by its path, whose hash is what a version names. Folders only
  say what each file is for.
- **The rules hash** is worked out from the files under `rules/`, and nothing
  else counts in it: changing how the tool looks or notifies, or saying more
  in its scenarios, changes no rules.
- **A page reads only what is in `ui/`**, never the manifest, the rules, the
  scenarios or the history. It asks the app for the manifest
  (`manifest()`), and the launcher gets the icon from a folder of its own
  (`<tool id>.icon/`).
- The manifest says no hashes of the tool's parts: the bundle's own list
  has every file's already, and could not be contradicted.
- A file anywhere else keeps the tool from compiling.
- How tools call each other is in [bridged-calls.md](bridged-calls.md).
- In the code, only `ToolBundle` and what compiles it
  (`crates/tool/src/bundle/`) know where each file is. A compiled `Tool`
  answers with what the files mean, already checked: `tool.name()`,
  `tool.icon()`, `tool.genesis()`, `tool.ui_file("index.html")`, its topic types with
  their schemas and scripts. Tests make theirs with
  `tool::testing::TestTool`, which says what a tool has, not where it goes.

## Versions

Every tool's network has one topic the tool doesn't declare, `$versions`
(no topic type of a tool can have that name). Its rules are the app's own, the
same for every tool:

- Anyone writes `version`, which is nothing by itself: it is there for
  the others to name.
- The author writes `set-branch-head`, which moves the tool's branch, `main`,
  to a version. That is publishing it: each version `main` has been at is one
  the author published, and the last is the tool's newest. Its bundle
  travels to everyone who has the tool (see [Blobs](blobs.md)). One whose
  bundle has other rules than it says is refused.
- Anyone else writes `change-request`, and the author `decline` (see
  [Change requests](#change-requests)).

### They are a graph

Versions are kept as Git keeps commits. Each says what it is and what it was
made from, and the rest only name one:

```
version           { "bundle": <hash>, "rules": <hash>, "parents": [<hash of a version>, …] }
set-branch-head   { "branch": "main", "version": <hash of a version> }
change-request    { "version": <hash of a version> }
decline           { "change_request": <hash of a change request> }
```

A version is known by the hash of those three, not by that of the operation
that carries it: it is the same whoever published it. The first one has no
parents, and one that puts others together has two, never more.

```
1 ── 2 ───────── 3     main
 └─ A ── B ── C ─┘     someone else's, taken in by 3
```

- **An operation waits for the versions it names**, whoever's log they come
  in. So a version is only judged once all it comes from is here.
- **The author's log is enough to follow `main`.** It names only versions that
  are in it: when 3 takes C in, the author's device first copies A, B and C
  there. Anything else is refused. Otherwise whoever lacked the log C came
  in could read nothing the author published from then on.
- **`main` never leaves a version behind**: each one it moves to comes from
  the one it was at. Any other is refused.
- Only the author publishes a version with no parents. The tool begins with
  the one `main` is first moved to, and a change request must come from it.
  Another, left when publishing stopped halfway, is nothing.
- **Only the bundles somebody needs travel**: those of the newest version and
  of the change requests. The files of A and B stay where they were made: a
  device serves only what the tool's network needs from it, even to whoever
  knows their hash.
- **What two versions have in common** is the last one both come from: for C
  and 2, it is 1. What C changes is what differs between C and 1.
- In the code, `crates/tool-store/src/versions/graph.rs` has the graph, with
  nothing of the network or the app in it.

The author's device publishes the first one when the tool is made. **The first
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

The link carries an invite code, and the relay says whose tool it stands for
and which bundle to install ([Invite links](../supabase/README.md#invite-links)).

1. Ask the relay for the code. One whose link was reset leads nowhere, and so
   does a link that anybody but the author the genesis names made.
2. Fetch the bundle from the relay, file by file, and compile it.
3. Join its network and sync `$versions`.
4. Install only if a version from the author the genesis names pins exactly
   this bundle. Otherwise it is refused: anybody can put any look around
   someone's genesis, and only the author can publish the version that makes
   it theirs. This is the one place that waits for the author's versions, a
   few seconds at most: they come from the relay into a network that was
   only just joined.

A tool has one link, the same from one version to the next, and everybody who
has the tool invites with it. Its author's device makes it the first time
they invite someone, and has it lead to each version they publish after.
**Resetting it** gives the tool another code: the one before lets nobody else
in, and whoever is in the tool stays, and invites with the new one. The device
keeps the codes it joined or invited with (`InviteCodeKnown` in the personal
space), so a link to something in a tool it has opens it without asking the
relay, also after a reset.

This is kept by the app and the relay, not by the network: whoever once had
the bundle, or has the tool in a `.tool` file, needs no code.

Looking at a tool and not installing it leaves nothing behind.

A tool without a genesis, from a file, is nobody's: before it is
checked, this device makes a tool of it, with itself as the author and a new
nonce. Installing it publishes its first version; if the person does not, the
tool is dropped, and nothing of it was ever anywhere. While the person decides, either kind
waits under a number that means nothing else.

## Updates

When a tool is opened, before it shows, the device looks at the author's
versions it has (`move_to_newest_version` in `crates/tools-runtime`: opening
a tool alone never moves it). If the newest isn't the author's version the
device has:

1. Take the bundle that version names, which the tool's node fetched when the
   version arrived, like any blob an operation names: only the files that
   changed travel, since the others keep their hash. If it hasn't arrived yet,
   the device stays on what it has and looks again the next time.
2. Check it: it lists its files as the app does, same genesis, its rules are
   the ones the version states, and it carries every set of rules there has
   been before it.
3. Swap it in, with the person's customization brought onto it (see
   [Customizations](#customizations)), and start the tool's network on it.

A version that arrives while the tool is open is taken the next time it is
opened. One that fails the check is refused and logged; the device stays on
what it has, and looks again the next time.

## Editing

Long-press a tool in the launcher → **Edit** opens it in the tool editor.

- **The author's edit** is published as the tool's newest version. Everyone
  who has the tool moves to it the next time they open it.
- **Anyone else** says who their edit is for as they save it:
  - **Només per a mi**: it is their [customization](#customizations), and
    runs at once. Nothing goes to the author.
  - **Proposa el canvi**: it is their customization at once too, and goes to
    the author as a change request. Once the author accepts it, it is a
    version like any other, and everyone has it. The customization is
    recorded first, then the request sent; if it can't be sent, the
    customization before is recorded again, or none if there was none,
    unless another of the person's devices recorded one meanwhile, which
    stays. Once the request is sent, the save counts, whatever fails after:
    the earlier proposals it replaces are withdrawn then, and if that fails,
    they stay waiting.
- **An edit that changes the rules can only be proposed.** The rules are
  everyone's: nothing of it runs until the author accepts it, on anybody's
  device, theirs included.
- **Edited on a device that lacks the customization's files**, made on
  another of the person's devices, the editor begins from the author's
  version, and saving replaces that customization. The editor says so as it
  asks who the edit is for. What that customization proposed stays with the
  author: an edit that never had it replaces none of it.
- The app puts the tool's genesis and `history/` into every edit, whatever the
  edited files said.

### Customizations

Anyone who has a tool they didn't make can change it for themselves: its
look, its name and icon, its `functions/` and `external-functions/`,
everything outside `rules/`. Its rules are always the author's, so they go on
reading and writing the same data as everyone else.

**What runs is then not a version its author published.** The device keeps
the two apart:

- The **author's version**, which the tool's record in the personal space
  names. It is what updates are compared with, what a change request is made
  on, and what a link or a `.tool` file carries: nobody could install anything
  else.
- The **customization**, a whole bundle like any other, which runs in its
  place. It has the same genesis, so the tool is in the same network, and the
  files it didn't change are the same blobs. Nobody else is told of it: a
  tool's node hands other devices only what the operations of its network
  name.

The personal space says so, and the last operation counts. Removing the tool
removes its customization too:

```
customized { toolId, customization: { bundle, madeOn, rules, proposals } }
customizationRemoved { toolId }
```

`madeOn` is the author's version it was made on, and `rules` that version's.
`proposals` are the change requests proposed from it with "Proposa el canvi".
A new proposal from it is added to them, and those it withdraws leave them;
the others stay. Only when it is recorded on a newer `madeOn` (customized,
merged in the editor or brought along by itself) do the answered ones leave:
until then, one accepted is what it is brought onto the next version from,
also once this device knows it was accepted while the tool is still on the
version before. A customization saved from an edit that didn't begin from
it, as on a device without its bundle, begins with none. A customization
brought along while its editor is open is no longer what that edit began
from, so saving it neither replaces nor keeps its proposals, and the author
may get both the old proposal and the new one. A proposal that changes the
rules, made from a customized tool, has the customization in it, so it
withdraws its proposals still waiting too; it runs for nobody, so it isn't
added to them.
The device keeps both bundles, and the author's version, for as long as the
personal space names them. Another of the person's devices gets the
operation but not the bundle, which nobody shares: there the author's version
runs, as if there were no customization. Customized on two devices at once,
the operation that arrives last counts, and until both have it the two may
run different ones: nothing syncs them further.

**When the author publishes a version**, the customization is brought onto
it as the tool moves to it, with the same merge as
[requests made on an older version](#requests-made-on-an-older-version):
`madeOn` is the base, the author's new version the newest, and the
customization the request. Once the author has accepted one of its
proposals, maybe changing it, the newest of those is the base instead: only
what the person changed since proposing it is still theirs, and if nothing
is, there is no customization any more.

| The new version | What happens |
| --- | --- |
| Has what the customization changed already (a proposal of it was accepted, or the author made the same) | There is no customization any more |
| Changed other files | Merged by itself: the customization has both, made on the new version |
| Changed the same files, or the rules, or the two don't compile together | **Diverged**: the author's version runs |

Another of the person's devices may have moved the tool to a newer version
first, leaving the customization behind its record. This one brings it
along the same way, by itself: when the personal space says so, during the
catch-up that opens each tool's network, and before a tool opens, in the
editor too. Only what
can't be merged by itself is diverged. The record is always written before
the customization, so a customization is never ahead of its record.

What another device changes of a tool's record or customization, such as
**Torna a l'original**, runs here at once too, also in a tool that is open.

**A diverged customization** has a badge on the tool's icon on Home.
Opening the tool opens the tool editor first, and the coding agent merges the
two (see [Merging a customization](tool-editor.md#merging-a-customization)).
Leaving it without saving goes back to Home, and the author's version runs
until the person merges it. Meanwhile a call to a function only the
customization added fails, from its own page and from any other tool that
copied that function ([bridged-calls.md](bridged-calls.md)). A version that
arrives while the person edits is not undone by what they save: that is
brought onto it the same way.

**Torna a l'original**, on the manage page, removes the customization, after
asking. The data stays: it was always the same. Its proposals still waiting
stay with the author.

The author has no customization of a tool they made: what they change is a
version for everyone. If the author declines a proposal, the customization
stays.

### Change requests

They live in `$versions`, next to the versions:

- `change-request`, from anyone but the author, names the version they ask
  `main` to take in. They publish that one first, with those it comes from
  that nobody has published yet. Its bundle travels to the author, and so
  does the one of the version it was made from: the author may have let it
  go, and whoever asks has it.
  It carries a `title`, a few words that name it, and a `summary`, what it
  does, in the words of whoever asks, which their coding agent writes from
  what changed as they hand it in. Both are empty when it couldn't. Those words
  are a stranger's, and could say one thing while the files do another, so
  the author's own coding agent still tells them what it does, from its files
  (see [Looking at one](#looking-at-one)).
- `decline`, from the author, names a change request that is open or was
  withdrawn.
- `withdraw`, from whoever asked, names their own request. It is valid also
  once the request is answered.
- Both are so that devices agree whichever arrives first: a request `main`
  has is accepted, else one declined is declined, else one withdrawn is
  withdrawn.
- **A request is accepted once `main` has its version.** Nothing else says
  so. Otherwise it is open until a decline or a withdrawal closes it.
- So accepting one also accepts any other it comes from.
- The author moves `main` and declines, and doesn't ask. Nobody else does
  either of those.

A request's version is made on the author's version the device has, also when
it runs a customization of it: its files are the customized tool with the
edit, so a new proposal has the earlier ones in it. **A proposal made from a
customization withdraws the earlier proposals of that customization still
waiting**, once it is sent: those it records (`proposals`), and no other. It
is made from it when the edit began from the customization as it is now, or
merges it in the editor. So a request sent from the author's version, from
an edit of another of the tool's customizations, or before going back to the
original, stays. A title or a summary longer than a request can say (80 and
2000 characters) is cut to fit, and a `change-request` that carries a longer
one is refused.
If the author's version hasn't arrived from the author
yet, the edit is refused straight away, and the person tries again in a moment.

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

- **For the author, the open requests.** The **Propostes de canvis** tab has
  a badge with how many there are, and so does the **Manage** entry of a
  tool's menu, which opens the tool's **manage page**. The tab lists them
  under **Rebudes**, for every tool at once: one item per open request,
  newest first, each with the tool's name and icon, when it was sent, and
  its title or, without one, which files it changes. The list is live: a
  request that arrives shows up, and one that is answered goes. Tapping one
  opens a sheet with the tool, when it was sent, the title and the whole
  summary (or that there is none), and whether it changes the rules or was
  made on an older version. Its **Revisa** opens it in the editor (see
  [Looking at one](#looking-at-one)). The sheet follows the request as it
  changes, and closes once it is answered or withdrawn.
- **For anyone else, their own requests.** The tool's manage page shows the
  newest, whether it is waiting, accepted or declined, and its title or
  files. The **Propostes de canvis** tab lists all of them that aren't
  withdrawn under **Enviades**, for every tool, newest first, each with its
  state, when it was sent and its title or files. Tapping one, there or on
  the manage page, opens the same sheet as the author's, with its state as
  it changes. While it waits, its **Retira la proposta** withdraws it, after asking; an
  answered one has nothing to do.
  An accepted one reaches them as any version does, the next time they open
  the tool.
  An answered one is put away like a notification: swiped aside (a part
  swipe shows **Treu**), or with the × at the end of its row. It is kept in
  the personal space (`ChangeRequestDismissed`), so it is gone from the list
  on all the person's devices.

On a wide window (where Home's tabs go down the side) the sheet is a dialog
in the middle of the window instead.

The badge of **Propostes de canvis** also counts **answers not seen yet**:
answers to the person's own requests until they have looked at them. One is
seen once the tab shows it under **Enviades**, or its sheet opens. That is kept
in the personal space too (`ChangeRequestAnswersSeen`, a tool's requests seen
at once), so seeing it on one device counts on all of them; `my_change_requests`
says of each whether its answer was seen.

**The device also tells by a system notification**, titled with the tool's
name, in the language the app shows (Catalan or English):

- to whoever asked, when a request of theirs goes from waiting to accepted or
  declined, and its answer isn't seen yet: "S'ha acceptat la teva proposta
  «Fons vermell»" or "S'ha rebutjat…" ("Your proposal «Fons vermell» was
  accepted", "…was declined");
- to the author, when a new request arrives: "T'han proposat un canvi:
  «Fons vermell»" ("You've been proposed a change: «Fons vermell»").

Without a title, the «…» is left out. Tapping one opens the tab, with that
request's sheet. `tools-runtime` finds these as it reads what is known of a
tool's versions again: what changed since the read before is news, and the
first read of a tool since the app started is only what was known already, so
nothing known at start is told again. The app shows each once per request and
what happened to it on this device, claimed with the operations it notified
(which the app keeps across restarts). The page tells the app which language
it shows as it starts.

While the app is closed nothing is told: there is no push for these. The
answer, or the request, is noticed at the next start or return to the
foreground, when the app catches up.

#### Looking at one

**Revisa** on a request's sheet opens that request in the tool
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
- **Accept** publishes the draft as the tool's newest version. As it was
  asked, with nothing published since, `main` moves to the very version it
  asks for. If the author changed it, it moves to one made from that. If
  others were published since, to one made from both. Everyone who has the tool moves to it the next time they open it, the
  person who asked included.
- **Decline** publishes a `decline` naming the request, and the person who
  asked sees it declined.
- **Close** leaves the request open.

#### Requests made on an older version

The author may have published others since the version a request was made
from: their own edits, or other requests they accepted.
Accepting must not undo them. So **the draft is always the request brought
onto the newest version**, never the request's bundle as it came, and every
request can be accepted, whatever changed since, rules included.

The author's device has all it takes: the last version the request and
`main` have in common (its *base*), which comes with the request, the newest
version, and the request. It merges them file by file, leaving out
`genesis.json` and `history/`, which are the app's:

- A file the request didn't change stays as it is in the newest version.
- A file only the request changed, added or deleted is taken from the
  request.
- A file the request and the newest version both changed, differently, is a
  **conflict**. So is one that one side deleted and the other changed.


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

## Sharing

**Share** asks whether to share the tool with its data:

- **With its data**: the link is the hash of the author's version.
  Whoever opens it joins the tool's network and sees all that is public in it.
  Private topics stay with their members.
- **Just the tool, empty**: the link is the hash of the same files without
  `genesis.json` and `history/`, as this device runs them, with the person's
  customization. Each device that opens it makes a new tool of it, as of a
  file without a genesis. The link is not a mark on the first one, which
  anybody could take off to join the tool and read its data.

Sharing one thing from inside a tool doesn't ask: it is always with its data.

## Cloning

Long-press a tool in the launcher → **Manage** → **Clone**, and give it a
name. Once it is cloned the app goes back to the launcher, where the clone is.

- The clone is made from what this device runs: the author's version, or the
  one kept after an update was refused, with the person's customization.
- It gets a new genesis: this device as its author, a new nonce, and the
  rules it has now as the ones it begins with. So it is a tool of its own, in
  a network of its own, with its own versions. Nothing points back at the
  original, and it carries none of its `history/`.
- Nothing goes back to the original, and there are no change requests from a
  clone to the tool it came from.
- **Its data starts empty.** Nothing the original had comes with it.
- It is not shared until this person shares it.

Sharing a tool empty is the same for somebody else: they make the clone.

## Left out on purpose

- **Who asked for a change.** The app has no names for people yet, so a
  request shows what it changes, not who asked.
- **Why a request was declined.** A decline carries no words.
- **A customization on the person's other devices.** The personal space
  names it everywhere, but its bundle stays on the device that made it, and
  the others run the author's version.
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
- **Tools made before this.** Their versions say no parents, or they have no
  author at all. There is no path from them: development data has to be wiped.
