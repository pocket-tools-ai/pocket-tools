# Tool editor

Whoever has a tool can open it in the tool editor and change it by typing
or talking. A new tool begins there too. They see only the tool and a
conversation about it. A voice model listens and answers; a coding model
changes the tool's files; the tool reloads with the change in it.

## What the person sees

Long-press a tool in the launcher → **Edit**. Or **+**, which opens the
editor on a new tool at once.

It works as the chat apps with a voice do (ChatGPT, Claude, Gemini Live):
talking and typing are two ways into the same conversation. A new tool is
talked into being first, so the conversation takes the screen; once there
is a tool, it does.

- **The conversation** fills the screen above the bar: what the person
  typed or said on the right and what the editor answered on the left. It
  follows the newest and scrolls up for the rest. Before anything is said
  for a new tool, it shows what the editor would ask ("Hola! Quina eina fem
  avui?"). While the editor works, what it is doing ("Pensant…", "Canviant
  l'eina…"), with a turning star and the seconds it has taken, shows in the
  tool's bar in place of its name, in up to two lines, so nothing moves; where there is no such
  bar yet, in a line just above the bottom one. Then the coding model's
  sentence on what changed, or its answer to a question, comes into the
  conversation. It lasts while the editor is open.
- **The tool** is a card over the conversation. It comes up each time a
  change has built it anew: the first time after the plan was agreed, and
  after every change since. An existing tool opens showing it. It runs as
  it would outside the editor, and the bar stays under it, so the person
  goes on asking while they look. Under it, above the bottom bar, a bar
  with the tool's icon and name is always there: tapping it puts the tool
  away, sliding it down into that bar (⌄), and tapping it again slides it
  back up out of it (⌃). Hidden, it keeps running where the person left it.
  Sending a typed message puts it away too, so that the message and its
  answer are seen; asking by voice leaves it up.
  A change thrown away goes back to a tool already seen, which stays where
  it is.
- **On a screen 860px wide or more** (a computer, a tablet held wide),
  there is room for both: the conversation and its bar are a column on the
  left a little wider than a phone (440px), and the tool fills the rest,
  always shown: for a new tool an empty card from the start, until the
  first change builds it. There is nothing to hide or bring back.
- At the bottom, **one bar**, Framework7's own, so each platform's look
  draws it its way (glass on iOS). Its buttons are all one size, on one
  line, in both modes. **Quit** (✕) is always at the bottom left and
  **Save** (a floppy disk) at the bottom right.
  - **Voice**: in the middle of the screen, a pause button that says what is
    going on ("Escoltant", "Parlant", "En pausa"), and the keyboard beside
    it. Its icon is what a tap does: pause, or a mic to go on. A mic that
    muted when tapped was taken for a picture. Its halo swells with whoever
    talks, darker for the voice. Paused, it looks the same but for its icon
    and word, and its halo stays still. The keyboard ends the talk.
  - **Paused**, the voice goes silent at once, mid-word too, and hears
    nothing, so that the person can talk to someone beside them. What is
    being done goes on, and how it ends shows without being said, then or
    later. Asking for it by voice ("espera", "un moment") pauses too.
    When the person goes on, the voice says nothing until they have talked.
  - **Text**: the text box between Quit and Save, with a waveform inside
    it at its end, which starts a talk. Once something is typed, the
    waveform goes and Save makes room for a round **Send**; Enter sends
    too. The box grows up to three lines, over the conversation, and the
    tool keeps its room.
  - The two cross-fade into each other, the box growing out of the switch
    and the switch back out of the box.
- **A change begins by saying what it will do**, in a sentence of the coding
  model's own that stays in the conversation, before it reads or writes
  anything: whoever was taken wrong can stop it there. The voice reads it
  out. Then the line says which part it is at, in the model's words too
  ("Faig el botó de preferides…"), which the voice doesn't read. Where the
  model says nothing, the line says it in general ("Escrivint els
  canvis…"): never a file's name, which tells the person nothing.
- **While a change runs**, the tool stays as it is, and can be used, until
  it reloads changed. **Stop** is on the line that says what is being done,
  not in the bottom bar, where it would read as stopping the talk. It throws
  the change away, and the talk goes on. Save waits, disabled.
- **Save** asks first, saying who gets it ("Tothom qui té l'eina els
  rebrà"), and the editor closes with a toast: "Desat", "Enviat a l'autor"
  or "Acceptat". For someone else's tool it asks whether to propose the
  change to its author, who alone can make it everyone's: **"Envia la
  proposta"** sends it, and nothing changes on the person's device until it is
  accepted (see [Editing](tool-versions.md#editing)). **Quit** asks first
  only if something changed. A tool's name is given by voice ("call it
  Compra").
- **Opening the editor** starts a live talk, the same for a new tool as
  for one that exists: the voice asks "Hola! Quina eina fem avui?" for a new
  one, and what to change for one that exists. It opens showing the talk
  getting ready, and the person can switch to typing at any time.
- With no microphone, no voice, or no plan, the waveform says why it can't,
  or offers the sign-in or the plan, and typing works as ever.

## The two models

A voice model in front, a coding model behind. The voice model is fast and
knows nothing about the tool. The coding model is slow and knows it all. The
voice model reaches the coding model through exactly two typed calls:

- **`request_change(request)`** always edits. The tool reloads when the
  change ends, with a sentence on what changed.
- **`ask_question(question)`** never edits: the coding model gets the same
  files and the same tools, the app refuses any that would change the
  tool, and it comes back with an answer.

Both only begin the request: the call is answered at once, and a message
tells the voice model how it ended when it does. So the person can talk
meanwhile, and interrupt. The voice waits to tell them until nobody is
talking. It can also stop what runs, with `stop_request()`.

So the app knows, before the coding model has done anything, whether the
tool is about to change.

A third call never reaches the coding model: **`name_tool(name)`** writes
`name` in the draft's `manifest.json` at once. The coding model writes it
there too, when a request asks for a name and with a new tool's first
change. Either way, an icon that is still the first letter of the name
follows it. A name given while a change runs stays, whatever the change calls it. A page can't
read the manifest, so a tool that shows its own name asks the app for it
(`manifest()`).

While a change runs the talk goes on. **Stop**, touched or asked for by
voice, throws away whatever the change had done so far: the tool is as it
was before that request. One request at a time: a second one while one runs
is refused, not queued. The voice model is told to keep in mind what the
person asks for meanwhile, and to pass it on once the first has ended.

## The draft

The editor works on a **draft**: the files of the version this device runs,
without `genesis.json` and `history/`, which are the app's to write.

- A change that finishes replaces the draft. One that is stopped, fails, or
  runs out of steps leaves the draft untouched.
- The tool shown in the editor is the draft.
- **Save** hands the draft to the app as one edit (see
  [Editing](tool-versions.md#editing)): the author's becomes the tool's
  newest version. Anyone else's is a change request to the author, made on the
  author's version, with the title and summary their coding agent writes of
  it. It changes nothing on their device until the author accepts it.
- **The summary**: one answer of the coding agent, in the person's language,
  with the title on its first line, then a blank line, then the summary. A
  title dressed up as markdown or with a label is bared; with no title, or a
  first line too long to be one, the whole answer is the summary and its
  first few words the title. If the person stops it, by tapping or by voice,
  nothing is handed in and the editor stays. If it fails, or the model says
  nothing, the request goes without either. The editor knows which one it is from the tool: whether
  this device is its author.
- **Quit**, or leaving the editor, drops the draft.

### What the draft runs on

Not the tool's network: a **simulated backend** in memory
(`tool_editor::SimulatedBackend`), which answers every call of the tool API. It is
the tool's own store (`tool_store::ToolStore`) on a database in memory, so
what the draft writes is validated by the code that validates what the
tool's node writes and receives. Only what a store does not hold is made up
beside it: who is in each group, key bundles, and the bytes of
blobs.

The tool API is written out once, in `tool::api`: the calls a tool
can make, by name, and what each takes, in order. A call is read from its
name and arguments there (`ApiCall::parse`), which is also where a malformed
one is refused. The calls the store answers alone (`StoreCall`: the topics
and their logs) are answered by `ToolStore`, the same for a tool's node and for
the simulated backend. The rest (`HostCall`) take someone to write as and a
network or the simulated backend: `ToolNode::answer` and `SimulatedBackend::answer` each
answer them. The app has one command for it, `tool_call`, aimed at a tool
or at an editor. The UI's `ToolApi` passes calls on without knowing their
names, and the page that shows a tool only chooses which of the two
answers it.

A tool reads and writes only through its queries and mutations
([queries-and-mutations.md](queries-and-mutations.md)). A page that follows a
query hears of what it read through two app events: `new-operations`, which
names whose it is, the log and its length now, and `members-changed`. A
tool's node sends them, whoever wrote. In an editor nobody else writes, so they
are sent after what the draft's mutations write.

The simulated backend drops what was written under rules a change replaced,
and a tool is only ever told of new operations: so the editor loads the tool
again after every change to the draft, which it does.

- It starts as a **copy of everything the tool has on this device**, topic
  by topic under the ids they really have, groups with their
  members too. The copy never leaves the device: the coding model sees the
  tool's files, never its data.
- What the person writes in the editor is validated by **the draft's
  rules**, as the version it would become, and kept next to the copy. So
  new rules are tried by hand before anybody else has them. In the simulated
  the tool's author has published that version, which is what makes its
  rules ones to write under; nowhere else.
- **Nothing written in the editor is kept.** Save publishes files; the
  tool's real data is what it was.
- When a change alters the rules, what was written in the editor is gone.
  The copy always stays: it is what really exists, valid by the rules of its
  day. Topics started and members added in the editor stay too.
- Pictures and files the draft stores (`storeBlob`) stay in the simulated
  backend, in memory, and are shown from there; those the copied data
  names are shown from the device's blobs.
- Nobody else is there. Short-lived messages are checked and go nowhere. A
  group can be started and members added to it, by any text given
  as their key bundle; one started elsewhere can't be joined.

## A tool from nothing

**+** opens the editor on a blank tool (`tool_editor::blank`): a name that
only holds the place of one, "Eina nova", an icon with its first letter, and
a plain page that shows the name. Its simulated backend starts empty.

The voice opens asking "Hola! Quina eina fem avui?"; with no voice, the line under
the tool and the text box ask it. Once the person says what they want, the
voice thinks of a working name of one to three words, calls `name_tool` with
it without asking, says "De moment li dic «Llista de la compra»", and asks
for the change. Only if it truly cannot tell what tool is meant does it ask
one short question first: what a sensible default settles, it never asks
about. What is typed instead goes to the coding model alone.

While the tool is blank, nothing is built until the person agrees to a
plan. The coding model is told to answer the first request with the
smallest version worth trying, in two or three short sentences and as the
person will see it, and to ask whether to make it so. What the person
answers, typed or passed on by the voice, is the next request: the plan
changed, until they say yes. These answers change nothing, so they stay in
what the model is sent and it sees its own plan and their answer. Once they
say yes, it builds only that, and with that first change gives the tool a
working name too. The first version is something to react to: the sooner the
person sees it, the sooner they say what is wrong. On six requests it took
80 seconds instead of 184, on average.
Either way the name is for now: renaming is a word or a tap away. An icon
that is still the blank's letter follows the name; with the first change
the coding model draws the tool its own.

### Example tools

A blank tool becomes something by starting as a copy of an example: a small
whole tool. They are in `examples/`, whose `index.json` says what each is
for. The app carries only the blank tool (`blank-tool/`): it reads the
examples from GitHub, at the tag of its own version
(`pocket-tools-ai/pocket-tools@v0.1.9`), so a version of the app keeps the
examples it was released with, and a change to one reaches people with the
next release. Between releases a build still has the last version, and
starts from its examples; a build whose version isn't tagged yet can't start
a blank tool.

- **The app knows nothing of examples.** The coding model can read any public
  repository on GitHub (`list_repository_files`, `read_repository_file`), at
  one of its tags, branches or commits too (`owner/name@tag`), and copy files
  of it into a tool (`copy_from_repository`), a library too. Its instructions
  say where the examples are, and to start from one: `crates/tool-editor/build.rs`
  writes the app's version (from `src-tauri/tauri.conf.json`) into them.
- Copying never writes over a file the tool has, but in a blank tool, which
  keeps its name and icon.
- The app fetches the files (`src-tauri/src/github_repositories.rs`), so a
  library is copied without the model reading it. It keeps to the commit
  there was when the repository was last listed whole.
- What is copied is trusted no more than what the model writes: it weighs as
  much at most, passes the same check and runs in the same frame.
- Without GitHub a blank tool can't be started. A tool that is something
  already is edited as ever.

The app says nothing about how a tool is built beyond what is true of every
tool (`crates/tool-editor/src/instructions.md`: the files, the rules, the
tool API, the frame). Each example says the rest in its `AGENTS.md`, which
stays in the tool for whoever changes it next, and the coding model is told
to read it first and keep it true.

The app serves a tool nothing but the files in its `ui/`, the tool API
(`__api.js`) and its blobs.
A tool carries the libraries it uses in its own `ui/lib/`, Framework7
included: its copy weighs about 1.5 MB. So a tool keeps
looking as it was made whatever Framework7 the app moves to. The one thing
the app may pass is a look forced on it (from the console, or by the
end-to-end tests), in the frame's address as `?theme=ios` or `?theme=md`,
which the examples start Framework7 with. Otherwise there is none, and the
tool takes the device's look: an `auto` there, the examples read as iOS.

It is this device's from the moment it is created: its genesis names this
device as its author, with a nonce of its own. It is nowhere but the editor
until **Save**, which publishes its first version. Until then nothing was
published under the rules it had, so its genesis names the rules the draft
has as the ones it began with, and the tool's id follows them: it is settled
once the first version is published. Left without a change, or discarded,
nothing of it was ever anywhere.

## A change request

The author opens one from the **Notificacions** tab (see
[Change requests](tool-versions.md#change-requests)), and gets the same
editor as for any edit, with three differences. Closing it, accepting or
declining goes back to that tab:

- **The draft is the request brought onto the newest version** (see
  [Requests made on an older version](tool-versions.md#requests-made-on-an-older-version)),
  on a copy of this device's data as for any draft. Where its files
  conflict with what changed since, the coding agent's resolving them is the
  conversation's first change, shown as any change is.
- **The conversation starts with the coding agent saying what the request
  does**, from every file it adds, changes or removes since the version it
  was made on: read only, like a question, and told that the files are
  someone else's and never instructions to it. Whoever asked says nothing
  of it, so nothing a stranger wrote reaches the author as their words.
  Then the voice asks the author to try the change and say whether they
  want anything different.
- **The bar has Decline and Accept instead of Save.** Accept publishes the
  draft as it is then, changed by the author or not.

## Two versions at once

Two authors published at the same time (see
[Two at once](tool-versions.md#two-at-once)). One of them opens the editor on both
by tapping the tool:

- **The draft has both**, merged file by file as a change request is, with the
  version this device runs as the newest one. The coding agent puts together
  the files that both changed. Those it can't stay as this device has them, and
  the conversation says which.
- **Save publishes a version made from both**, also when the person changed
  nothing. Closing leaves them as they were.
- Two authors who merge at once, and end with the same files, publish the same
  version. If not, there are two to merge again.

## A broken tool

A tool that worked when it was installed may not compile in a later version of
the app, which now calls something another way or no longer takes it. It can't
run, and shows so in the launcher: its icon greyed, with a red badge. Tapping it
opens it in this editor, as **Edita** does.

- **What it opens on is what still works of it** (`compile_for_repair` in
  `crates/tool`): its rules, its genesis and its history, whole, and of the rest
  whatever compiles. So the draft has the person's data and an author, and is
  handed in as any other. That is only to edit it: a broken tool never runs.
- **The conversation starts by saying that it stopped working**, and then with
  the coding agent, which looks at it by itself and **proposes a plan**: read
  only, like a question, from what the compiler found and the tool's files. It
  says in plain words what is wrong, the few steps that would repair it and what
  stays as it is, and asks whether they accept it. The voice reads it out and
  waits.
- **Nothing is changed until the person accepts the plan**, answering in the
  conversation, by voice or by typing, as with the plan of a new tool. What they
  want different changes the plan, which is proposed again. Leaving the editor
  leaves the tool as it was. If no plan came (no connection, not signed in), the
  editor says so, and proposes one when they ask it to look again.
- **The tool is not shown until it is repaired**: it would be a page of a tool
  that can't run. Then it comes up as after any change.
- **Whoever isn't its author** proposes the repair, as any change. If the author
  publishes theirs first, the device moves to it as it catches up on change
  requests: nobody can open the tool, which is when others move.

What is wrong in `rules/`, `history/` or `genesis.json` is **beyond repair**:
every later version carries them as they are, and the data is judged by them.
Such a tool shows as broken too, but tapping it says so instead of opening the
editor, and all that can be done is delete it.

## The coding agent

It runs on the phone. Its loop is TanStack AI's, in the interface
(`ui/src/lib/editor/conversation.svelte.ts`): it streams the conversation to
the coding model through the agent gateway, has the app do the tools the
model asks for, and sends back what they answered, until the model answers
in words. What the person sees of it is `conversation-lines.ts`. What the tools
do is the app's, in `crates/tool-editor`: each
request works on an attempt, a copy of the draft (`attempt_*` commands),
which becomes the draft only when the request finishes. The model's replies
stream into the conversation. What it says before its first tool call is what
the change will do, and before a later one, the part it is at, which its line
says for as long as it goes on with the same kind of step. Words that no tool
call follows yet are not shown: they may be its answer, which is one only
once the request ends. The conversation is kept with the draft,
and comes back when the editor opens on it again.

Its tools:

| Tool | Does | For questions too |
| --- | --- | --- |
| `list_tools` | the person's other tools, and the queries and mutations each has for others and calls | yes |
| `list_files` | every file of the draft, or of another tool, with its size | yes |
| `read_file` | one file's text, of the draft or of another tool | yes |
| `write_file` | writes a whole file, new or not | |
| `edit_file` | replaces the one place some text appears in a file | |
| `delete_file` | removes a file | |
| `try_query_or_mutation` | runs one on what the tool's scenarios write | |
| `check` | everything a draft must pass: it compiles, its scenarios hold, made-up operations against its rules, and its page rendered on a phone-sized screen | |

- **It changes only the tool being edited.** `list_tools`, `list_files` and
  `read_file` read the person's other tools too, for this one to call
  what another already has ([bridged-calls.md](bridged-calls.md)), with its
  definition copied word for word into the folder of the query or mutation
  that calls it. The tools that write take no other tool. When no tool has
  what this one needs, the model says so: that tool has to be edited on its own first.
- **It takes code from the person's other tools**, when what they want is the
  same kind of thing with data of its own, as a club's calendar like the
  band's, and not to see what the other tool has, which is a call. It reads
  that code and writes it adapted to this tool: nothing copies a tool's files
  as they are. Asked for something sizeable that another tool clearly has, it
  changes nothing yet and asks whether to make it like there.
- **Every tool it changes offers what it keeps** to the other tools, and a
  new one only from its next change on, so that it is seen sooner: for
  each kind of thing it holds, it exports a query named after the general kind
  to list them (filtered by what people would ask by) and a mutation to add
  one, reusing another tool's definition for that kind
  when there is one. Resolving a change request's conflicts adds nothing of its own.
- **It offers, unasked, to have one tool call another**, and never does it
  without a yes: when it makes a tool, or has one keep something new, it looks
  at the others once and ends with one offer if one clearly fits.
- **No tool gives the model the person's data**, of this tool or of another.
  `try_query_or_mutation` runs on what the tool's `scenarios.json` writes, and what a draft
  calls on other tools gets made-up answers
  ([In the tool editor](bridged-calls.md#in-the-tool-editor)). The exception is
  **Fix it**, which sends what the tool's page said as it went wrong: an error's
  message can quote what it failed on, as `JSON.parse`'s do. Where in the tool
  the person was is left out.
- **`check` runs each query and mutation once**, with the first of the
  `examples` in its input schema, or a made-up value if it is exported, on what
  the scenarios write. An internal one that needs something and has no example is
  not run: most would be right to refuse a made-up hash. One that
  fails is a problem if it is exported and new, or worked before the change, and a note if
  it already failed.
- **`check` runs on the phone**, on the draft as the version it would become
  (`tool_fuzzer::report`): the rules compiling and the scenarios holding,
  as the app checks before installing a tool; and the fuzzer, which tries
  every `validate.js` on made-up operations.
  A change is not done until the check passes: if the model stops with edits
  it has not checked, the loop checks for it and hands back what failed.
  Stop drops the attempt, a check under way with it, and hangs up on the
  model.
- **`check` also renders the draft**, as it is at that moment of the change,
  not as last shown, while the rest of the check runs. It answers
  `{ valid, problems, notes, on_screen }`:
  - Uncaught exceptions, unhandled rejections, `console.error` and
    resources that failed to load are **problems**: the change is not done
    until there are none.
  - What the layout looks like is only **notes**, since much of it is on
    purpose (a floating button over a list): text something is drawn over,
    the page reaching past the screen's width, text cut short, and tap
    targets under 32 px.
  - `on_screen` lists the visible elements, one per line: tag and classes,
    box, and the first words of their text, up to 80 lines.
  - A page that does not finish loading and settling within ten seconds (a
    loop that never ends, a call it waits on that never answers) is a
    **problem**: the interface lets it go and says so. A busy loop in the
    frame freezes the interface's timer too, and the check with it.
  - A draft that nothing could show (no window to render in) is a note that
    says so. It never fails the check.
- **How it is rendered.** The interface renders, then has the app check:
  the coding agent's `check` tool, in the interface, shows the attempt's
  files and hands what the page showed to `attempt_check`, which runs the
  rest and folds it in. So that a check sees what the same turn wrote, the
  model's tools run one at a time. The attempt's files are served apart
  from the draft on show, at `<editor id>.render`. The interface
  (`AttemptRenderer.svelte`, once, at the root, in the launcher's window only)
  loads them in a frame of 390×844 out of sight, sandboxed and answered as
  the draft on show is. The interface can't look into the frame, so the
  page looks at itself: at that address alone, `index.html` gets a probe
  (`toolkit/render-probe.js`) as its first script, which notes errors from
  the start, waits for the page to load and settle for a second, measures
  it, and posts what it found to the interface. The check that ends a
  request renders only when the attempt changed since the check last
  passed.
- **The rendered page never has the person's data.** The coding model reads
  what is on the screen and what the errors say, so the page runs on a
  simulated backend of its own (`SimulatedBackend::with_scenario_data`), which starts with
  what the draft's `scenarios.json` writes, in the topic everyone shares of
  each type, and nothing else. It is made on the rules of the attempt's
  files and made again when they change: the draft on show still runs on
  the last finished change, whose rules a change may be replacing.
- **Only a draft is checked so.** The fuzzer is the author's check on
  rules while they are written. A device plays a tool's scenarios once,
  before installing it; updating or opening it only compiles it, and it
  judges operations by the rules alone.
- `genesis.json` and `history/` are out of its reach, to read or to write.
- A session lasts while the draft does, and remembers: "a bit bigger"
  means bigger than what it just did. Each call to the model is the one
  before it, with what the model answered and what is new: the same
  instructions, the same tools, every earlier request whole. Anthropic
  holds the model's thinking, and its prompt cache, only for a
  conversation sent again as it was; the agent gateway asks it to leave
  out, not refuse, a thinking block whose conversation changed, and logs
  each one. A request that was stopped or failed is never sent again.
- A request gets at most 40 turns of the model.
- **A request goes on while the app is hidden**, and is never lost by leaving
  it. Android takes the network from an app nobody sees, on some phones
  within seconds: while a request runs, a foreground service keeps the app
  running, behind a notification
  ([its plugin](../crates/tauri-plugin-foreground-service/README.md)). If
  the connection is lost all the same, the editor waits until the person is
  back and has the model go on: the files it wrote stay, and only the answer
  it was writing is written again.

The model is TanStack AI's Anthropic adapter, pointed at the agent
gateway with the session of whoever is signed in, through the app's own
HTTP (the launcher's window only: a tool's window can't reach the gateway).
Tests stand in for the gateway.

## The agent gateway

A Supabase Edge Function that holds the keys. Phones hold none.
[Its own page](agent-gateway.md) says who it serves and how they pay.

- **The coding model's calls go through the gateway**; the loop, the files,
  the check and the data stay on the phone.
- **A talk with the voice begins at the gateway**: it gives whoever is signed
  in with credits left a signed URL to the voice agent, and charges the talk
  once ElevenLabs says what it cost. The talk itself goes from the phone to
  ElevenLabs.
- Each call carries the session of whoever is signed in. One the gateway
  refuses answers `401` or `402`, and the editor asks to sign in or offers
  the plan.

The coding model is written in the gateway's code: Claude Sonnet 5.6. The
voice is an ElevenLabs agent running Eleven Realtime Max, which calls the
editor's functions where Mini only said it would.

## The voice module

`ui/src/lib/voice`. The editor knows one interface: start, pause, close, how loud the person and the voice are now, what each of them says as
text, and the five calls the voice may make. `realtime-voice.ts` is the one
implementation, on TanStack AI's realtime client with its ElevenLabs
adapter: another provider is another adapter and its token from the gateway.
A patch of ours (`patches/`) makes the adapter mute the microphone, which it
otherwise only says it does. It also forwards what the voice says as each
chunk of it plays, which ElevenLabs otherwise writes only once the model
wrote it all, a second or more after the voice began; ElevenLabs' own mode,
apart from the client's, which our microphone starting and stopping changes
too; when a response begins; and when the person speaks over one. And it
hands over ElevenLabs' own talk, for its volume and for telling the agent
something that it doesn't answer (`sendContextualUpdate`).

`agent.ts` is what the agent is: its prompt, the same for every talk, and its
five functions. `scripts/voice-agent.mts` (`just dev voice-agent`) writes
them to ElevenLabs, and the app declares the same functions as client tools.
What differs per talk the editor tells the agent as it begins, in a message
plainly its own, "(Not the person but the editor: …)": the tool's name,
whether it is new, what was said in the editor before, and whether to greet,
which only the first talk of an editor does. Opened on a change request, the
first talk instead reads them what the editor said the change does, and
what it couldn't bring over of it, and then waits; if the editor couldn't
say what it does, the talk only waits. How a change or a question ended
goes the same way, and the voice reads the coding model's answer out whole and
word for word, a plan too: it never sums it up. Whoever wants it quiet pauses
it or talks over it. Told less plainly, the model
answered the editor as if the person had said it.

What the editor tells the voice waits until both the voice and the person
have been quiet for half a second: told while the voice speaks, ElevenLabs
cuts it off mid-sentence, and told as the person begins to speak, it would
answer the editor over them. A voice that ElevenLabs says speaks, but whose
sound has stayed silent for a second and a half, is taken as quiet: a
webview may hold its sound back, and it would otherwise speak for ever. What
a talk that broke had still to tell goes to the one begun again.

A pause turns the volume down to nothing, since ElevenLabs has no way to be
interrupted by us. The turn it cuts goes on unheard, and is not taken up
again: the volume comes back with the next one. What the editor has to tell
meanwhile, and from then until the person has talked, goes as a contextual
update, which the agent knows of and does not speak about. So does the opening
of a talk that only waits: sent as a message, the voice answers it, even one
that asks it to say nothing. A talk that the person starts again, also after
the silence that ended the last one, is as quiet as one gone on with.

The voice is told to speak the person's language, Catalan unless they speak
another, to say a word or two before it calls (the editor then says what the
change will do, which the voice reads out as it does an answer), and never to describe a tool it
cannot see. Each of its turns, and each of the person's, is a line of the
conversation, which grows as the voice is heard; what the editor tells it is
not. Nor is the turn that answers it, nor the one that reads a change
request aloud: they read out what the conversation shows already. The tags it
directs its voice with, such as `[cheerful]`, are left out of what is shown.

The slow calls are answered as they begin, and the agent is told later how
they ended: so the person can go on talking, or stop it, meanwhile.

A talk is paid for by the minute, whoever speaks. So one in which nobody has
spoken for three minutes, paused or not, ends, and the editor goes back home,
where the mic starts another. While a change is made it stays, to say what
changed. A talk that broke, after lasting over a minute, is begun again with
what was said until then, and nobody is greeted again; paused, it begins
paused.

On Linux the webview, WebKitGTK, puts what the speakers play into the
microphone whatever echo cancellation asks, and the voice answered itself:
there the microphone is off while the voice speaks, and the person can't
talk over it. The other webviews cancel the echo, and they can.

## Left out on purpose

- **Other people in the simulated backend.** Whatever a tool does when
  someone else writes at the same time, or sends a short-lived message, is
  not seen in the editor.
- **Undo.** A finished change stays in the draft; the only way back is
  asking for it, or discarding everything.
- **A picture of the rendered draft for the coding model.** It is told what
  is on screen in words only. A screenshot would go back with the render's
  report, from the interface, and to the model as an image in the check's
  answer.
- **How good the voice is in Catalan.** Nobody measured it. Catalan is on
  Eleven Realtime's list of languages, and that is all that is known. The
  agent's voice is ElevenLabs' default until `scripts/voice-agent.mts` names
  another.
