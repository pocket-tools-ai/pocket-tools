# Tool versions

A tool keeps being the same tool, with the same data, while its authors change
how it looks and what its rules are. Anyone who has it can edit it: an
author's edit is a new version. Anyone else's is a proposal to the authors,
who accept it or not. Or they clone it, and the clone is theirs.

Whoever makes a tool is its only author until they accept others, and then
they are all alike (see [Authors](#authors)). Below, _the author_ is any of them.

## What a tool is

A tool is named after its **genesis**: a small file, `genesis.json`, that the
app writes when the tool is made and that every version's bundle carries
byte for byte from then on.

```json
{
	"author": "<device public key, 64 hex>",
	"nonce": "<32 hex>",
	"rules": "<hash of the rules files it began with>"
}
```

- **The tool's network is the hash of what that file says**: its author's
  key, its nonce and its rules, as bytes, one after the other. Any
  version's bundle is enough to work it out, the same way, and the same
  genesis written with other spaces is the same tool.
- **The tool's id is a hash of its network's.** Both are 64 lowercase hex, the
  same on every device that has the tool. A tool and its network are one: a
  device can't install the same network twice, and a clone has a network of its
  own.

They are two because one of them gets about (`NetworkId` and `ToolId`, in
`crates/tool/src/ids.rs`):

- **The network's id lets whoever has it in**: they can join, and work out the
  tool's open topics, which are hashes of it. Only who has the tool has it. It
  names the p2panda network, the topics, what goes through the relay, the pushes
  and the invite link, and on the device, the tool's record in the personal space
  and its data's folder. It has no type for the interface, so that no command
  answers it, and nothing of it is in an address or reaches a page.
- **The tool's id says which tool it is**, and lets nobody in: nobody works out
  the network's from it. It is in the tool's address
  (`tool://<id>.localhost/…`, and the viewer's), which a page of another domain
  learns if the tool shows it, and it is what the interface, the permissions
  and the other tools call it by. It is the same for everyone in the tool, so
  such a page can tell that two people use the same one.

From the network's id to the tool's there is only to hash it, as when a push
arrives. The other way, a device looks for the tool among those it has.

What the genesis says:

- `author` is the device that made the tool: its first author, which is not to
  say that it still is one.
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
queries/<name>/, mutations/<name>/       what it reads and writes through, other tools too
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
  an author published, and the last is the tool's newest. Its bundle
  travels to everyone who has the tool (see [Blobs](blobs.md)). One whose
  bundle has other rules than it says is refused.
- Anyone else writes `change-request`, and the author `decline` (see
  [Change requests](#change-requests)).
- Who the authors are is a [group](groups.md)'s to say, in this same topic (see
  [Authors](#authors)).

### They are a graph

Versions are kept as Git keeps commits. Each says what it is and what it was
made from, and the rest only name one:

```
version           { "bundle": <hash>, "rules": <hash>, "parents": [<hash of a version>, …] }
set-branch-head   { "branch": "main", "version": <hash of a version>, "takes_place_of": [<hash of a version>, …] }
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
- **An author's log is enough to follow what they publish.** It names only
  versions that are in it: when 3 takes C in, the author's device first copies A,
  B and C there. Anything else is refused. Otherwise whoever lacked the log C
  came in could read nothing the author published from then on.
- **`main` never leaves a version behind**: each one it moves to comes from
  those it says it takes the place of, which are what `main` was at for
  whoever moves it. Any other is refused.
- Only whoever made the tool publishes a version with no parents. The tool begins
  with the one `main` is first moved to, and a change request must come from it.
  Another, left when publishing stopped halfway, is nothing.
- **Only the bundles somebody needs travel**: those of the newest version and
  of the change requests. The files of A and B stay where they were made: a
  device serves only what the tool's network needs from it, even to whoever
  knows their hash.
- **What two versions have in common** is the last one both come from: for C
  and 2, it is 1. What C changes is what differs between C and 1.
- In the code, `crates/tool-store/src/versions/graph.rs` has the graph, and
  `main_history.rs` where `main` has been, with nothing of the network or the
  app in them.

### Two at once

Two authors may publish at the same time, each on their own device, before
hearing of the other's. Then `main` has two newest versions:

```
1 ── 2 ── 3a ── 4     main
      └── 3b ──┘
```

- **Nobody takes the other one in by themselves.** A device only moves to a
  version that comes from the one it runs. Whoever published 3a stays on it,
  whoever published 3b on theirs, and the rest on the one that reached them
  first. When 4 arrives, made from both, they all move to it, from wherever they
  are.
- **The authors are told**, and nobody else: the tool's tile has a badge, and
  tapping it opens the tool editor on both together, as it does on a broken tool
  (see [Two versions at once](tool-editor.md#two-versions-at-once)). If it can't,
  as when the other's files have not arrived, the tool opens as they have it.
- **Until they are merged, each author may go on publishing from the one they
  have**: there are still two to merge. They don't accept requests, which may be
  made from the other one.
- What is written under rules that only 3a has can't be judged by who runs 3b.
  It waits for 4, which carries the rules of both.
- An author who hasn't moved yet to a version that did arrive moves to it
  before publishing, and their edit is brought onto it: nothing is left to
  merge.

## Authors

Long-press a tool in the launcher → **Autors** says who they are.

Each author publishes versions, answers change requests, leads the invite link to
what they publish, resets it, and says who else is an author. Whoever made the
tool can do no more than the others, and may leave it to them. The last one
stays.

- **Whoever wants to be one asks**: **Demana ser-ne autor** writes
  `ask-to-be-author`, with the name they go by in the app. The authors see it in
  **Notificacions**, which leads to **Autors**, and accept or decline it there. Being asked, and not
  adding someone themselves, means that no key has to be passed around by
  hand.
- **Their names and pictures** are `author-profile` operations, with the picture as
  a blob of the tool. An author's device writes one as they invite someone or
  accept another author, and again in those tools when the person changes their
  name or picture. So a tool nobody else has says nothing of who made it. From then
  on **whoever has the tool or its link can read them, and the relay too**: they
  are in the open, as the versions are.
- **Whoever is about to add a tool sees who its authors are**: the device that
  checks it reads them on the way, and waits no more than two seconds.
- **A name is only what somebody says of themselves.** Anyone could ask under
  somebody else's.
- **A request keeps the profile it came with**, as an operation in the log of
  whoever asks. Declining it takes it off the list, not out of the log.
- **The authors are a public group** (see [Groups](groups.md)) in `$versions`.
  Nothing starts it until there is a second author: then whoever made the tool
  creates it there, and `start-authors-group` says which it is. Only who made the
  tool can say so, once.
- **What only an author does says which changes of the group they had seen**:
  `set-branch-head`, `decline` and `decline-author`. So every device says the same
  of whether they were an author then. With none, it is from before the group,
  and only whoever made the tool was one.
- What an author published stays once they are no longer one. As in any public
  group, **removing one holds only with our app**: another app could go on
  publishing as if it had not heard.
- An author of the tool is a device, as anyone in it is.

```
ask-to-be-author     { "name": <text>, "avatar": <hash of a JPEG> }
decline-author       { "request": <hash of an ask-to-be-author> }
start-authors-group  { "creation": <hash of the operation that created it> }
author-profile       { "name": <text>, "avatar": <hash of a JPEG> }
```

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
   named like a change of who is in a group (`create-group`,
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
- A version can add and remove topic types. It can't turn an open one
  into a group or the other way round.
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
   does one that is under anybody but the author the genesis names.
2. Fetch the bundle from the relay, file by file, and compile it.
3. Join its network and sync `$versions`.
4. Install only if an author's version pins exactly this bundle. Otherwise it
   is refused: anybody can put any look around someone's genesis, and only an
   author can publish the version that makes it the tool's. This is the one place that waits for the author's versions, a
   few seconds at most: they come from the relay into a network that was
   only just joined.

A tool has one link, the same from one version to the next, and everybody who
has the tool invites with it. The device of whoever made the tool makes it the
first time they invite someone, or accept another author, and every author's has
it lead to each version they publish after. The relay knows who else may change
it from the authors' devices, which tell it as they hear of who they are.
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

When a tool is opened, before it shows, the device looks at the authors'
versions it has (`move_to_newest_version` in `crates/tools-runtime`: opening
a tool alone never moves it). If there is a newer one that comes from the version
the device runs (see [Two at once](#two-at-once)):

1. Take the bundle that version names, which the tool's node fetched when the
   version arrived, like any blob an operation names: only the files that
   changed travel, since the others keep their hash. If it hasn't arrived yet,
   the device stays on what it has and looks again the next time.
2. Check it: it lists its files as the app does, same genesis, its rules are
   the ones the version states, and it carries the rules of every version
   before it.
3. Swap it in, and start the tool's network on it.

A tool that no longer compiles in this version of the app can't be opened: it
moves to a newer version while the app catches up on change requests (see
[A broken tool](tool-editor.md#a-broken-tool)).

A version that arrives while the tool is open is taken the next time it is
opened. One that fails the check is refused and logged; the device stays on
what it has, and looks again the next time.

## Editing

Long-press a tool in the launcher → **Edit** opens it in the tool editor.

- **The author's edit** is published as the tool's newest version. Everyone
  who has the tool moves to it the next time they open it.
- **Anyone else's edit** is proposed to the author as a
  [change request](#change-requests), and nothing changes on anybody's device,
  theirs included, until the author accepts it. Then it is a version like any
  other, and everyone has it.
- **Every edit begins from the author's version**, never from what the person
  proposed before. They can propose as many as they want: each is a request
  apart, and the author takes those they want, bringing each onto what the
  tool is by then
  ([requests made on an older version](#requests-made-on-an-older-version)).
- The app puts the tool's genesis and `history/` into every edit, whatever the
  edited files said.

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

A request's version is made on the author's version the device has. A title or
a summary longer than a request can say (80 and 2000 characters) is cut to
fit, and a `change-request` that carries a longer one is refused.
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

- **For the author, the open requests**, and who wants to be an author. The **Notificacions** tab has
  a badge with how many there are. The tab lists them
  under **Rebudes**, for every tool at once: one item per open request,
  newest first, each with the tool's name and icon, when it was sent, and
  its title or, without one, which files it changes. The list is live: a
  request that arrives shows up, and one that is answered goes. Tapping one
  opens a sheet with the tool, when it was sent, the title and the whole
  summary (or that there is none), and whether it changes the rules or was
  made on an older version. Its **Revisa** opens it in the editor (see
  [Looking at one](#looking-at-one)). The sheet follows the request as it
  changes, and closes once it is answered or withdrawn.
- **For anyone else, their own requests.** The **Notificacions** tab lists all of them that aren't
  withdrawn under **Enviades**, for every tool, newest first, each with its
  state, when it was sent and its title or files. Tapping one opens the same sheet as the author's, with its state as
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

The badge of **Notificacions** also counts **answers not seen yet**:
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
  «Fons vermell»" ("You've been proposed a change: «Fons vermell»");
- to the authors, when someone asks to be one: "Joan vol ser autor d'aquesta
  eina" ("Joan wants to be an author of this tool"). Tapping it opens
  **Autors**.

Without a title, the «…» is left out. Tapping one of a change opens the tab, with that
request's sheet. `tools-runtime` finds these as it reads what is known of a
tool's versions again: what changed since the read before is news, and the
first read of a tool since the app started is only what was known already, so
nothing known at start is told again. The app shows each once per request and
what happened to it on this device, claimed with the operations it notified
(which the app keeps across restarts). The page tells the app which language
it shows as it starts.

**While the app is closed, an author is told by a push** on Android of both kinds
of request: an author's device follows `$versions` at the relay, as it does the
topics of its tools. Whatever else is written there wakes it too, and shows
nothing. Nobody else follows it, so an answer is noticed at the next start or
return to the foreground, when the app catches up.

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
`main` have in common (its _base_), which comes with the request, the newest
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

## Inviting

Long-press a tool in the launcher → **Convida** opens a page with its link: as
a QR code, as text, to copy and to share. Whoever opens the link joins the
tool's network and sees all that is public in it. Private groups stay with
their members. Its authors can reset the link there (see
[Installing](#installing)).

A link is opened from anywhere on the device, or pasted into the launcher:
between two instances of `just dev`, copying it in one and pressing Ctrl+V in
the other is enough.

Sharing one thing from inside a tool shares the same link, with where that
thing is after it.

A tool isn't shared empty: whoever wants one of their own clones it.

## Cloning

Long-press a tool in the launcher → **Clona**, and give it a
name. Once it is cloned the app goes back to the launcher, where the clone is.

- The clone is made from what this device runs: the author's version, or the
  one kept after an update was refused.
- It gets a new genesis: this device as its author, a new nonce, and the
  rules it has now as the ones it begins with. So it is a tool of its own, in
  a network of its own, with its own versions. Nothing in it points at the
  original, and it carries none of its `history/`.
- Nothing goes back to the original, and there are no change requests from a
  clone to the tool it came from.
- **Its data starts empty.** Nothing the original had comes with it. But a tool
  whose data someone would miss, as a recipe book, can export it with a
  query of its own, and offer to import it while it is empty. Whether to,
  and what, is for the person to say and for each tool to ask in its own way:
  the app only tells its page which tool it came from (`clonedFrom()`), which it
  asks with a [bridged call](bridged-calls.md).
- The app keeps the original in the clone's record in the personal space of
  whoever cloned it (`cloned_from` in `ToolInstalled`), and nowhere in the
  clone, where everyone in it would learn of a tool they may not be in. For
  anyone else, or once the original is deleted, `clonedFrom()` is `null`.
- Nobody else has it until this person invites them.

## Left out on purpose

- **Who asked for a change.** The app has no names for people yet, so a
  request shows what it changes, not who asked.
- **Why a request was declined.** A decline carries no words.
- **Changing someone else's tool for oneself alone.** It would run something
  its author never published, to be merged with every version they publish
  after. Whoever wants the tool another way proposes it, or clones it.
- **Hearing of an answer while the app is closed.** Whoever asked hears of it
  when the app starts or comes back to the foreground.
- **Blocking and spam**, and any limit on how many strangers can send
  requests to a tool anyone can install. Comes with p2panda's own blocking.
- **A lost author key.** If no other author is left, the tool can't have new
  versions; it can be cloned.
- **Carrying a tool's operations into a clone.** Writing the original's
  operations again loses who wrote them and breaks the hashes payloads refer
  to each other by; keeping them as they were means a network accepting another's
  operations. What a tool exports is written in the clone as new operations,
  by whoever cloned it.
- **An author who signs two conflicting versions.** Two operations at one
  place in an author's log, in `$versions` or in any of the tool's topics,
  are both refused, with everything after them in that log: which one
  counts can't depend on which a device got first. But one a device already
  judged valid before the other arrived stays valid there, since others may
  have built on it. Telling anybody, and freezing the tool, is its own piece
  of work.
- **Tools made before this.** Their versions say no parents, or they have no
  author at all. There is no path from them: development data has to be wiped.
