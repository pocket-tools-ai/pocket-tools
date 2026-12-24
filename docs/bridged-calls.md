# Bridged calls

One of the person's tools can call another: Shopping list reads what Meals
has planned this week, Recipes adds what is missing to Shopping list. Inside
a tool it is just a call. For the app, which has all the tools, it is a
**bridged call**: it finds who can answer, asks the person which may, and
carries the call across.

## The domain

- A **tool** exposes some definitions and consumes others.
- A **definition** is what can be called, written as an MCP tool: its name,
  title and description, the schemas of what goes in and what comes out, and
  whether it reads, adds or changes.
- A **bridged call** has a **caller**, a definition and a **target**.
- The person **grants** or **denies** each one its permission, and prefers a
  target for when only one should answer.

A *tool* is always a whole Eines de Butxaca tool. What MCP calls a tool is a
definition here.

```
mcp/planned-meals/tool.json       a definition it exposes
mcp/planned-meals/tool.js         export function call(input, ctx) { return output; }
consumed-mcp/planned-meals.json   the same definition, in the tool that calls it
```

A caller finds its targets by the hash of the definition, taken from its JSON
whatever its spacing and the order of its keys, so changing a word of it makes
another definition. Neither tool names the other. The names of the folder and
of the file are each tool's own: they are what its code calls it by.

## Calling

A tool's page and the code in its `mcp/` call the same way:

```js
await callOne('planned-meals', { from, to });   // { tool: { id, name }, output }
await callAll('planned-meals', { from, to });   // [{ tool, output }], and { tool, error } for one that failed
```

In `mcp/` it is `ctx.callOne` and `ctx.callAll`, without `await`: that code
is synchronous, as rules are.

A call ends in an answer or an error. If no tool answers, because none can or
the person lets none, `callOne` fails and `callAll` gives an empty list. What
the person was asked on the way is no business of the caller's.

What goes in must fit the input schema and what comes out the output schema.
A definition that is not in `consumed-mcp/` can't be called.

## The code of a definition

`tool.js` runs in the sandbox the rules run in: no network, no clock, nothing
kept between calls. All it has is `ctx`: this tool's own data, with the names
the page knows (`me`, `topic`, `listTopics`, `allLogsForTopic`, `getLog`,
`getLogByTimestamp`), and `callOne` and `callAll`.

The target need not be open. Its network is opened for a moment, and it
answers from what this device has.

## Definitions that write

`annotations` says what a definition does, as in MCP, and the app holds the
code to it:

| `annotations` | What it does | Asks the person |
| --- | --- | --- |
| `"readOnlyHint": true` | Reads. Its `ctx` has no way to write | Once |
| `"destructiveHint": false` | Adds | Once |
| neither | Changes or deletes | Once, and again every time it runs |

- `ctx.createOperation(topicId, type, payload)` publishes nothing yet. Once
  the code returns, the app checks all it created against the tool's rules
  and publishes all or none.
- They are the person's, signed with their key, as if they had written them
  in that tool.
- Only a page calls one, with `callOne`. The code in `mcp/` can't: a call that
  only reads never ends up writing somewhere else.

## What the person decides

Kept in their personal space, as operations:

| Operation | Says |
| --- | --- |
| `GrantBridgedCallPermission` | This caller may have this target answer this definition |
| `DenyBridgedCallPermission` | It may not |
| `SetPreferredBridgedCallTarget` | Of those granted, this target answers when only one should |

Each has the caller, the definition and the target, and the last one wins. A
target with neither permission is not decided yet.

One dialog asks for all of it, in the middle of a call, when there is
something to decide:

- a tool that can answer has no permission yet, granted or denied. All of
  them the first time; later a new one, marked as such, and not ticked;
- all of those granted are gone;
- with `callOne`, several are granted and none is preferred, or the preferred
  one can't answer any more. No other takes its place unasked.

Closing the dialog decides nothing: no tool answers, and it does not come
back until the tool is opened again. The decisions can be changed from the
manage page of the caller.

The dialog says that whoever has the caller could get to see what it reads:
once data is inside a tool, nothing keeps its code from writing it where
others see it.

## How a call waits for the person

A call always waits for the app: a page has a promise, and the code of a
definition is inside a function of the app that has not returned, on a thread
of its own. So the app asks the window showing the tool (`PersonAsked`), keeps
what they decide, and the call goes on from where it was. A question asked
from a window that closes gets no answer, which is a no.

One question is asked at a time: what the person says to one may settle the
next. The time they take counts for no limit.

## In the tool editor

A draft calls the person's real tools, by the same permissions. Nothing is
written: the operations are checked, and dropped. While a check renders the
draft nobody is looking, so no one is asked: only the tools already granted
answer.

## Limits

- A tool that is already answering is not called again further down the same
  call, and calls go five deep at most.
- A target that only reads has 30 seconds to answer. One that writes is never
  stopped halfway.
- On the web, where a tool is only looked at, no tool answers.

## Where the code is

| Where | Its part |
| --- | --- |
| `crates/tool` | Definitions, their hash, and running their code: what it may call, and that what goes in and out fits |
| `crates/tool-store` | The calls themselves (`OtherToolsCall`), apart from those a store or a node answers, and holding back the operations the code creates |
| `crates/tool-node` | Answering from the tool's data, and publishing |
| `src-tauri/src/tools/bridged_calls.rs` | Everything between tools: who can answer, who may, and calls inside calls |
| `src-tauri/src/asking_person.rs` | Asking the person at the window of the caller |
