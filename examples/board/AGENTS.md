# This tool is a board of cards

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Columns side by side with cards in them, shared by everyone who has the tool. Two
public topic types.

`topic('board')`, one for the whole tool. A column is `todo`, `doing` or `done`, which every
board has without anybody writing them, or the hash of an `add-column`:

- `add-column` `{ name }`: it goes after the others.
- `edit-column` `{ column, name, after? }`: `after` is the `edit-column` it was changed from.
- `remove-column` `{ column, cardsTo, moveBy }`: its cards are in `cardsTo` from then on,
  with `moveBy` added to their position so that they come after those there. So are
  those that someone who had not seen it puts there later.
- `add-card` `{ title, column, position }`.
- `edit-card` `{ card, title?, notes?, person?, due?, done?, after? }`: only what changes, and `null`
  for what is taken away. `person` is the id of who does it, and `due` a day, `2026-03-14`.
- `move-card` `{ card, column, position, after? }`.
- `remove-card` `{ card }`.

`card` is the hash of the `add-card`, and `after` that of the last `edit-card` or `move-card` of the
same card that whoever writes had seen. Anyone may change or remove anything, as on
a board on the wall.

A `position` is any number: cards go from the lowest to the highest, and by hash if
two have the same. Nothing is ever numbered again.

What goes into the column `done` is done, and what is taken out of it is not:
that is worked out, not written, and the switch on the card's page has the last
word. A renamed `done` is still `done`.

`topic('profiles')`, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

`queries/columns` works out the columns with their cards, and all the rest starts from it. Each
thing a person does is a mutation, such as `move-card` or `rename-column`.

Other tools reach the cards as tasks, each by the hash of its `add-card` as `id`:
`manifest.json` exports `queries/tasks`, which lists them, done or not, `queries/events`, those
with a day, and `mutations/add-tasks`, which adds cards to the first column. Columns and who
does each card stay in the tool: another tool has nothing to do with them.

In `ui/`, `board.js` works the columns out and says where a card goes,
`board-page.js` and `card-page.js` are the two pages, `carrying.js` moves a card with the finger,
`edited-in-place.js` saves what is changed where it is read, `one-line-form.js` is the form
for a new card or column, `menu.js` each platform's menu, and `days.js` how a day is said.

**In a clone.** A clone starts empty. When whoever cloned it opens it, `mutations/bring-in` asks the
tool it was cloned from for the columns and the cards, with their notes and days, with
`queries/export-board`, whose definition is also in its `external-queries/`. The app asks the
person first. Who does each card stays: they may not be in the clone.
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
  `const columns = await follow(context, 'columns')`, which waits for what the device has, then
  reads `columns.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/card/${card.hash}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.card`). A popup is a route too.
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

- **An order that several people change at once** (`placeIn`): a card moved gets a
  position between those of its new neighbours, so one operation is enough and no
  other card changes. It is not the very middle but near it at random, so that two people
  who put a card in the same place at once leave room between them. About fifty in a row
  in the very same gap would use up its decimals.
- **Carrying with a long press** (`carrying.js`): it knows nothing of the data, and only says
  over what the card is. The board draws the empty place there (`carried`), and the
  card itself stays in the page, hidden, or a phone would stop telling about the finger.
  At a side it turns to the next column, and near the top or bottom it scrolls.
- **What was let go stays there while it is written** (`dropped`): until the card comes back
  with another `lastMove`, or it could not be saved. It is the one thing shown that
  is not in the operations yet.
- **The same without carrying**: the row `Columna` of a card's page moves it to the top, the
  bottom or another column, for who cannot do a long press.
- **Things that are there without anybody writing them** (`queries/columns`): the first three
  columns have fixed ids, so two people who open an empty board at once do not make six.
- **Removing what has things inside**: the operation says where they go, instead of
  moving them one by one, and what arrives late follows. Two people who remove the last two
  columns, each into the other, leave one.
- **Changed where it is read** (`editInPlace`): each field has the `name` of what it changes. Leaving
  it saves it, and Enter where there is one line. What is being typed is never written over,
  stays if it could not be saved, and what is `required` and left empty goes back.
- **Columns that scroll by themselves**, sideways with the browser's `scroll-snap`. `+` adds to the
  one in view, and the form says which.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks before the first card someone adds or takes on, never only to look, and goes on without.
  `refreshMyProfile` copies again each time the tool opens. Show people with
  `avatarOf` and `nameOf`, which says "tu" for this person and tells apart
  two with the same name.
- **Days are text**, compared and sorted as they are. A `Date` is only for the
  screen, inside `days.js`: never `toISOString()`, which can give the day before.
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
- **A form of one line** is a `sheet` over the keyboard on Android, and a popup on iOS with
  `Cancel·la` and `Desa` in its bar. `Desa` is disabled until there is something to save, and
  what was typed is not thrown away without asking (`confirmDiscard`). Its title says what is
  new (`Targeta nova`), not `Afegeix`.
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
