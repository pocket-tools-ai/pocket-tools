# Queries and mutations

What a tool's page reads and writes goes through code of the tool that runs
beside its data, not in the page: **queries** read and **mutations** write.

```
queries/<name>/index.js              export function query(input, ctx) { return output; }
queries/<name>/definition.json       what it takes and what it gives
queries/<name>/external-queries/…    what it reads in other tools

mutations/<name>/index.js            export function mutate(input, ctx) { return output; }
mutations/<name>/definition.json
mutations/<name>/external-queries/…
mutations/<name>/external-mutations/…    what it changes in other tools
```

It is the only way: the page has no call that reads or writes operations, and
none that starts a topic or changes who is in one.

## The definition

`definition.json` is written as an MCP tool. The app checks what goes in and what
comes out against it each time, so a query or a mutation is a typed function.

| | Internal | Exported |
| --- | --- | --- |
| `name`, `inputSchema` (of an object) | Needed | Needed |
| `outputSchema` | Anything. Without one, it gives nothing | Needed, of an object |
| `title`, `description`, `annotations` | If they help | Needed: the person and other tools read them |

They are **internal** unless `manifest.json` exports them, and then the person's
other tools can call them too:

```json
"exportedQueries": ["planned-meals"],
"exportedMutations": ["add-items"]
```

It is a list in one place, and not a mark in each definition, so that what a
tool has for others is seen at once and nothing gets there by mistake. What a tool
does inside is then free to change. What is *exported* is for others to call, and
what is *external* is others' for this one to call: see
[Bridged calls](bridged-calls.md).

## The domain

- A **query** reads and returns what the page shows. Any number run at once.
- A **mutation** reads and writes. One runs at a time in the whole app, and
  what it writes is published once it returns, or not at all if it fails.
- Both can call **queries of the same tool**, which is how they share what they
  work out.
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
`getMembers`, `readBlob` and `translate`, and also:

- `operationsInOrder(topicId)`: every operation of a topic in an order that is the
  same on every device, each after those its payload names. By time alone, an
  edit from a phone whose clock is behind would come before what it edits.
- `query(name, input)`: what another query of the tool gives.
- `queryTool` and `queryTools`, for other tools.

A mutation also has:

| Call | |
| --- | --- |
| `createOperation(topicId, type, payload, { blobs })` | Returns the operation |
| `storeBlob(file, { topic })`, or `storeBlob(base64, { topic, mime })` | Returns its hash. Let go when the tool closes unless an operation names it |
| `createGroup(topicType, { private })` | Returns its id. See [Groups](groups.md) |
| `joinGroup(topicType, topicId)` | Returns the same id |
| `addMember`, `removeMember` | The first returns the member's id |
| `mutateTool(name, input, { tool })` | Returns what the other tool's mutation does |
| `myKeyBundle` | Writes nothing |

## Queries inside queries

There is no `import`. What two queries need, such as all the cards of a board, is
another query, and each calls it with `ctx.query('cards')`.

- In a mutation, it reads what the mutation has written so far.
- Within one run it is worked out once for the same input, until something is
  written. What it gives is JSON, so it can be given again.
- They go eight deep at most, which also ends those that go round in a circle.

## How a mutation writes

It runs on a copy in memory of the tool's data, as it was when it began. What
it creates is judged by the tool's rules there and then, and read back by what
comes after in the same mutation. Nobody else sees it until it is published.

That holds for everything it does: following a topic, starting or joining a
private one, changing who is in it and storing a blob wait for the end too. Until
then only the mutation sees them.

Once it returns, all of it is done in order, with up to 1000 operations. If it
throws, or its rules refuse one operation and it does not catch that, nothing is.

An operation has its final hash only once it is signed, and a blob of a private
topic once it is encrypted. The one the code gets stands for it: wherever it was
put, in the payload of a later operation, in the key of a topic or in the
output, it is replaced with the final one. It must be put there whole, not cut or
hashed.

## One at a time

All mutations of the app wait for the same turn. So what one reads is still so
when it writes, and there is never a mutation waiting for another that waits
for it. What it calls in other tools runs in its turn. Operations that come from
other people don't wait.

Closing a tool waits for the mutation it is in the middle of.

## How a subscription knows

While a query runs, the node notes what it read: a topic, who is in one, or
which topics there are. The page gets that with the output, and runs the query
again when it hears that one of those changed.

What it read in **other tools** the page is not told. The runtime keeps it, by
the name the page follows the query by, and tells the page only that the
query is outdated. It is also when a tool is installed, deleted or changes
version, or the person changes which ones may be called. The network of each
tool it read stays open while it is followed, and ten seconds more, so that
what others write there arrives.

None of it is kept: a page opened again runs its queries again.

## What is not all or none yet

Each thing a mutation publishes is a transaction of its own in p2panda. If the
phone stops halfway through, the first ones stay. TODO: one transaction once
p2panda lets a caller give it one. SQLite can already commit several files at
once (`ATTACH`, without WAL).

## Where the code is

| Where | Its part |
| --- | --- |
| `crates/tool`, `queries_and_mutations` | Their code, what it may call, and what a query read |
| `crates/tool-node`, `queries_and_mutations` | Running them on a tool's data, and publishing |
| `crates/tools-runtime`, `own_code` | One mutation at a time |
| `crates/tools-runtime`, `followed_queries` | What followed queries read in other tools |
| `crates/tool-editor`, `simulated_backend` | Running those of a draft |
| `toolkit/api.js` | `query`, `get` and `mutate` |
