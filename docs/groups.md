# Groups

A topic is open, where anyone in the tool writes, or a **group**, which has
members. A topic type says which: `{ "group": true }` in its `topic.json`, and it
can't change later. Whether a group is private is not its type's but its own,
said when it is created:

```js
const matches = ctx.createGroup('matches', { private: false });
ctx.addMember(matches, memberId, 'write');
ctx.joinGroup('matches', matches);      // on everyone else's device
```

| | Who reads | Who writes | To add someone |
| --- | --- | --- | --- |
| Open topic | Anyone in the tool | Anyone in the tool | |
| Public group | Anyone in the tool, and on the web | Its members with `write` or `manage` | Their id |
| Private group | Its members | Its members with `write` or `manage` | Their key bundle, to encrypt for them |

- `private` has no default, so nobody writes for everyone to read without
  saying so. It never changes: what was written in the open can't be taken back.
- Operations are the tool's own in every kind, with their `schema.json` and
  `validate.js`. Who is in the group is p2panda's, never an operation of the
  tool's.
- `joinGroup` doesn't say whether the group is private: whoever has only its id
  need not know. It writes no operation: this device only begins to follow the
  topic, as with `topic`. So a query can call it, and a public group also shows on
  the web, where no mutation runs.

## What is under each

Both are one p2panda topic that holds who is in the group and what they write,
so the relay, the pushes and the blobs treat them alike. Which one it is comes
with what arrives (`crates/tool-node/src/open_topic/group.rs`).

- **A private group is a p2panda space.** p2panda encrypts what is written and
  gives it only to members. Its id is random.
- **A public group is a p2panda group, without encryption.** Its topic's id is
  the hash of the operation that created it, so nobody can pass another group off
  as it. p2panda's own id for the group is random, and anyone could create a
  second group with the same one: whatever comes from that other creation is left
  out.

Until it arrives, or someone adds this device to a private one, a group has no
members and nobody writes in it here.

## Who could write in a public group

p2panda doesn't look at who writes outside a space, so the node does
(`open_topic/public_group.rs`). Each operation says which changes of the
group's members its author had seen, and every device checks that, with just
those, its author could write. So:

- All devices say the same of each operation, whatever arrives first.
- What somebody wrote while they were in stays after they are removed, also for
  whoever comes later.
- An operation waits for the changes it names, and what comes after it in its
  author's log waits with it.

**Removing someone holds only with our app.** Theirs stops writing as soon as it
hears. Another app could go on writing as if it had not. To close that, a
removal would have to say which was their last operation, and devices take back
what they had accepted after it.

A tool's authors are a public group too, which the app uses for itself (see
[Authors](tool-versions.md#authors)).

In a private group p2panda leaves out what arrives from someone this device
knows was removed. So what they wrote at the same time as they were removed can
be there on one device and not on another.
