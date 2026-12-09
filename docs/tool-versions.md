# Tool versions

A tool keeps being the same tool, with the same data, while its author changes
how it looks and what its rules are. This is the ground the edit menu, change
requests and cloning are built on; none of those are here yet.

## What a tool is

A tool's `manifest.json` says whose it is:

```json
{ "name": "Shopping list", "author": "<device public key, 64 hex>", "nonce": "<32 hex>" }
```

- The app writes `author` and `nonce` when somebody makes a tool out of a
  bundle that has none. `author` is that device's key.
- A new version of a tool can't change them. A clone gets new ones.
- **The tool's network is the hash of `author` and `nonce`.** It doesn't depend
  on the rules, so changing the rules doesn't move anybody anywhere.
- A bundle with neither is nobody's yet: it compiles and can be tried out, and
  becomes somebody's when installed.

## Versions

Every tool's network has one topic the tool doesn't declare, `$versions`
(no topic type of a tool can have that name). Its rules are the app's own, the
same for every tool:

- Only the author writes there.
- The only operation is `version`: `{ "bundle": <hash of the zip>, "rules": <hash of the files under topics/> }`.

The author's device writes the first one when the tool is made. One author's
log has one order, so there is always one newest version.

## Operations

Every operation says which version it was written under: its envelope carries
`rules_hash`, the hash of that version operation.

A device judges a received operation in this order:

1. **Find its rules.** Look up the version it names, then that version's
   `rules` in this device's bundle: today's `topics/`, or an earlier set in
   `history/<rules hash>/topics/`.
   - The version hasn't arrived, or its rules aren't in this device's bundle
     (the operation is newer than the bundle): it waits.
   - It names no version, or names something that isn't a version: rejected.
2. Dependencies, as before.
3. **It can't build on what later rules accepted.** Neither what it depends
   on nor its author's previous operation may have been written after more
   rule changes than itself.
4. Schema and `validate.js`, **of the rules it was written under**.

So new rules are never applied to what was written before them, and a device
that hasn't got the newest version keeps writing operations everybody accepts.

A device writes under the newest version whose rules are its bundle's. Until
it has one, it can't write.

## Earlier rules travel in the bundle

```
manifest.json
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
  doesn't have. Operations it can't judge are not there for it.

## Installing

The link is the hash of the bundle in the mailbox, as before.

1. Fetch the bundle and compile it.
2. Join its network and sync `$versions`.
3. Install only if a version from the author pins exactly this bundle.
   Otherwise it is refused: anybody can write a manifest that names somebody
   else as the author, and only the author can publish the version that makes
   it true.

Looking at a tool and not installing it leaves nothing behind.

## Updates

While a tool is open (or a push woke the device), its `$versions` topic is
watched. When the author's newest version isn't the bundle the device has:

1. Fetch the bundle that version names.
2. Check it: same author and nonce, its rules are the ones the version states,
   and it carries every set of rules there has been before it.
3. Swap it in the next time the tool opens. If it is open now, the person is
   offered to reload.

A version that fails the check is refused and remembered; the device stays on
what it has, and takes the next sound one.

The author publishes with `publish_version(tool_id, zip)`. There is no screen
for it yet.

## Left out on purpose

- **Keeping the newest bundle fetchable.** The mailbox keeps a blob for about
  a week. Somebody who installs or updates later than that, with the author
  offline, can't fetch it.
- **Blocking and spam.** Comes with p2panda's own blocking.
- **A lost author key.** The tool can't have new versions; it can be cloned
  once cloning exists.
- **Tools made before this.** They have no author and their operations name no
  version. There is no path from them: development data has to be wiped.
