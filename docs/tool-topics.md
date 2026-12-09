# Tool topics: versions, change requests, edit and clone

Status: design, agreed by voice on 2026-12-09. Nothing here is built yet.

## Why

Anyone running a tool should be able to open the editor, ask by voice for a
change, and have it go back to whoever made the tool. Today a tool *is* its
bundle hash: there is no notion of "a newer version of the same tool", so
there is nowhere for that feedback to land. This design gives every tool a
lasting identity, its **tool topic**, where versions are published and change
requests arrive.

## The tool topic

Every tool has one public p2panda topic. No p2panda auth and no encryption:
anyone with the link syncs and reads it, and the topic's own rules decide who
may write what.

### Identity: self-certifying, one owner

- The owner creates the tool by picking a random `nonce`. The tool's key is
  `<owner public key>.<nonce>`, and the topic id is derived from that key as
  any other topic id is.
- The install link carries the key: `https://einesdebutxaca.cat/install?tool=<owner>.<nonce>`.
  Anyone who gets the link knows who the owner is before syncing anything, and
  nobody else can write the owner's ops, since they are signed.
- (Voice idea was "topic id = hash of the first op". A p2panda op is published
  *into* a topic, so its hash can't name that topic; deriving the id from
  owner key + nonce gives the same guarantee without the loop.)
- One owner, no collaborators. Everybody else can only send change requests.

### Operations

| Op | Who | Payload |
|---|---|---|
| `description` | owner | name, icon (blob hash), short description; `clonedFrom: { tool, version }` on a clone. Latest one wins. |
| `version` | owner | `bundle` (blob hash of the zip), `network` (its network id), `previous` (hash of the version it replaces, must be in the op's causal past), `accepts` (optional change request hash), `migration` (only when `network` changes, see below) |
| `change-request` | anyone | `bundle` (blob hash of the **full** edited bundle), `basedOn` (version hash, in causal past), `summary` (what the person asked for, in a sentence) |

A change request is "open" until a `version` accepts it. Declining can wait.

## Edit

Long-press a tool in the launcher → **Edit** opens the voice editor on the
bundle you are running.

- **UI-only change** (same validate + schemas → same network id): goes live for
  you straight away. Tweaking the UI freely is the point of the app.
  - Owner: saving publishes a `version`.
  - Anyone else: saving sends a `change-request` with the full bundle *and*
    keeps running the edited bundle locally, on the same network, so you still
    see everyone's data.
- **Rule change** (network id changes): you do *not* switch to it.
  - Owner: saving publishes a `version` with a migration (below).
  - Anyone else: it goes out as a `change-request` and you stay on the current
    version until the owner accepts it. The editor says so before it starts:
    "this changes the rules everyone shares, so it goes to <owner> as a
    suggestion" (and offers Clone if you want it now, on your own).
- The owner previews any change request in the editor with mock data before
  accepting. Accepting a rule-changing request runs the migration on the
  owner's device.

## Migration (when a version changes the rules)

Old data is frozen: the old network keeps existing, nothing in it is
rewritten, and the new network starts from a verifiable copy.

1. **Snapshot.** The owner pins the heads of every topic of the old network on
   their device.
2. **Migrate.** The new bundle ships `migrate.js`. It runs in the same
   deterministic QuickJS sandbox as validate (bigger step budget), over the
   old ops up to those heads in a canonical order: causal order, ties broken by
   op hash.
3. **Publish.** The owner publishes the migrated ops into the new network.
   They are signed by the owner but each carries `origin: { author, hash }`.
   The new rules treat `origin.author` as the author for anything that checks
   who wrote what, and only accept `origin` on ops signed by the tool's owner.
4. **Checksum.** The `version` op carries `migration: { fromNetwork, heads,
   checksum }`, where `checksum` is the hash of the migrated ops in order.

### Checking it

Updates are automatic. When a new version arrives, each device:

1. syncs the old network up to `heads` (waits if something is missing),
2. re-runs `migrate.js` itself and checks the result against `checksum` and
   against the ops the owner actually published,
3. checks the snapshot holds **all of the owner's own ops** in the old network.
   Owner ops carry the heads they had seen, so anything the owner acknowledged
   can't be left out quietly.

If any check fails, the device **does not switch**: it keeps the old version
installed and running on the old network, marks the tool as untrusted ("this
update could not be verified"), and offers **Clone** so the person can carry on
with the old version as their own tool.

### Known limit

The owner can still leave out ops they never synced, or pretend they didn't.
Those ops aren't silently gone: they show up as leftovers for whoever wrote
them (below). Accepted as good enough.

### Leftover ops

Ops written to the old network after the snapshot (someone was offline, or
just hadn't synced yet) are not migrated. The backend exposes them to the new
version:

- `leftovers(topicId)` → your own ops in the old network that are not in the
  snapshot.
- The tool may re-create them through the normal `createOperation`, signed by
  you and validated by the new rules like anything else. A tool that ignores
  them lets them go. Auto-update keeps this window to roughly the sync delay.

## Clone

Long-press → **Clone** creates a new tool topic with you as owner: a
`description` with its own new name and icon plus `clonedFrom`, and a first
`version` with the bundle you were running. From then on it is your tool,
edited, shared and installed like any other. Whether the clone carries over
the original's data is up to the tool itself.

`clonedFrom` is only a pointer back to the original. A clone can't send
change requests upstream to it, and none are planned.

## Open questions

1. **Data on clone.** Agreed that carrying data over is up to the tool. But
   today the network id is the hash of the rules alone, so a clone that keeps
   the rules lands on the original's data network whether the tool wants it or
   not. Mixing the tool key into the network id would give each tool and clone
   its own data, with versions of the same tool still sharing it.
2. **Local tweaks vs. updates.** You run a UI tweak locally; the owner then
   publishes a new version. Keep yours, take theirs, or ask the agent to
   re-apply your tweak on top of theirs?
3. **Bundle availability.** The mailbox keeps blobs for a week. Versions need
   their bundles fetchable for longer: devices that have a version should
   serve it over iroh-blobs, or the mailbox keeps tool bundles longer.
4. **Derived instead of re-signed migration.** Alternative to step 3: every
   device derives the migrated ops locally and nobody re-signs. Removes the
   authorship twist, but new joiners would always need the old network too.

## How it maps onto the code

What exists today (commit `d724e77`):

- `tool::Tool` compiles a bundle; `network_id` = hash of the rules; topics are
  `topic_id(network, type, key)`.
- `tool_node::ToolNode` runs one network (validation pipeline, causal past,
  mailboxes) while a tool is open.
- `src-tauri`: `Tools::install` records `ToolRecord { tool_id, bundle_hash,
  network_id }` in the personal space; `links.rs` parses `?tool=<zip hash>`;
  `sharing.rs` uploads zips to the mailbox and fetches them by hash.
- No in-app editor: tools are built by external coding agents.

### Steps

1. **Registry as a built-in tool.** Write the tool topic's rules as a bundle
   shipped inside the app (`topics/tool/ops/{description,version,change-request}`
   with schemas + validate.js). It then reuses the whole `ToolNode` pipeline:
   validation, causal past, mailboxes, push. Needs one addition: validate must
   see the topic key, so `TopicContext` gets `topic_key()` and the owner check
   is `op.author === key.split('.')[0]`.
2. **Registry node always on.** Open the registry's `ToolNode` at app start,
   next to `AppNode`, so updates arrive without opening the tool.
3. **Records and links.** `ToolRecord` gains `tool_key` and `version`;
   `links.rs` parses `?tool=<owner>.<nonce>`; installing = subscribe to the
   tool topic, take the latest `version`, fetch its bundle, verify, install.
   Old hash links go.
4. **Publish and update.** Share = publish `description` + `version` (and
   upload the bundle). A watcher on each installed tool's topic swaps in new
   UI-only versions, and runs the migration check for rule changes, keeping
   the old version on failure.
5. **Change requests in the UI.** Owner sees open requests per tool, previews
   one in the editor's playground, accepts by publishing a `version`.
6. **Migration machinery.** `migrate.js` as a bundle file compiled in
   `tool::compile` (same sandbox, own limits); `origin` in `Envelope`, accepted
   only from the owner, with `Op.author` set to `origin.author` before
   validate; snapshot heads + checksum in `tool_node`; `leftovers()` in the
   node and in `toolkit/api.js`.
7. **Edit and Clone in the launcher.** Long-press menu. Edit needs the in-app
   coding agent back (it was moved out for the MVP), so this step depends on
   that.

Steps 1–4 are enough for versioned tools with links that keep working;
5 adds change requests; 6 is only needed once a version changes the rules.
