# Working on a tool

This folder is one tool for Eines de Butxaca. People make it by talking, run
it from their launcher and share it with a link. The person asking for changes
never sees code: say what changed in plain words, not which files.

## Files

- `manifest.json`: `{ "name", "icon" }`. `name` is shown under the tool's tile.
- `icon.svg`: the tool's logo. Redraw it when the tool's purpose changes.
- `index.html`, `app.js`, `style.css`: the tool's interface.
- `topics/<topicType>/topic.json`: `{ "private": true | false }`.
- `topics/<topicType>/ops/<opType>/schema.json`: JSON Schema for the payload.
- `topics/<topicType>/ops/<opType>/validate.js`:
  `export function validate(op, ctx)` returns `true` to accept.
- `topics/<topicType>/ops/<opType>/notify.js` (optional):
  `export function notify(op, ctx)` returns `{ title, body }` or `null`.
- `AGENTS.md`: what kind of tool this is and how it is built. Read it first,
  and keep it true when the tool's structure changes.

Topic type and operation type names use lowercase letters, digits and dashes.

## Rules

- No build step: the files run exactly as written. No npm, no bundler.
- No network: the tool cannot fetch anything from outside its own folder.
- Changing the interface is free. Changing anything under `topics/` makes a
  different tool with its own link, and people who had the old one do not
  follow. Only do it when the request cannot be met otherwise, and say so.
- `validate` and `notify` are pure and small: no clock, no randomness, no
  imports. They only see the operation and, through `ctx.get(hash)` and
  `ctx.getLog(hash, n)`, the operations it depends on.
- Anyone with the link can write to a public topic, so `validate` must reject
  what the tool does not expect.

## Talking to the app

A tool cannot reach anything outside its own folder. Its data goes through
the tool API, which every tool finds at `./__api.js`:

```js
import {
	addMember,
	blobUrl,
	createOperation,
	createSpace,
	joinSpace,
	listTopics,
	myKeyBundle,
	profile,
	removeMember,
	subscribeLogs,
	subscribeMembers,
	topic,
} from './__api.js';
```

- `topic(topicType, key = '')` resolves with a topic's id. The same type and
  key give the same topic on every device that has the tool, so everyone who
  calls `topic('items')` shares one list. Use other keys for more topics of a
  type: a fresh id for each new game (share that id in an operation), or
  something everyone can work out, like `topic('comments', itemHash)`.
- `listTopics()` resolves with `{ id, topicType, key }[]`: the topics this
  device is subscribed to.
- `createOperation(topicId, opType, payload, refs = [])` resolves with the new
  operation's hash, or rejects if the tool's rules refuse it. `refs` are the
  hashes of operations this one is about, such as the item an edit changes.
- `subscribeLogs(topicId, onLogs)` calls `onLogs` with the topic's logs, now and
  after each change, and returns a function that stops it. There is one log
  per author, `{ author, ops }`, with that author's valid operations oldest
  first. An operation is `{ hash, author, timestamp, type, payload, deps }`.
- `profile()` resolves with `{ name, avatarBlobHash }` of the person using the
  tool. `avatarBlobHash` is missing when they have no photo.
- `blobUrl(blobHash)` gives a URL to show a blob with, such as an `<img>` source.

### Private topics

A topic type with `"private": true` holds topics only their members can read
or write; everyone else sees nothing, not even on the mailbox.

- `createSpace(topicType)` starts one and resolves with its id. This device
  is its first member and can add others. `topic()` does not take private
  types.
- Others join with `joinSpace(topicType, topicId)`, which subscribes to the topic and
  stays empty until someone in it adds them. Share the id so they can, for
  example in an operation in a public topic.
- `myKeyBundle()` resolves with what a member needs to add this device. The
  tool decides how it travels, such as in a public operation (`request-join`)
  that a member answers.
- `addMember(topicId, keyBundle, access = 'write')` resolves with the new
  member's id. `access` is `'read'`, `'write'` or `'manage'` (may add and
  remove others).
- `removeMember(topicId, member)`: what is written from then on is out of their
  reach.
- `subscribeMembers(topicId, onMembers)` calls `onMembers` with
  `{ member, access }[]` now and after each change. `member` is the same id as
  an operation's `author`.

Data only ever grows: there is no update or delete. To change or remove
something, publish another operation that says so (for example `remove-item`
with the hash of the `add-item` in `refs`) and work out the current state from
the whole log.
