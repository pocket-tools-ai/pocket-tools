# This tool is a whiteboard

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Boards that everyone draws on together, live. Two public topic types:

`topic('boards')`, one for the whole tool, with every board and what is on it:

- `add-board` `{}`: anyone adds one. It has no name until someone gives it one.
- `rename-board` `{ board, name, after? }`: anyone. `board` is the hash of the
  `add-board`, and `after` the `rename-board` it was changed from.
- `remove-board` `{ board }`: only the board's author may.
- `add-stroke` `{ board, color, width, points }`: `color` is a name (`ink`, `red`…),
  `width` 30, 70 or 160, and each point `[x, y]`, or `[x, y, pressure]` from a pen,
  pressure from 0 to 100. All are whole units of the board: ten are a pixel at
  the zoom a board opens with, and an empty one opens with 0, 0 in the middle.
- `erase-strokes` `{ board, strokes }`: the hashes of up to 500 of them, anyone's.
  One pass of the rubber is one, and so is emptying the board unless it has more.
- `undo` `{ action }`: takes back an `add-stroke` or `erase-strokes` of one's own.
- Short-lived: `drawing` `{ board, color, width, start, from, points }`, up to twelve
  times a second while a stroke is drawn. `start` is its first point, which says
  which stroke it is, and `from` how many points came before these.

`topic('profiles')`, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

The first screen is the boards, each with a small picture of itself, since there
are several and a drawing is found by how it looks. A new one opens at once.

In `ui/`, `boards.js` works the boards out and writes, `board-page.js` is the screen
of one, `fingers.js` tells drawing from moving, `strokes.js` has the shape of a
stroke, `view.js` what part of the board is seen, `paint.js` draws on a canvas,
`live.js` sends and hears what is being drawn, and `menu.js` opens the menu.

`queries/all-boards` works out the boards with what is on them, and `board` gives one. Each thing
a person does is a mutation, such as `add-stroke` or `undo`. `manifest.json` exports
`queries/drawings`, which lists the boards.

**In a clone.** A clone starts empty. When whoever cloned it opens it, `mutations/bring-in` asks the
tool it was cloned from for the boards, with their drawings, with
`queries/export-whiteboards`, whose definition is also in its `external-queries/`. The app asks the
person first. Who drew each stroke stays.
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
  `const allBoards = await follow(context, 'all-boards')`, which waits for what the device has, then
  reads `allBoards.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/board/${board.hash}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.board`). A popup is a route too.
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
- **What can fail in normal use is caught where it is done, and said**: a write, a call to
  another tool, a picture not here yet. Only that: a mistake in the code must
  come out, for the app offers to fix what nothing caught. So never a
  `catch` that says nothing.
- Keep the loading screen (`#loading`), and start with `startApp`: it takes that away, and
  makes `#add-button` offer the app to whoever opens the tool's link without it. So show that button to them too.

Patterns this one shows, to reuse:

- **What is still being written shows already** (`writeShowingIt`): a line that went
  away as the finger lifts would blink. It counts as done until `queries/board`
  has it, or goes if it fails. This is
  only for what is drawn by hand: elsewhere handlers only write.
- **Undoing is an operation about another**, left out before anything else is worked
  out. So undoing an erasure gives the strokes back, and two quick taps undo two
  things, since the second waits for the first to be written.
- **Emptying names what there was**, never "everything until now": what someone
  draws at that moment stays, whatever the clocks say.
- **Seen while it is drawn** (`live.js`): short-lived messages carry only the new
  points, no more than fit in one, and the operation that starts at the same point
  takes their place. One lost is a corner cut until then, and who stops sending
  goes after a moment.
- **One finger draws and two move** (`fingers.js`): the first of two starts a
  stroke, which goes away if the other one comes before anybody was told of it.
- **Two canvases**, one over the other: what is drawn is not drawn again for each
  point of what is being drawn. Each is painted once a frame at most, and only
  when something changes.
- **Few points** (`simplified`): only those that change the shape, with a curve
  through them. The same curve is a path for the canvas and for the small SVGs of
  the first screen.
- **Colours have names, not values**: `style.css` gives each two, so black ink is
  white in dark.
- **All boards are in one topic**, so that the first screen can show them and rules
  can check what they name. For drawings of many thousands of strokes, give each
  board a topic of its own.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are, over the board while they draw. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks after the first stroke, never only to look, and goes on without.
  `refreshMyProfile` copies again each time the tool opens. Show people with
  `avatarOf` and `nameOf`, which says "tu" for this person and tells apart
  two with the same name.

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
