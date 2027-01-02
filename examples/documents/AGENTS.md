# This tool is a document editor

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Documents that several people write at once. Three public topic types:

`topic('documents')`, one for the whole tool, with which documents there are:

- `add-document` `{ after? }`: anyone starts one. It has no title yet.
- `rename-document` `{ document, title, after? }`: anyone names it.
- `describe-document` `{ document, beginning, after? }`: how its text begins now,
  for the list, which cannot open them all.
- `remove-document` `{ document }`: only who started it may.

`document` is the hash of the `add-document`, and `after` that of the latest
operation of the topic, of any document, that whoever writes had seen. So the last
document that changed is always the last here, and the first in the list.

`topic('document', documentHash)`, one per document, with its text:

- `change` `{ update }`: what someone wrote, a Loro update in base64. Only what is
  theirs, and all of theirs since their `change` before.
- `sum-up` `{ text, edits }`: all of the text without formats, up to 50,000
  letters, and how many edits (`doc.opCount()`) it has in it. It may have a Loro
  snapshot in `blobs`.
- `typing` `{ update?, caret? }` is a short-lived message: what is being typed before it is
  saved, and where, a Loro cursor in base64, empty at the start of the text.

`topic('profiles')`, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

In Loro, a document is one text, `body`, with the marks `bold` and `italic` on letters, and
`line` (`heading`, `bullet`, `todo`, `done`) on the line break that ends a line. The last line has
no break and so is always plain: making a list of it adds one after.

`queries/all-documents` gives the titles and how each begins. The text is merged in the page,
where Loro is: `logs-of` says how much is saved, `saved-in` gives part of it, and the mutations
`save-change` and `sum-up` write it.

`manifest.json` exports `queries/documents`, with the text of the `sum-up` that has the most
edits: what was written in the last seconds, or by two people without a connection, is there
once someone writes in that document again. Nothing that adds one is exported: its text needs Loro.

In `ui/`: `app.js` has the list; `document-page.js`, a document, its title and the
bar of formats; `text-editor.js`, writing in the page; `lines.js`, the text as elements and back;
`shared-text.js`, Loro, and how the text is saved and sent, with `saved-changes.js`, how it is read,
and `differences.js`, what changed of it; `others-carets.js`, where the others
write; `documents.js`, what the operations of the first topic add up to.

**In a clone.** A clone starts empty. When whoever cloned it opens it, `ui/bring-in.js` asks the
tool it was cloned from for the documents, with their text and formats, with
`queries/export-documents`, whose definition is also in the `external-queries/` of `queries/in-the-original`. The app asks the
person first. What was deleted and who wrote each thing stay.
In a tool of your own, give it a name and a description of its own, the same in both places: with
these, it would ask every other tool that started from this example. Once people have it, never change
them, or the clones there are no longer find it. When there is something new to keep, export it
too, if it is as useful with other people or alone.

## How it is built

Framework7's core, with nothing on top, loaded as the global `Framework7` from
`lib/`. Never edit the files in `lib/`; add your own beside them.

- **A component for each screen**: a function given `props` and a context, that
  returns the function that draws it with `$h`. What is in `${…}` is always text,
  never markup. Docs: https://framework7.io/docs/router-component
- **`follow` for the data** (`lib/queries.js`). A component asks for what a query gives,
  `const documents = await follow(context, 'all-documents')`, which waits for what the device has, then
  reads `documents.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/document/${document.hash}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.document`). A popup is a route too.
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

- **A library in WebAssembly** (`lib/loro/`): Loro 1.21.3, MIT, the `web` build of the npm package
  `loro-crdt`. Its default export loads the `.wasm` beside it, once, when the first
  document opens. Docs: https://loro.dev/docs
- **Data that merges by itself** (`shared-text.js`): operations carry a CRDT's updates, and any order
  of them gives the same text, so here `operationsInOrder` is not needed. Each update
  has only one's own edits (`updates-in-range`), for everybody else's are in their logs. Rules cannot
  look inside: what is no update of Loro's is left out by `importBatchDetailed`, and `lines.js`
  draws only the marks it knows, with `createTextNode`.
- **Saving as one writes**: every second, not every letter. If it fails it is said once and
  tried again until it is saved, even after leaving the document.
- **A long log that opens fast** (`saved-changes.js`): every hundred changes a `sum-up` names a snapshot, a blob.
  Whoever opens reads each log from its end only until what the snapshot has. The snapshot is a
  shortcut: if it has not arrived, all the changes are read.
- **Short-lived messages before the saved ones**: letters show as they are typed. One that
  is lost, or longer than the 4 KB a message may weigh, comes with the next `change`.
- **The browser edits, and then the page is read** (`text-editor.js`). Typing, correcting, deleting and
  `execCommand` change the page; `takeFromPage` reads it whole, tells Loro only what is
  different, and `drawLines` leaves the page as it should be. A new button does the same: change the
  page, then `takeFromPage`. Do not work from `keydown`: Android's keyboards do not say
  what they do in it. While they compose a word (`isComposing`) nothing touches the page,
  and what others write waits.
- **Framework7's text editor, only its looks**: `text-editor` has its classes, but is not
  created, for it would keep an HTML of its own.
- **Carets that stay in their place**: `cursorAt` gives which letter one goes after, and
  `positionOf` where that is once others have written.
- **Undoing only one's own**: Loro's `UndoManager`, instead of the browser's.
- **Topics this device keeps up with** (`queries/all-documents`): only those it has opened. It opens every
  document's, so that they can be read without a connection and by other tools.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks before the first thing others see, starting a document or touching
  one to write, never only to look, and goes on without.
  `refreshMyProfile` copies again each time the tool opens. `nameOf` says "tu" for this
  person and tells apart two with the same name.
- **A title is changed where it is read** (`#title`): touching it is enough, and
  Enter or leaving it saves it. What is being typed is never written over, and
  stays if it could not be saved.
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
