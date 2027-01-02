# This tool is a game in real time

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Pong for two who both have it open. Two public topic types:

- `topic('profiles')`, one for the whole tool:
  - `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
    someone is in the app, or a name they wrote. The latest one counts.
  - Short-lived, every few seconds: `here`, from whoever has the tool open.
- `topic('pair', keyOfPair(one, other))`, one for every two people, with all they
  have played with each other:
  - `ask` `{}`: only what notifies someone who does not have it open.
  - Short-lived: `asking`, every second while someone waits, and `answer`
    `{ accepts }`.
  - `start` `{ after? }`: written once they accept, and whoever writes it is the host. `after` is the last
    point of the match before; the first match has none.
  - `point` `{ after, to }`: written by the host, `to` is `host` or `guest`, and
    `after` the point before it, or the `start`. The first with 5 wins.
  - Short-lived, 20 times a second: `ball`, from the host, with their paddle and
    whether it moves, and `paddle` `{ x }`, from the guest.

The first screen is the players, those who have it open now first: touching one
asks them to play. Two people have one match at a time, and one left halfway goes
on the next time.

`queries/matches-with` works out the matches with another person, and gives the topic for what
is short-lived. The mutations are `ask`, `start` and `add-point`. `manifest.json` exports
`queries/games`: with each of the others, whether each match is over and who won. Matches are
only made by playing, so nothing that adds one is exported.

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
  makes `#add-button` offer the app to whoever opens the tool's link without it. So show that button to them too.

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
- **A chain** (`matchesOfPair`): each names the one before it, matches too, and
  its rule walks back to the `start`. Of two that follow the same one the first in
  its author's log counts, so nothing is taken back, and if both start at once
  it is the match that went on. The score is counted from the chain, never written.
- **For a game that needs both, one asks and the other accepts** (`requests.js`).
  Asking is short-lived and repeated: when who asks leaves, the request goes
  too, and nobody accepts a match with no one in it.
- **Everyone's topic stays open** in the first screen, to say how each match
  stands and to be told of a new one. That is for a group who know each other,
  not for hundreds.
- **Who is here** (`here`): each says so while they look, and whoever is not
  heard for a while has gone. It is never kept.
- **No route is told to the app** (`showingRoute`): a link to one's match with
  someone would open another one for whoever gets it.
- **A canvas as large as its place** (`paint`), drawn again when that or dark mode
  changes, in colours from `style.css`.
- **One device decides** (`advance`): the host's works out the ball and the
  points. The guest's moves it on between messages with the same `step`, so it
  does not jump. Two that both decide drift apart.
- **What must last is an operation**: each point, so leaving loses none. The
  ball waits while it is written.
- **Check who a short-lived message is from** (`hear`), since no rule does, and
  drop one that was overtaken. Each carries the whole state, never a change to
  it, so a lost one is made up for by the next.
- **Someone may not be looking**: without word from them the ball waits, and
  messages slow to one a second.
- **Rules trust the host for who scores.** For a game that must be fair, make
  each move an operation, as in turns.
- **What changes every frame is not in `$ref`s**: a plain object, drawn by the
  loop. How the ball moves is apart, in `court.js`.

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
- Only the board is the game's own. Its colours are at the end of `style.css`.
