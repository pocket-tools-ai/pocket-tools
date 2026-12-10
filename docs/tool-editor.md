# Tool editor

Whoever has a tool can open it in the tool editor and change it by talking.
A new tool begins there too. They see only the tool. A voice model listens
and answers; a coding model changes the tool's files; the tool reloads with
the change in it.

## What the person sees

Long-press a tool in the launcher → **Edit**. Or **+** → **Make it by
talking**, and give the new tool a name.

- A bar on top with **Discard**, the tool's name and **Done**, and the tool
  under it, inset with rounded corners, running as it would outside the
  editor.
- They talk. "Make the title bigger." The tool greys out for the seconds the
  change takes, with a **Stop** button over it, and then reloads changed.
- They ask. "Where do I add an item?" The voice answers; nothing changes.
- A line of text under the tool says what was last answered, and a text box
  takes a change or a question typed instead of spoken, for when there is no
  microphone, no voice, or no wish to talk.

## The two models

A voice model in front, a coding model behind. The voice model is fast and
knows nothing about the tool. The coding model is slow and knows it all. The
voice model reaches the coding model through exactly two typed calls:

- **`request_change(request)`** always edits. The tool greys out, and it
  reloads when the call comes back with a sentence on what changed.
- **`ask_question(question)`** never edits: the coding model gets the same
  files but only the tools that read them, and comes back with an answer.

So the app knows, before the coding model has done anything, whether the
tool is about to change.

While a change runs the microphone is not listened to. **Stop** is the only
way to interrupt it, and it throws away whatever the change had done so far:
the tool is as it was before that request. One request at a time: a second
one while one runs is refused, not queued.

## The draft

The editor works on a **draft**: the files of the version this device runs,
without `origin.json` and `history/`, which are the app's to write.

- A change that finishes replaces the draft. One that is stopped, fails, or
  runs out of steps leaves the draft untouched.
- The tool shown in the editor is the draft.
- **Done** hands the draft to the app as one edit (see
  [Editing](tool-versions.md)): the author's becomes the tool's newest
  version; anyone else's goes to the author as a change request, with the
  sentences each change came back with as its summary, and runs on this
  device meanwhile if it only changes the look.
- **Discard**, or leaving the editor, drops the draft.

### What the draft runs on

Not the tool's network: a **stand-in backend** in memory
(`tool_editor::MockBackend`), which answers every call of the tool API.

- It starts as a **copy of everything the tool has on this device**, topic
  by topic under the ids they really have, private topics with their
  members too. The copy never leaves the device: the coding model sees the
  tool's files, never its data.
- What the person writes in the editor is judged by **the draft's rules**,
  as the version it would become, and kept next to the copy. So new rules
  are tried by hand before anybody else has them.
- **Nothing written in the editor is kept.** Done publishes files; the
  tool's real data is what it was.
- When a change alters the rules, what was written in the editor under the
  rules before is written again under the new ones, in order, and what they
  refuse is dropped. The person is told how many. The copy always stays: it
  is what really exists, valid by the rules of its day.
- Nobody else is there. Short-lived messages are checked and go nowhere. A
  private topic can be started and members added to it, by any text given
  as their key bundle; one started elsewhere can't be joined.

## A tool from nothing

**+** → **Make it by talking** opens the editor on a blank tool: the name, an
icon with its first letter, an empty screen (`tool_editor::blank`). Its
stand-in backend starts empty.

It is nobody's and nowhere until **Done**, which installs it as any tool
that is nobody's yet: this device becomes its author, and its origin names
the rules it has then as the ones it began with. Left without a change, or
discarded, it never existed.

## The coding agent

It runs on the phone, in `crates/tool-editor`: a loop that sends the
conversation to the coding model, runs the tools the model asks for on the
draft, and sends back what they answered, until the model answers in words.

Its tools:

| Tool | Does | For questions too |
| --- | --- | --- |
| `list_files` | every file of the draft with its size | yes |
| `read_file` | one file's text | yes |
| `write_file` | writes a whole file, new or not | |
| `edit_file` | replaces the one place some text appears in a file | |
| `delete_file` | removes a file | |
| `check` | everything a tool must pass to be installed, and made-up operations against its rules | |

- **`check` runs on the phone**, on the draft as the version it would become:
  the same code the tools server runs for agents elsewhere (`tool_fuzzer::report`).
  A change is not done until the check passes: if the model stops with edits
  it has not checked, the loop checks for it and hands back what failed.
- `origin.json` and `history/` are out of its reach, to read or to write.
- A session lasts while the editor is open, and remembers: "a bit bigger"
  means bigger than what it just did. When the conversation grows past a
  budget, the oldest requests shrink to what was asked and what was
  answered.
- A request gets at most 40 turns of the model.

The model is behind a trait (`Model`): one function from a conversation to
the model's next message. Tests script it. The app's talks to the agent
gateway.

## The agent gateway

`crates/agent-gateway`, a small server that holds the keys. Phones hold none.

| Route | Does |
| --- | --- |
| `POST /coding/messages` | Relays a Messages API call to the coding model. The gateway picks the model, caps `max_tokens`, turns prompt caching on, and drops every field it does not know. |
| `POST /voice/session` | Mints a token good for starting one voice session in the next minute, tied to the voice model the gateway picks. Answers `{ provider, url, token, model }`. |
| `GET /health` | `{ "status": "ok" }` |

- **The coding model's calls go through the gateway**; the loop, the files,
  the check and the data stay on the phone.
- **Audio does not go through the gateway.** The phone talks to the voice
  provider directly with the token, which is what keeps the voice quick.
- The gateway says which provider and where (`provider`, `url`), so the
  voice model changes on the server, without a new app.
- Each client IP is rate-limited per route.

Models to begin with: Claude Sonnet 5.5 codes (`--coding-model`), Gemini Live
talks (`--voice-model`).

## The voice module

`ui/src/lib/voice`. The editor knows one interface: start, stop listening,
close, and the two calls a voice model may make. `gemini-live.ts` is the one
implementation: a WebSocket to the Live API, the microphone as 16 kHz PCM
going up, 24 kHz PCM coming down, the two calls declared as functions.
Another provider is another file and a line where the gateway's `provider`
is looked up.

The voice model is told to speak the person's language, Catalan unless they
speak another, to say a few words before it calls, and never to describe a
tool it cannot see. A session lasts as long as the provider lets it; one
that ends is started again, and one that can't be had leaves the text box.

## Left out on purpose

- **Who may use the agent gateway.** There are no accounts yet, so anyone
  who knows its address can spend its keys, slowed only by the rate limit.
  It must not be deployed in the open before sign-in exists.
- **Other people in the stand-in backend.** Whatever a tool does when
  someone else writes at the same time, or sends a short-lived message, is
  not seen in the editor.
- **Undo.** A finished change stays in the draft; the only way back is
  asking for it, or discarding everything.
- **Templates.** A new tool begins blank, whatever it will be.
- **Deploying the agent gateway.** It runs next to the local servers in
  development; it has no droplet recipe yet.
- **How good the voice is in Catalan.** Nobody measured it. Catalan is on
  Gemini Live's list of languages, and that is all that is known.
