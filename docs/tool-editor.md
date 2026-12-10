# Tool editor

Whoever has a tool can open it in the tool editor and change it by talking.
They see only the tool. A voice model listens and answers; a coding model
changes the tool's files; the tool reloads with the change in it.

## What the person sees

Long-press a tool in the launcher → **Edit**.

- A bar on top with **Done** and **Discard**, and the tool under it, inset
  with rounded corners, running as it would outside the editor.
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
- The tool shown in the editor is the draft, on the tool's own data: what it
  reads and writes there is real.
- **Done** hands the draft to the app as one edit (see
  [Editing](tool-versions.md)): the author's becomes the tool's newest
  version; anyone else's goes to the author as a change request, with the
  sentences each change came back with as its summary, and runs on this
  device meanwhile if it only changes the look.
- **Discard**, or leaving the editor, drops the draft.

A draft that changes the rules is checked (below) but its new operations
can't be tried by hand in the editor: the tool's network still runs the
rules everyone has, and refuses what they don't know. They work once the
draft is published.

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
the model's next message. Tests script it. The app's talks to the agent gateway.

## The agent gateway

`crates/agent-gateway`, a small server that holds the keys. Phones hold none.

| Route | Does |
| --- | --- |
| `POST /coding/messages` | Relays a Messages API call to the coding model. The gateway picks the model, caps `max_tokens`, turns prompt caching on, and drops every field it does not know. |
| `POST /voice/session` | Mints a token good for starting one voice session in the next minute, tied to the voice model the gateway picks. Answers `{ provider, url, token, model }`. |
| `GET /health` | `{ "status": "ok" }` |

- **The coding model's calls go through the gateway**; the loop, the files
  and the check stay on the phone.
- **Audio does not go through the gateway.** The phone talks to the voice
  provider directly with the token, which is what keeps the voice quick.
- The gateway says which provider and where (`provider`, `url`), so the
  voice model changes on the server, without a new app.
- Each client IP is rate-limited per route.

Models to begin with: Claude Sonnet 5.5 codes (`--coding-model`), Gemini Live
talks (`--voice-model`).

## The voice module

`ui/src/lib/voice`. The editor knows one interface: start, stop, mute, and
the two calls a voice model may make. `gemini-live.ts` is the one
implementation: a WebSocket to the Live API, the microphone as 16 kHz PCM
going up, 24 kHz PCM coming down, the two calls declared as functions.
Another provider is another file and a line where the gateway's `provider`
is looked up.

The voice model is told to speak the person's language, Catalan unless they
speak another, to say a few words before it calls, and never to describe a
tool it cannot see.

## Left out on purpose

- **Who may use the agent gateway.** There are no accounts yet, so anyone who
  knows its address can spend its keys, slowed only by the rate limit. It
  must not be deployed in the open before sign-in exists.
- **Trying new rules by hand before publishing them.** Needs the draft to
  run on a network of its own, or a stand-in for one.
- **Making a tool from nothing.** The editor edits a tool that exists; a
  clone is the way to one's own for now.
- **Undo.** A finished change stays in the draft; the only way back is
  asking for it, or discarding everything.
- **Deploying the agent gateway.** It runs next to the local servers in
  development; it has no droplet recipe yet.
- **How good the voice is in Catalan.** Nobody measured it. Catalan is on
  Gemini Live's list of languages, and that is all that is known.
