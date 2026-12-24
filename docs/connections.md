# Connections between tools

A tool can ask the person's other tools for something: Shopping list asks
Meals what is planned this week, Recipes asks Shopping list to add what is
missing. The person says once which tools may answer, and never sees any of
the words below.

## The words

| Word | What it is | Where it is |
| --- | --- | --- |
| **Definition** | What can be asked, written as an MCP tool: its name, title and description, the schemas of what goes in and what comes out, and whether it writes | Whole, in both tools |
| **Answer** | A definition and the code that answers it | `mcp/<name>/` of the tool that answers |
| **Question** | A definition this tool asks | `consumed-mcp/<name>.json` of the tool that asks |
| **Choice** | Which tools the person lets answer a question, and which they turned down | The person's personal space |

A *tool* is always a whole Eines de Butxaca tool. What MCP calls a tool is a
definition here.

```
mcp/planned-meals/tool.json       the definition
mcp/planned-meals/tool.js         export function call(input, ctx) { return output; }
consumed-mcp/planned-meals.json   the same definition, in the tool that asks
```

Two tools connect when they carry the same definition. It is told apart by
its hash, taken from its JSON whatever its spacing and the order of its keys,
so changing a word of it makes another definition. The names of the folder
and of the file are each tool's own: they are what its code calls it by.

Neither tool names the other. Which tools can answer is seen when the
question is asked: every tool on this device with that definition in its
`mcp/`, the one asking aside.

## Asking

A tool's page and the code in its `mcp/` ask the same way:

```js
await callOne('planned-meals', { from, to });   // { tool: { id, name }, output }, or null if no tool answers
await callAll('planned-meals', { from, to });   // [{ tool, output }], and { tool, error } for one that failed
```

In `mcp/` it is `ctx.callOne` and `ctx.callAll`, without `await`: that code
answers synchronously, as rules do.

What goes in must fit the input schema and what comes out the output schema.
A question the tool does not have in `consumed-mcp/` is refused.

## The code that answers

`tool.js` runs in the sandbox the rules run in: no network, no clock, nothing
kept between calls. All it has is `ctx`: this tool's own data, with the names
the page knows (`me`, `topic`, `listTopics`, `allLogsForTopic`, `getLog`,
`getLogByTimestamp`), and `callOne` and `callAll`.

The tool that answers need not be open. Its network is opened for a moment,
and it answers from what this device has.

## Definitions that write

`annotations` says what a definition does, as in MCP, and the app holds the
code to it:

| `annotations` | What it does | Asks the person |
| --- | --- | --- |
| `"readOnlyHint": true` | Reads. Its `ctx` has no way to write | Once |
| `"destructiveHint": false` | Adds | Once |
| neither | Changes or deletes | Once, and again every time it runs |

- The code writes nothing itself. `ctx.createOperation(topicId, type, payload)`
  says which operations it wants; once it returns, the app checks all of them
  against the tool's rules and publishes all or none.
- They are the person's, signed with their key, as if they had written them
  in that tool.
- Only a page asks for one, with `callOne`. The code in `mcp/` can't: what a
  tool asks to read never ends up writing somewhere else.

## Choosing who answers

One dialog is both the choice and the permission. It comes up when a question
is asked and there is something to decide:

- a tool that can answer was neither chosen nor turned down: all of them the
  first time, a new one later, marked as such, beside what was chosen before;
- everything that was chosen is gone, and others can answer.

`callOne` and `callAll` choose apart: one tool, or several.

Closing the dialog decides nothing: no tool answers, and it does not come
back until the tool is opened again. Each choice can be changed from the
manage page of the tool that asks.

It also comes up for a question asked from `mcp/`, which names the tool whose
code asks. Nothing of the first call has happened by then, so once the person
decides it simply runs again.

The dialog says that the tool that asks could show what it reads to whoever
else has it: once data is inside a tool, nothing keeps its code from writing
it where others see it.

## In the tool editor

A draft asks the person's real tools, by the same choices. Nothing is
written: the operations are checked, and dropped. While a check renders the
draft no dialog comes up, and a question with nothing chosen has no answer.

## Limits

- A tool already answering a definition is not asked it again further down
  the same call, and calls go five deep at most.
- A tool that reads has 30 seconds to answer. One that writes is never
  stopped halfway.
- On the web, where a tool is only looked at, no tool answers.

## Where the code is

| Where | Its part |
| --- | --- |
| `crates/tool` | Definitions, their hash, and running the code: what it may call, and that what goes in and out fits |
| `crates/tool-store` | The calls (`callOne`, `callAll`) and the operations the code asks for |
| `crates/tool-node` | Answering from the tool's data, and publishing |
| `src-tauri/src/tools/connections.rs` | Everything between tools: who can answer, who may, and calls inside calls |
