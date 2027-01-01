# Bridged calls

One of the person's tools can call another: Shopping list reads what Meals
has planned this week, Recipes adds what is missing to Shopping list. Inside
a tool it is just a call. For the app, which has all the tools, it is a
**bridged call**: it finds who can answer, asks the person which may, and
carries the call across.

## The domain

- A tool **exports** some of its [queries and mutations](queries-and-mutations.md):
  those its `manifest.json` lists. No other can be called from outside.
- A **definition** is written as an MCP tool: its name, title and description,
  the schemas of what goes in and what comes out, and whether it reads, adds or
  changes. What MCP calls a tool is a query or a mutation here: a *tool* is
  always a whole pocket-tools tool.
- An **external query** or **external mutation** is one that a tool calls and
  others have. The query or mutation that calls it carries only its definition.
- A **bridged call** has a **caller**, a definition and a **target**.
- The person **grants** or **denies** each one its permission, and prefers a
  target for when only one should answer.

```
In the tool that has it:
manifest.json                                       "exportedQueries": ["planned-meals"]
queries/planned-meals/index.js
queries/planned-meals/definition.json               what it takes and what it gives

In the tool that calls it, the same definition:
queries/week/index.js
queries/week/external-queries/planned-meals.json
```

A caller finds its targets by the hash of the definition, taken from its JSON
whatever its spacing and the order of its keys, so changing a word of it makes
another one. Neither tool names the other. The names of the folder and of the
file are each tool's own: they are what its code calls it by.

Each folder says all that it calls, so reading it is enough to know what it
can reach, and two that call the same have a copy each.

## Calling

Only the code of a query or a mutation calls other tools, never the page:

```js
ctx.queryTool('planned-meals', { from, to });    // what the query returns
ctx.queryTools('planned-meals', { from, to });   // [{ tool: { id, name }, output }], and { tool, error } for one that failed
ctx.mutateTool('add-items', { items });          // what the mutation returns. Only in a mutation
```

`queryTool` and `mutateTool` don't tell the caller which tool it was, which the
person chose. With `{ tool: id }` after the input they call that tool alone, as
a clone does with its original: the person is asked only about it, and what they
said of the others and which one they prefer stays as it was.

A call ends in an answer or an error. If no tool answers, because none can or
the person lets none, `queryTool` and `mutateTool` throw and `queryTools` gives an
empty list. What the person was asked on the way is no business of the caller's.

What goes in must fit the input schema and what comes out the output schema.

A tool answers with the version that runs. It need not be open: its network is
opened for the call, and it answers from what this device has.

## All that a mutation does in every tool

A mutation and all it calls are one. Each tool is in it once, with a copy of its
data that only this mutation sees: if the calls come back to a tool, it finds
there what it had written. A query called from a mutation reads that copy too.

Once the first one returns, what was written in every tool is published, in the
order it was. If it throws, nothing is, in any. If one that it called fails and
it catches that, what that one wrote is taken back, and the rest goes on.

A query calls no mutation, whatever is in the middle: one that needs to has to be
a mutation. So what is said to read never ends up writing somewhere else.

The operations are the person's, signed with their key, as if they had written
them in that tool.

## Blobs in an answer

A tool reads no blobs but its own, so the hash of one says nothing to another
tool. A query answers with the bytes: `ctx.readBlob(hash)` gives them in base64,
and a mutation of the caller keeps them with `storeBlob`, which takes base64. It
is for pictures and the like, not for what weighs many megabytes.

## What a definition says it does

`annotations`, as in MCP, and the app holds the code to it:

| `annotations` | Of | Asks the person |
| --- | --- | --- |
| `"readOnlyHint": true` | A query, always | Once |
| `"destructiveHint": false` | A mutation that only adds | Once |
| neither | A mutation that changes or deletes | Once, and again every time it runs |

## What the person decides

Kept in their personal space, as operations:

| Operation | Says |
| --- | --- |
| `GrantBridgedCallPermission` | This caller may have this target answer this definition |
| `DenyBridgedCallPermission` | It may not |
| `SetPreferredBridgedCallTarget` | Of those granted, this target answers when only one should |

Each has the caller, the definition and the target, and the last one wins. A
target with neither permission is not decided yet.

It asks in the middle of a call, **about one tool after another**, each in a
dialog of its own that says what the call is for and shows the tool's name
and icon. There is something to ask when

- a tool that can answer has no permission yet, granted or denied: about it, and
  not about those decided already;
- all of those granted are gone: about each that can answer;
- with `queryTool` and `mutateTool`, several are granted and none is preferred, or the preferred
  one can't answer any more: about those granted. No other takes its place
  unasked.

With `queryTool` and `mutateTool`, the first they allow is the one that answers, and is preferred
from then on. The others are not asked about, and count as denied.

It answers as Android asks for its own permissions, one button under the
other: **Permet sempre** keeps the tool as allowed, **Només aquesta vegada**
lets it answer until the caller is closed and keeps nothing, and **No ho
permetis** denies it.

It is a dialog in the middle of the screen, as a system's own, and a tap
outside doesn't close it. Android's back button does, which decides nothing:
the call goes only to those that can answer as things are, and it is not
asked again until the tool is opened again.

The **Permisos** page of the caller, in its menu, lists what it calls in others,
each with a page of its own, where every tool is allowed or not, and one
preferred. What is touched there is saved at once.

That page says that whoever has the caller could get to see what it reads:
once data is inside a tool, nothing keeps its code from writing it where
others see it. It says so for a mutation too, which can also give
something back.

## How a call waits for the person

It doesn't: nothing in the runtime waits. A call that needs the person to decide
something does nothing, and answers what is needed (`DecisionNeeded`): the
permissions, or a yes to a change. The interface asks them, and **makes the
call again**, until it answers. To the page it is one call that takes a while.

- **Permissions** are kept in the personal space, and the next call finds them
  there. Those left undecided go with the calls that follow
  (`left_undecided`), for as long as the tool is open.
- **Only this time** is never kept: the tools let answer go with the calls
  that follow (`allowed_for_now`), for as long as the tool is open.
- **A yes** goes with that call only (`confirmed`), for that definition and that target.

Making it again is safe because a mutation does nothing until all the code has
returned.
A decision needed by a call inside another stops all of it, even if the code
catches what `mutateTool` throws.

One call asks at a time: what the person says to one may settle the next.

The runtime never knows who decides. The app asks in a dialog; a program with
no screen goes by a rule of its own, as `without_a_screen.rs`, in the tests of
`crates/tools-runtime`, does.

## In the tool editor

A draft never calls the person's other tools. What they hold is theirs, and
the coding model sees what a draft shows. So the editor's simulated backend
answers as one made-up tool would, with an output that fits the definition:
the first of the `examples` in its output schema, or anything that fits. The
person is asked nothing, and nothing is written.

The coding agent changes only the tool being edited. It reads the other tools'
files, to take code from them ([tool-editor.md](tool-editor.md)) or to call them, and has this one call
what another already has by copying its definition word for word: `check` notes
`no-tool-has-it` for one no tool has. What no tool has yet is made by
editing the tool that would have it, on its own. Every tool the agent builds
or changes for the person offers what
it keeps: for each kind of thing, a query to list them and a mutation to add one,
and others only when the person asks for something that needs them. If someone who clones the
tool would miss what it keeps, as the songs of a songbook, one more query exports it,
which a clone calls on the original (see
[Cloning](tool-versions.md#cloning)).
Resolving a change request's conflicts adds none of these: only what the two
sides have.

## Limits

- Calls go five deep at most, which also ends those that go round in a circle.
- All the code that runs for one thing the page asks has 30 seconds, with the
  time the networks take to open. Publishing what was written is never cut
  short.
- On the web, where a tool is only looked at, no tool answers.

## Where the code is

| Where | Its part |
| --- | --- |
| `crates/tool`, `api` | Every call a tool can make: `NodeCall`, for its own node, and `CallToOtherTools` |
| `crates/tool`, `queries_and_mutations` | Definitions and their hash, and executing the code: what it may call, and that what goes in and out fits |
| `crates/tool-node`, `queries_and_mutations` | Running it on a tool's data, holding back what it writes, and publishing it |
| `crates/tool-editor`, `simulated_backend` | The made-up answers a draft gets |
| `crates/tools-runtime`, `bridged_calls` | Carrying a call from one tool to another, calls inside calls, and what a mutation writes in every tool |
| `crates/tools-runtime`, `bridged_calls/permissions` | Which tools can answer, and which may |
| `ui/src/lib/tool-api.ts` | Asking the person, and making the call again |

`definition.json` is read with the `Tool` of `rmcp`, MCP's own library for Rust. The
rest of that library is for talking to servers, which there are none of here.
The hash is that of the JSON in its canonical form (RFC 8785).
