# Identity

Who the person is, the name they go by and their picture, is in a tool: the
**identity tool**, in `identity/`. Other tools ask it with a bridged call
([bridged-calls.md](bridged-calls.md)), which the person allows like any other.

## What is special about it

It is a tool like any other to the runtime's networks, versions and calls. The
app treats it differently in four things:

- **The app makes it**, from the files in `identity/`, the first time it opens
  (`create_identity_tool_once`). The person's device is its author, as of any
  tool they make, and the app never changes its files again: a later version of
  the app with other files in `identity/` leaves the ones already made alone.
- **It has no page.** The app has the form for the name and the picture
  (`ui/src/pages/Identity.svelte`), and writes them to the tool
  (`save_identity`). The first time, the form comes before the launcher, until
  there is a name, and a link that opened the app waits for that too. Later it
  opens from the account page, where another page has a switch for each tool that
  asked to see it (`identity_permissions`).
- **It is not in the launcher.** `InstalledTool.isIdentityTool` tells it apart.
- **It can't be uninstalled**: the form would have nowhere to write.

The app writes `set-identity` in the private group of type `identity`, and reads
the last one: the name by itself, since the first screen waits for it, and the
picture apart, since it takes being in the private group again. Saving says what
becomes of the picture (`AvatarChange`), so one that could not be read stays.

The tool has one language (see [translations.md](translations.md)), since the app
never changes its files again. The interface shows its own name for the tool and for
what it gives (`bridged-call-title.ts`).

Which tool it is, `SetIdentityTool` says in the personal space.

## Its data is private

It has one topic, private, with only the person in it. Nothing of it here is in the
open: the relay has it encrypted, the picture too.

## How a tool uses it

A query or a mutation of its own has the definition in
`identity/queries/identity/definition.json`, word for word, in its
`external-queries/`, and calls `ctx.queryTool('identity', {})`, which gives `{ name, avatar }`: `avatar` is a JPEG in
base64, or missing.

The app itself copies both, in the open, to the tools the person shares as their
author (see [Authors](tool-versions.md#authors)).

What the others in a tool see is **the tool's own copy**, an operation in one of
its topics that names the picture's blob: nobody else can read the identity
tool. The tool keeps the copy up to date. Each time it opens it asks again, and
writes only if the name or the picture is not the one in its copy: `storeBlob`
gives the same hash for the same picture, outside private groups.

- A tool asks the first time the person does something others see, not only to
  look. One where people have to find each other, such as a chat or a game,
  asks when it opens.
- Without permission it lets them write a name by hand.
- Taking the permission away stops the updates; the copy stays.
- A copy is as old as the last time the tool was opened.
