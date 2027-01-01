# Bridged calls

One of the person's tools can call another: Shopping list reads what Meals
has planned this week, Recipes adds what is missing to Shopping list. Inside
a tool it is just a call. For the app, which has all the tools, it is a
**bridged call**: it finds who can answer, asks the person which may, and
carries the call across.

## The domain

- A **function** is something of a tool that other tools can call: a folder in
  its `functions/`, with its definition and its code.
- The **definition** of a function is written as an MCP tool: its name, title
  and description, the schemas of what goes in and what comes out, and
  whether it reads, adds or changes.
- An **external function** is one that a tool calls and others have. The tool
  carries only its definition, in `external-functions/`.
- A **bridged call** has a **caller**, a function and a **target**.
- The person **grants** or **denies** each one its permission, and prefers a
  target for when only one should answer.

They are much like Supabase's Edge Functions, but they run on the phone, with
no network. `functions/` is only for what other tools can call: code of the
tool's own goes in `ui/`, `queries/` and `mutations/` (see
[Queries and mutations](queries-and-mutations.md)). A *tool* is always a whole pocket-tools tool.
What MCP calls a tool is a function here.

```
functions/planned-meals/definition.json   what it takes and what it gives
functions/planned-meals/index.js          export function call(input, ctx) { return output; }
external-functions/planned-meals.json     the same definition, in the tool that calls it
```

A caller finds its targets by the hash of the definition, taken from its JSON
whatever its spacing and the order of its keys, so changing a word of it makes
another function. Neither tool names the other. The names of the folder and
of the file are each tool's own: they are what its code calls it by.

## Calling

A tool's page and the code in its `functions/` call the same way:

```js
await callOne('planned-meals', { from, to });   // what the function returns
await callAll('planned-meals', { from, to });   // [{ tool: { id, name }, output }], and { tool, error } for one that failed
```

In `functions/` it is `ctx.callOne` and `ctx.callAll`, without `await`: that code
is synchronous, as rules are.

`callOne` is like calling any function: it gives what the function returns, or
fails. It doesn't tell the caller which tool it was, which the person chose.

`callOne(name, input, { tool: id })` calls that tool alone, as a clone does with
its original: the person is asked only about it, and what they said of the others
and which one they prefer stays as it was.

A call ends in an answer or an error. If no tool answers, because none can or
the person lets none, `callOne` fails and `callAll` gives an empty list. What
the person was asked on the way is no business of the caller's.

What goes in must fit the input schema and what comes out the output schema.
A function that is not in `external-functions/` can't be called.

A tool answers with the version that runs.

## The code of a function

`index.js` runs in the sandbox the rules run in: no network, no clock, nothing
kept between calls. All it has is `ctx`: this tool's own data, with the names
the page knows (`me`, `topic`, `listTopics`, `allLogsForTopic`, `getLog`,
`getLogByTimestamp`), `readBlob`, and `callOne` and `callAll`.

The target need not be open. Its network is opened for a moment, and it
answers from what this device has.

## Blobs in an answer

A tool reads no blobs but its own, so the hash of one says nothing to another
tool. A function answers with the bytes: `ctx.readBlob(hash)` gives them in
base64, and the caller keeps them with `storeBlob`, which takes base64. It is for
pictures and the like, not for what weighs many megabytes.

## Functions that write

`annotations` says what a function does, as in MCP, and the app holds the
code to it:

| `annotations` | What it does | Asks the person |
| --- | --- | --- |
| `"readOnlyHint": true` | Reads. Its `ctx` has no way to write | Once |
| `"destructiveHint": false` | Adds | Once |
| neither | Changes or deletes | Once, and again every time it runs |

- `ctx.createOperation(topicId, type, payload)` publishes nothing yet. Once
  the code returns, the app checks all it created against the tool's rules
  and that this device may write in each topic, and publishes all or none.
- They are the person's, signed with their key, as if they had written them
  in that tool.
- Only a page calls one, with `callOne`. The code in `functions/` can't: a call that
  only reads never ends up writing somewhere else.

## What the person decides

Kept in their personal space, as operations:

| Operation | Says |
| --- | --- |
| `GrantBridgedCallPermission` | This caller may have this target answer this function |
| `DenyBridgedCallPermission` | It may not |
| `SetPreferredBridgedCallTarget` | Of those granted, this target answers when only one should |

Each has the caller, the function and the target, and the last one wins. A
target with neither permission is not decided yet.

It asks in the middle of a call, **about one tool after another**, each in a
dialog of its own that says what the function is for and shows the tool's name
and icon. There is something to ask when

- a tool that can answer has no permission yet, granted or denied: about it, and
  not about those decided already;
- all of those granted are gone: about each that can answer;
- with `callOne`, several are granted and none is preferred, or the preferred
  one can't answer any more: about those granted. No other takes its place
  unasked.

With `callOne`, the first they allow is the one that answers, and is preferred
from then on. The others are not asked about, and count as denied.

It answers as Android asks for its own permissions, one button under the
other: **Permet sempre** keeps the tool as allowed, **Només aquesta vegada**
lets it answer until the caller is closed and keeps nothing, and **No ho
permetis** denies it.

It is a dialog in the middle of the screen, as a system's own, and a tap
outside doesn't close it. Android's back button does, which decides nothing:
the call goes only to those that can answer as things are, and it is not
asked again until the tool is opened again.

The **Permisos** page of the caller, in its menu, lists the functions it calls,
each with a page of its own, where every tool is allowed or not, and one
preferred. What is touched there is saved at once.

That page says that whoever has the caller could get to see what it reads:
once data is inside a tool, nothing keeps its code from writing it where
others see it. It says so for a function that writes too, which can also give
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
- **A yes** goes with that call only (`confirmed_target`).

Making it again is safe because the code of a function changes nothing until
it returns: what it creates is published only then. A decision needed by a
call inside another stops all of it, even if the code catches what `callOne`
throws.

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
files, to take code from them ([tool-editor.md](tool-editor.md)) or to call them, and has this one call a function another already has by copying its
definition into `external-functions/` word for word: `check` notes
`no-tool-has-it` for one no tool has. A function no tool has yet is made by
editing the tool that would have it, on its own. Every tool the agent builds
or changes for the person offers what
it keeps through its own `functions/`: for each kind of thing, ones to list
them, get one, and add, change and remove one. If someone who clones the
tool would miss what it keeps, as the songs of a songbook, one more exports it,
which a clone calls on the original (see
[Cloning](tool-versions.md#cloning)).
Resolving a change request's conflicts adds none of these: only what the two
sides have.

## Limits

- A tool that is already answering is not called again further down the same
  call, and calls go five deep at most.
- A target has 30 seconds to answer, with what it calls on others and the time
  its network takes to open. Publishing what it wrote is never cut short.
- On the web, where a tool is only looked at, no tool answers.

## Where the code is

| Where | Its part |
| --- | --- |
| `crates/tool`, `api` | Every call a tool can make: `NodeCall`, for its own node, and `CallToOtherTools` |
| `crates/tool`, `functions` | Functions, the hash of their definition, and executing a call: what its code may call, that what goes in and out fits, and holding back the operations it creates |
| `crates/tool-node`, `execute_call` | Executing it on a tool's data, and publishing what it wrote |
| `crates/tool-editor`, `simulated_backend` | The made-up answers a draft gets |
| `crates/tools-runtime`, `bridged_calls` | Carrying a call from one tool to another, and calls inside calls |
| `crates/tools-runtime`, `bridged_calls/permissions` | Which tools can answer, and which may |
| `ui/src/lib/tool-api.ts` | Asking the person, and making the call again |

`definition.json` is read with the `Tool` of `rmcp`, MCP's own library for Rust. The
rest of that library is for talking to servers, which there are none of here.
The hash is that of the JSON in its canonical form (RFC 8785).
