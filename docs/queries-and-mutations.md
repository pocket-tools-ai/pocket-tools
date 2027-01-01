# Queries and mutations

What a tool's page reads and writes goes through code of the tool that runs
beside its data, not in the page: **queries** read and **mutations** write.

```
queries/<name>/index.js      export function query(input, ctx) { return output; }
mutations/<name>/index.js    export function mutate(input, ctx) { return output; }
```

They are code of the tool's own: no other tool can call them. What other tools
can call is a function, in [Bridged calls](bridged-calls.md).

## The domain

- A **query** reads and returns what the page shows. Any number run at once.
- A **mutation** reads and writes. One runs at a time in the whole app, and
  what it writes is published once it returns, or not at all if it fails.
- The page **subscribes** to a query: it runs again when something it read
  changed, and the page hears of it only if its output did.

## From the page

```js
const items = query('list-items', { done: false });
const unsubscribe = items.subscribe(items => show(items));
await get(items);                                  // only once
await mutate('add-item', { text, photo: file });
```

A query is a store with Svelte's contract, so any page can use one: in
Svelte as `$items`, in Framework7 by putting what it gives in a `$ref`. Two
things differ. It gives nothing until it has run, where Svelte's give a value
at once, and so `get` has to be awaited.

Input and output are JSON. A mutation's input can also have files (`Blob`,
`File` or `Uint8Array`) anywhere in it: the code gets a stand-in for each, which only
`ctx.storeBlob` takes, so the bytes never go through the sandbox.

## What the code has

It runs in the sandbox the rules run in: no network, no clock, nothing kept
between runs, and it is synchronous. Both have, in `ctx`:

`me`, `topic`, `listTopics`, `allLogsForTopic`, `getLog`, `getLogByTimestamp`,
`getMembers`, `readBlob` and `translate`, as the page knows them.

A mutation also has:

| Call | When it happens |
| --- | --- |
| `createOperation(topicId, type, payload, { blobs })` | On publishing. Returns the operation |
| `storeBlob(file, { topic })` | At once. Let go when the tool closes unless an operation names it |
| `createSpace`, `joinSpace`, `addMember`, `removeMember`, `myKeyBundle` | At once |

## How a mutation writes

It runs on a copy in memory of the tool's data, as it was when it began. What
it creates is judged by the tool's rules there and then, and read back by what
comes after in the same mutation. Nobody else sees it until it is published.

Once it returns, each operation is published in order, up to 1000. If it throws, or its
rules refuse one operation and it does not catch that, nothing is.

An operation has its final hash only once it is signed. The one
`createOperation` gives stands for it: wherever it was put, in the payload
of a later operation or in the output, it is replaced with the final one. It
must be put there whole, not cut or hashed.

## One at a time

All mutations of the app wait for the same turn. So what one reads is still so
when it writes, and there is never a mutation waiting for another that waits
for it. Operations that come from other people don't wait. Functions that write,
which other tools call, take the same turn. What a page writes itself, with
`createOperation`, doesn't: once it can't, everything will.

Closing a tool waits for the mutation it is in the middle of.

## How a subscription knows

While a query runs, the node notes what it read: a topic, who is in one, or
which topics there are. The page gets that with the output, and runs the query
again when it hears that one of those changed. It is kept nowhere: a page
opened again runs its queries again.

## What is not all or none yet

- **Publishing.** Each operation is a transaction of its own in p2panda. If
  the phone stops halfway through, the first ones stay. TODO: one transaction
  once p2panda lets a caller give it one. SQLite can already commit several
  files at once (`ATTACH`, without WAL).
- **Topics.** Following one, starting a private one and changing its members
  happen at once, so they stay if the mutation fails later.

## Where the code is

| Where | Its part |
| --- | --- |
| `crates/tool`, `queries_and_mutations` | Their code, what it may call, and what a query read |
| `crates/tool-node`, `queries_and_mutations` | Running them on a tool's data, and publishing |
| `crates/tools-runtime`, `mutations` | One mutation at a time |
| `crates/tool-editor`, `simulated_backend` | Running those of a draft |
| `toolkit/api.js` | `query`, `get` and `mutate` |
