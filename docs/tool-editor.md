# Tool editor

Whoever has a tool can open it in the tool editor and change it by talking.
A new tool begins there too. They see only the tool. A voice model listens
and answers; a coding model changes the tool's files; the tool reloads with
the change in it.

## What the person sees

Long-press a tool in the launcher → **Edit**. Or **+**, which opens the
editor on a new tool at once.

- A bar on top with **Discard**, the tool's name and **Done**, and the tool
  under it, inset with rounded corners, running as it would outside the
  editor.
- They talk. "Make the title bigger." The tool greys out for the seconds the
  change takes, with a **Stop** button over it, and then reloads changed.
- They ask. "Where do I add an item?" The voice answers; nothing changes.
- Under the tool, the bottom of the screen is for talking or for typing,
  never both:
  - **Talking**, the default: no text box, a circle in the middle that moves
    with whoever talks. A ring swells with the person's voice while they are
    heard; the circle fills, with bars that move with the voice, while the
    voice answers; an arc turns while a change or a question runs. Tapping
    it mutes the microphone, and the circle greys. What the person says
    shows as they say it, on the right, and what the voice says under it, so
    they see they were understood. **Stop** sits on the right while a
    request runs.
  - **Typing**: a text box that takes a change or a question, and no voice:
    the microphone is let go.
  - A keyboard button switches to typing, a microphone button back to
    talking. The device remembers which. With no microphone, no voice, or
    no plan, the editor starts typing, and switching to talking says why it
    can't, or offers the plan.
- Tapping the name renames the tool. So does saying "call it Compra".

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

A third call never reaches the coding model: **`name_tool(name)`** writes
`name` in the draft's `manifest.json` at once, and the bar shows it. Tapping
the name in the bar does the same. A name given while a change runs is
written once the change is over. Since a name changes without the coding
model, a tool that shows its own name reads it from `manifest.json`.

While a change runs the microphone is not listened to. **Stop** is the only
way to interrupt it, and it throws away whatever the change had done so far:
the tool is as it was before that request. One request at a time: a second
one while one runs is refused, not queued.

## The draft

The editor works on a **draft**: the files of the version this device runs,
without `genesis.json` and `history/`, which are the app's to write.

- A change that finishes replaces the draft. One that is stopped, fails, or
  runs out of steps leaves the draft untouched.
- The tool shown in the editor is the draft.
- **Done** hands the draft to the app as one edit (see
  [Editing](tool-versions.md)): the author's becomes the tool's newest
  version; anyone else's goes to the author as a change request, with the
  sentences each change came back with as its summary. It changes nothing
  on their device until the author accepts it.
- **Discard**, or leaving the editor, drops the draft.

### What the draft runs on

Not the tool's network: a **stand-in backend** in memory
(`tool_editor::MockBackend`), which answers every call of the tool API.

The tool API is written out once, in `tool::api`: the calls a tool can
make, by name, what each takes and what each gives. Both the tool's node
and the stand-in backend are a `ToolBackend`, and `tool::api::call` answers
a call from either. The app has one command for it, `tool_call`, and one
subscription each for logs and members, all of them aimed at a tool or at
an editor. The UI's `ToolApi` passes calls on without knowing their names,
and the page that shows a tool only chooses which of the two answers it.
What the draft watches is read again after each of its calls and each
change.

- It starts as a **copy of everything the tool has on this device**, topic
  by topic under the ids they really have, private topics with their
  members too. The copy never leaves the device: the coding model sees the
  tool's files, never its data.
- What the person writes in the editor is judged by **the draft's rules**,
  as the version it would become, and kept next to the copy. So new rules
  are tried by hand before anybody else has them.
- **Nothing written in the editor is kept.** Done publishes files; the
  tool's real data is what it was.
- When a change alters the rules, what was written in the editor is gone.
  The copy always stays: it is what really exists, valid by the rules of its
  day. Topics started and members added in the editor stay too.
- Nobody else is there. Short-lived messages are checked and go nowhere. A
  private topic can be started and members added to it, by any text given
  as their key bundle; one started elsewhere can't be joined.

## A tool from nothing

**+** opens the editor on a blank tool (`tool_editor::blank`): a name that
only holds the place of one, "Eina nova", an icon with its first letter, and
an empty screen with the name on top. Its stand-in backend starts empty.

The voice opens asking "Quina eina fem avui?"; with no voice, the line under
the tool and the text box ask it. Once the person says what they want, the
voice thinks of a working name of one to three words, calls `name_tool` with
it without asking, says "De moment li dic «Llista de la compra»", and asks
for the change. What is typed instead goes to the coding model alone, which
is told, with the first change, to give the tool a working name too. Either
way the name is for now: renaming is a word or a tap away. An icon that is
still the blank's letter follows the name.

It is nobody's and nowhere until **Done**, which installs it as any tool
that is nobody's yet: this device becomes its author, and its genesis names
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
| `check` | everything a draft must pass: it compiles, its scenarios hold, and made-up operations against its rules | |

- **`check` runs on the phone**, on the draft as the version it would become
  (`tool_fuzzer::report`): the rules compiling and the scenarios holding,
  as the app checks before installing a tool; and the fuzzer, which tries
  every `validate.js` on made-up operations.
  A change is not done until the check passes: if the model stops with edits
  it has not checked, the loop checks for it and hands back what failed.
- **Only a draft is checked so.** The fuzzer is the author's check on
  rules while they are written. A device plays a tool's scenarios once,
  before installing it; updating or opening it only compiles it, and it
  judges operations by the rules alone.
- `genesis.json` and `history/` are out of its reach, to read or to write.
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
[Its own page](agent-gateway.md) says who it serves and how they pay.

- **The coding model's calls go through the gateway**; the loop, the files,
  the check and the data stay on the phone.
- **So does the talk with the voice model**, through a socket of the
  gateway's that passes everything along both ways.
- The gateway says which models those are, so they change with a new
  gateway, without a new app.
- Each call carries the session of whoever is signed in. One the gateway
  refuses fails with `signed-out` or `unpaid`, and the editor asks to sign
  in or offers the plan.

The models, written in the gateway's code: Claude Sonnet 5.5 codes, Gemini
Live talks.

## The voice module

`ui/src/lib/voice`. The editor knows one interface: start, stop listening,
close, how loud the person and the voice are now, what each of them says as
text, and the three calls a voice model may make. `gemini-live.ts` is the one
implementation: a WebSocket through the agent gateway to the Live API, the
microphone as 16 kHz PCM going up, 24 kHz PCM coming down, the three calls
declared as functions, and both sides transcribed by the Live API. How loud
each side is comes from an analyser on the microphone and one on what is
played. `startVoice` starts it directly: another provider
would be another file, and a choice between them there.

The voice model is told to speak the person's language, Catalan unless they
speak another, to say a few words before it calls, and never to describe a
tool it cannot see. A talk is not cut short:

- Its oldest turns are let go as it grows (`contextWindowCompression`):
  without that the Live API ends a talk after fifteen minutes of sound.
- One socket lasts about ten minutes. The Live API says so before it ends
  (`goAway`), and keeps handing out a handle to resume by
  (`sessionResumption`). The talk then moves to a new socket through the
  gateway, which resumes it with the last handle, with the microphone and
  the speaker as they are. A call being answered is waited for first: no
  handle is given while one runs. A socket that closes unexpectedly is
  resumed the same way.
- Only a talk that can't be resumed ends for the editor, which starts
  another; one that can't be had at all leaves the text box. Each socket
  is a talk of its own for the gateway, admitted and paid for as any.

## Left out on purpose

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
