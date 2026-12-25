# Identity

Who the person is, the name they go by and their picture, is in a tool: the
**identity tool**, in `identity/`. Other tools ask it with a bridged call
([bridged-calls.md](bridged-calls.md)), which the person allows like any other.

## What is special about it

It is a tool like any other to the runtime's networks, versions and calls. The
app treats it differently in four things:

- **It comes with the app**, which installs it when it starts, and publishes
  the files it carries as a new version when they are not those it runs
  (`install_or_update_identity_tool`). Each device is the author of its own.
- **It is filled in before anything else.** The first time, the app shows it
  instead of the launcher until there is a name. A link that opened the app
  waits for that too.
- **It is not in the launcher.** It opens from the account page, behind the
  person's picture. `InstalledTool.isIdentityTool` tells it apart.
- **It can't be uninstalled.** What anyone changes in its files is gone the next
  time the app starts, which its `AGENTS.md` tells the coding agent.

Which tool it is, `SetIdentityTool` says in the personal space.

## Its data is private

It has one topic, private, with only the person in it. Nothing of it is in the
open: the relay has it encrypted, the picture too.

## How a tool uses it

It has the definition in `identity/functions/identity/definition.json`, word for
word, in its `external-functions/`, and calls
`callOne('identity', {})`, which gives `{ name, avatar }`: `avatar` is a JPEG in
base64, or missing.

What the others in a tool see is **the tool's own copy**, an operation in one of
its topics that names the picture's blob: nobody else can read the identity
tool. The tool keeps the copy up to date. Each time it opens it asks again, and
writes only if the name or the picture is not the one in its copy: `storeBlob`
gives the same hash for the same picture, outside private topics.

- A tool asks the first time the person does something others see, not only to
  look. One where people have to find each other, such as a chat or a game,
  asks when it opens.
- Without permission it lets them write a name by hand.
- Taking the permission away stops the updates; the copy stays.
- A copy is as old as the last time the tool was opened.
