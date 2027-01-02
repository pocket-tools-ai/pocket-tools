# This tool is a game in turns

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Battleship for two, on 8 by 8 cells, with ships of 4, 3, 3 and 2 that never touch. One
shot each. Three topic types:

- `topic('profiles')`, public, one for the whole tool:
  - `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
    someone is in the app, or a name they wrote. The latest one counts.
- `topic('pair', keyOfPair(one, other))`, public, one for every two people, with all they
  have played with each other. Cells are 0–63, left to right and top to bottom.
  - `start` `{ fleet, after? }`: proposes a match. `fleet` is the promise of where its
    author's ships are: the SHA-256 of them and a random salt (`queries/promise-of`). `after`
    is the last answer of the match before; the first match has none.
  - `join` `{ after, fleet }`: the other's promise, `after` the `start`. Whoever joins shoots first.
  - `shoot` `{ after, cell }`: `after` is the `join`, or the answer its author has just given.
  - `answer` `{ after, result }`: `water`, `hit` or `sunk`, `after` the shot. Its author shoots next.
  - `reveal` `{ after, ships, salt }`: once a fleet is sunk, both say where theirs was,
    `after` the last answer. `ships` are four `{ cell, vertical }`, in the order of `SHIP_LENGTHS`.
- `fleets`, private, a topic of the person's own (`createSpace`) that nobody is added to:
  - `keep-fleet` `{ fleet, ships, salt }`: what they promised and what it stands for,
    written at once with the `start` or the `join` that promises it.

Who won, the score and who cheated are worked out, never written. A cheater loses.

In `ui/`, `fleet.js` knows where ships fit, what a shot does and what a promise is, and
`matches.js` what the operations of two people amount to: neither touches the page
nor the API. `my-fleets.js` keeps this person's ships, and `my-matches.js` follows and writes
their matches. `app.js` has the list and choosing someone, `match-page.js` a match,
`place-ships.js` the ships before it, and `board.js` draws every board.

The first screen is the matches: first those someone has started and this person
has not joined, then those waiting for them; + chooses someone for another. Two people have one match at a time.

`queries/matches-with` works out the matches with another person, `my-fleets` where this
person's ships are, and `owed-to` what this device has to write by itself for a match to go on.
`promise-of` is the hash of a fleet, which the others call. The mutations are what a person
does, `play-with` and `shoot`, and `write-what-is-owed`. `manifest.json` exports
`queries/games`: with each of the others, whether each match is over and who won once it is
checked, or whose turn it is. Matches are only made by playing, so nothing that adds one is exported.

## How it is built

Framework7's core, with nothing on top, loaded as the global `Framework7` from
`lib/`. Never edit the files in `lib/`; add your own beside them.

- **A component for each screen**: a function given `props` and a context, that
  returns the function that draws it with `$h`. What is in `${…}` is always text,
  never markup. Docs: https://framework7.io/docs/router-component
- **`follow` for the data** (`lib/queries.js`). A component asks for what a query gives,
  `const people = await follow(context, 'people')`, which waits for what the device has, then
  reads `people.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/with/${person}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.player`). A popup is a route too.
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
  makes `#new-match` offer the app to whoever opens the tool's link without it. So show that button to them too.

Patterns this one shows, to reuse:

- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks on opening, since nobody can play with who is not in the list, and
  `introduceMyself` again before playing, for who said no.
  `refreshMyProfile` copies again each time the tool opens. Show people with
  `avatarOf` and `nameOf`, which says "tu" for this person and tells apart
  two with the same name.
- **A topic for every two people**, whose key both work out alone, so there is
  nothing to announce or join. Anyone can write in it: the page leaves out what is
  not from either.
- **Something hidden with no server** (`queries/promise-of`): whoever hides it publishes its hash
  first and the thing itself at the end, and every device checks that they match and
  that what was said meanwhile was true (`cheatersIn`). The salt keeps anyone from
  trying all the fleets there can be. A rule cannot work out the hash: a false
  `reveal` is accepted, for all to see who cheated.
- **A secret that must outlive the page** (`my-fleets.js`) goes in a private topic of the
  person's own, before what is promised of it is written. Without it the match says so, and
  answers nothing.
- **What a device writes by itself** (`owedIn`): worked out from the operations each time they
  change, so that it goes on wherever it was left. Each is written once, and tried again in
  a moment if it fails, without a toast: nobody asked for it.
- **A chain** (`matchesOfPair`): each names the one before it, matches too, and
  its rule walks back to the `join`. Of two that follow the same one the first in
  its author's log counts, so nothing is taken back. The score is counted from the chain.
- **Both starting at once** is one match: the other's `start` is taken as their ships
  (`lostStart`), and their device joins with them.
- **The rules bound what they cannot check**: who shoots, who answers, a cell once, and how many
  times one can say `water`, for a match to end even with a liar.
- **Followed whatever the screen** (`my-matches.js`): what is followed is not a component's but the
  tool's, for as long as it is open. A component calls `redrawWithMatches(context)` at its top and reads
  `historyWith(person)` as it draws. That is for a group who know each other, not for hundreds.
- **No route is told to the app** (`showingRoute`): a link to one's match with
  someone would open another one for whoever gets it.
- **Dragging** (`place-ships.js`): pointer events on the board, which captures the finger. A ship
  may pass over others, and settles where it fits closest, so there is never a wrong
  board to explain.
- **Aiming and then shooting**: a shot cannot be undone and a cell is smaller than a finger,
  so a tap only aims.
- Only the board is the game's own. Its colours are at the top of `style.css`, and its marks are told
  apart by shape too. It is as large as its place allows (`container-type`).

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
