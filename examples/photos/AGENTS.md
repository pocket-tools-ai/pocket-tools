# This tool is shared photo albums

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Photo albums, each readable only by the people in it. Three topic types:

`albums`, private, one per album, made with `createSpace`:

- `name-album` `{ name, after? }`: anyone in it names it, first of all whoever
  starts it. `after` is the `name-album` it was changed from.
- `add-photo` `{ taken }`, with exactly two `blobs`: the photo, its long side at
  most 1600 pixels, and a square thumbnail of 400. `taken` is when, as the clock
  where it was taken said, `2026-03-14T10:22:05`.
- `remove-photo` `{ photo }`: only the photo's author may.
- `tell-membership` `{ member, isIn, after? }`: written by who leaves, before going, and
  by whoever adds them again. Who is in is what `getMembers` says; this
  tells it to a device that opens again on an album it left. `after` is the last one about the same person.

`topic('people')`, public, one for the whole tool:

- `introduce` `{ bundle }`: what others need to add someone to a private topic
  (`myKeyBundle()`). Written again when it changes.
- `invite` `{ album, member }`: `member` is being added to that album, so their
  device joins it. Anyone who has the tool sees who invited whom, never what
  the album is called or has.

`topic('profiles')`, public, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

Everyone in an album is added with `manage`, so that anyone can add more people and
no album depends on who started it. The app would let them remove others too,
which this tool does not offer.

`queries/all-albums` gives the albums with their photos and who is in, and `bundles` who can be
added. Each thing a person does is a mutation, such as `add-person` or `leave-album`.

`manifest.json` exports `queries/photos`, the thumbnails of the albums the person is in, and
`queries/albums`. Nothing that adds a photo is exported: it is given files, which only a page has.

In `ui/`: `albums.js` works the albums out and starts, joins and leaves them,
`people.js` has who can be added, `uploads.js` the photos on their way, `pictures.js`
makes them smaller and shows them, `days.js` when they were taken, and
`editable-name.js` a name changed where it is read. The screens are `app.js` (the
albums), `album-page.js`, `photo-viewer.js`, `people-page.js` and `people-popup.js`.

## How it is built

Framework7's core, with nothing on top, loaded as the global `Framework7` from
`lib/`. Never edit the files in `lib/`; add your own beside them.

- **A component for each screen**: a function given `props` and a context, that
  returns the function that draws it with `$h`. What is in `${…}` is always text,
  never markup. Docs: https://framework7.io/docs/router-component
- **`follow` for the data** (`lib/queries.js`). A component asks for what a query gives,
  `const bundles = await follow(context, 'bundles')`, which waits for what the device has, then
  reads `bundles.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/album/${encodeURIComponent(topicId)}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.topicId`). A popup is a route too.
- **`lib/screens.js` for what every screen needs**: `startApp` with the routes, `write` to
  run a mutation, which says it when it fails, `toast`, `confirmDestructive`, `confirmDiscard`,
  `emptyScreen`, and the classes of the bars. `lib/look.css` is what every tool's look has in common.

What to keep to:

- **The order is `operationsInOrder`'s, never `timestamp`'s.** A phone's clock can be wrong,
  and its owner can set it. It gives operations after those before them in their
  author's log and after those their payload names by hash. So one pass is enough
  to work things out, and an operation that must come after another names it.
- **Follow queries at the top of a component, never inside the function it
  returns**, which runs on every redraw. Draw only from `.value`s and props; what
  is only of the screen is a `$ref`.
- **Handlers only run mutations**, one for each thing the person does. The screen changes
  when a query gives something else, never by hand.
- **Writing takes time and can fail.** A second tap meanwhile does nothing, what
  was typed stays if it fails, and the person may have gone elsewhere by the
  time it ends (`leaveIfStillHere`).
- **What a link names may be gone.** Say so, never show an empty form for it.
- **Escape what people typed before it goes in a dialog or a toast**
  (`escaped`): those take markup, and would run it.
- **Name a component's props in one lowercase word**: Framework7 lowercases
  those given as `<${Row} item=…>`. The ones from a route stay as written.
- **Give every row of a list a `key`**, the hash of what it shows. An input's
  `value` is worked out once, before the function that draws, so that a redraw
  never writes over what is being typed.
- **Rules check what they refer to** with `ctx.get`, which gives an operation of
  the same topic, never `null`, and compare authors when only the author may.
  Anyone can write what the rules accept.
- **`scenarios.json`** says what each rule must accept and refuse, and the app
  plays it before installing the tool. Add steps for every operation type.
- `lib/sandbox.js` loads before Framework7, which would not start without it.
  `alert()`, `prompt()` and `confirm()` do nothing: ask with `$f7.dialog`.
- **The name of a page about one thing is that thing's** (`detail-title`): whole
  over the page, however long, and in the bar once it has scrolled away.
- **What can fail in normal use is caught where it is done, and said**: a write, a call to
  another tool, a picture not here yet. Only that: a mistake in the code must
  come out, for the app offers to fix what nothing caught. So never a
  `catch` that says nothing.
- Keep the loading screen (`#loading`), and start with `startApp`: it takes that away, and
  makes `#add-button` offer the app to whoever opens the tool's link without it. So show that button to them too.

Patterns this one shows, to reuse:

- **Private topics whose number is not known beforehand** (`albums.js`): one query gives
  all of them, followed while the tool is open, since the first page shows them
  all. A component calls `redrawWithAlbums(context)` and draws from `shownAlbums()` or
  `albumOf(topicId)`.
- **Adding someone to a private topic** (`addPeople`): `invite` in public, then `addMember`
  with their bundle, last, so that whatever fails can be tried again whole. A bundle
  runs out, and the person is told who was left. One that is someone else's
  is refused.
- **Leaving a private topic** (`leaveAlbum`): said in it before going, since nothing can
  be written after, and taken back if going fails.
- **Blobs of a private topic** are stored for it, `ctx.storeBlob(…, { topic: album })`, or the
  operation that names them is refused.
- **Many files at once** (`uploads.js`): one at a time, going on whatever page is
  open, with how many are done. What is no picture is said, and what could not
  be saved is offered again.
- **Two sizes of each photo**: a grid of hundreds loads only thumbnails, and those
  only as they come into view.
- **A blob arrives after the operation that names it**: `thumbnailOf` shows an icon and
  the viewer a spinner, and `loadAgainInAMoment` asks again.
- **When a photo was taken** (`takenAt`) is what the camera wrote in the file, read as
  text; without it, the day of the file.
- **Framework7's photo browser** (`photo-viewer.js`): a bar of our own, filled as each
  photo comes in, with the button to delete only on one's own.
- **Camera or gallery**: an iPhone asks by itself; on Android the + opens into both,
  a `fab` with `fab-buttons`, and the camera's is an input with `capture`.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks on opening, since nobody can add who has not said it.
  `refreshMyProfile` copies again each time the tool opens. Show people with
  `avatarOf` and `nameOf`, which says "tu" for this person and tells apart
  two with the same name.
- **A name is changed where it is read** (`editableName`): touching it is enough, and
  Enter or leaving it saves it. What is being typed is never written over, and
  stays if it could not be saved.
- **`scenarios.json` cannot name blobs**, so it has no `add-photo` that is accepted, nor a
  `remove-photo`: `check` notes both as never accepted, and that is as it should be.
- **What two need is a query**: there is no `import` in `queries/` and `mutations/`, so what
  several start from is a query of its own, which they call with `ctx.query(…)`.

## The look: each platform's own

By default the tool follows each platform's own guidelines: Material's on Android
(https://m3.material.io) and Apple's on an iPhone
(https://developer.apple.com/design/human-interface-guidelines), light or dark as the
phone is. Leave them only where the person asks for something else, or where what
the tool is asks for a world of its own, such as a 3D game; and even then only
there: choosing who to play with, its dialogs and its lists stay native.
Framework7 does it as long as the screen is made of its components, with their
documented classes: https://framework7.io/docs/. Do not make your own buttons,
lists, bars or controls, nor restyle its. Before writing a style, look for its
class for it: `block-title-large`, `media-list`, `preloader`, and the ones for
space and place (`margin-top`, `padding-horizontal`, `display-flex`,
`justify-content-center`). `style.css` is only for what it has nothing for:
colours come from its variables, and the tool's accent from
`colors: { primary }` in `new Framework7`.

- **Bars.** The first page has `firstNavbarClass`, a large title on iOS; the
  others `navbarClass`. On iOS a word and an icon go on opposite sides of the
  bar, never in one group.
- **Adding** is a `fab` on Android and a `plus` in the bar on iOS
  (`$theme.md`, `$theme.ios`).
- **A form of one line** is a `sheet` over the keyboard on Android, and a popup on iOS.
- **A longer form is a popup** with `Cancel·la` and `Desa` in its bar on both, `Desa`
  a filled round button on Android and a word on iOS,
  disabled until there is something to save, and a question before throwing
  away what was typed (`confirmDiscard`). Its title says what is new (`Tasca nova`), not `Afegeix`. Its list is `list-strong-ios inset-ios`. What is wrong is
  said under the field (`item-input-error-message`), not in a toast.
- **What a swipe or a long press does can be done with a button too**: on iOS an
  `ellipsis` that opens `$f7.actions`, on Android a `more_vert` with a menu at the
  button (`$f7.actions` with `forceToPopover`), never a sheet from the bottom. Uncovering buttons with a swipe is only for iOS.
- **Buttons say what they do** (`Esborra`, never `D'acord`), in red and asking
  first when it cannot be undone.
- **A screen with nothing yet** says what to do, in the middle under an icon
  (`.empty`), never as a line of text at the top.
- **What is tapped is at least 48px**, and what people wrote can be read whole.
- **Beside anything that comes and goes, choose by `$theme`**, not with
  `if-not-md` and `md-only`: Framework7 takes those out of the page once it
  opens, and redrawing next to one that is gone breaks. What replaces something
  else in the same place has its own `id` or `key`.
- Icons are one per theme, by their name in the font: `f7-icons if-not-md`
  (https://framework7.io/icons/) and `material-icons md-only`
  (https://fonts.google.com/icons). Alone in a button, it needs an
  `aria-label`. Rows have `no-chevron` on Android.
- `style.css` is for what Framework7 has no component for. Keep what it has:
  each rule says what it is for.
