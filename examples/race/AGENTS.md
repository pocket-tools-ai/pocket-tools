# This tool is a race in 3D

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Car races of three laps, alone or up to six at once. Two public topic types, each one for
the whole tool:

- `topic('profiles')`:
  - `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
    someone is in the app, or a name they wrote. The latest one counts.
- `topic('laps')`:
  - `add-lap` `{ circuit, time, path }`: a lap that was its author's best on that circuit when they
    did it. `time` is in milliseconds. `path` is the way it went, which is its ghost: three
    whole numbers for every quarter of a second, centimetres along the lap, centimetres to
    the right of the middle of the road, and thousandths of a radian to the right.
  - Short-lived: `here` `{ room? }`, from whoever has the tool open, with `{ host, circuit }`
    while they wait to race. Whoever asked for company is the host of their own room.
  - Short-lived: `start` `{ race, circuit, racers, startsIn }`, from the host all through the
    countdown. `racers` are in the order of the grid, the host first.
  - Short-lived, 10 times a second: `car` `{ race, distance, offset, angle, speed, finishedIn? }`,
    from each racer. `distance` is in metres from the start, all laps included.

The leaderboard, one's best and the ghost are worked out from `add-lap`. The id of a
circuit is in the laps kept: a circuit whose corners change needs a new id, or its old
times and ghosts would be of another road. Laps of a circuit that is not in
`circuits.js` are left out.

What each file is for:

- `circuits.js`: the circuits, from a few corners and colours each, and where things on them are.
- `driving.js`: how a car moves. How fast, how much it grips and brakes are its first lines.
- `race.js`: one race going on: its clock, laps, places and what the phones tell each other.
- `waiting-rooms.js`: who is here, and who waits to race with whom.
- `laps.js`: the laps kept, and the way each went.
- `landscape.js`: the shapes of the land, the road and the cars. `scene.js`: the camera, and drawing them.
- `race-page.js`: the race on screen, with the fingers. `room-page.js`, `results-page.js` and `app.js`: the rest of the pages.

`queries/best-laps` works out the best lap of each person on each circuit, with its ghost, and
`mutations/add-lap` keeps one. `manifest.json` exports `queries/lap-times`, without the ghosts.
It has the names of the circuits too: add a new one there and in `ui/circuits.js`. Laps are only
made by racing, so nothing that adds one is exported.

## How it is built

Framework7's core, with nothing on top, loaded as the global `Framework7` from
`lib/`. Never edit the files in `lib/`; add your own beside them.

- **A component for each screen**: a function given `props` and a context, that
  returns the function that draws it with `$h`. What is in `${…}` is always text,
  never markup. Docs: https://framework7.io/docs/router-component
- **`follow` for the data** (`lib/queries.js`). A component asks for what a query gives,
  `const bestLaps = await follow(context, 'best-laps')`, which waits for what the device has, then
  reads `bestLaps.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/circuit/${circuit.id}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.circuit`). A popup is a route too.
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

- **3D with three.js** (`lib/three/three.min.js`, 0.188.0, MIT, with its `LICENSE`). It has
  only what `landscape.js` and `scene.js` import. For something else of three.js, make it
  again from a file, `entry.js`, that exports those and what is new
  (`export { Mesh, … } from 'three'`, `export { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js'`),
  with `npx esbuild entry.js --bundle --minify --format=esm --target=es2022 --legal-comments=inline --outfile=three.min.js`.
- **Light enough for any phone**: each kind of thing is one mesh, its parts merged and
  their colours painted on their corners (`painted`), and what is repeated is an `InstancedMesh`. No
  pictures, no shadows but a dark patch under each car, and no more than 1.75 pixels to each of the
  screen's. Keep new things in one of those meshes.
- **Places are along the road, not in the world**: `distance`, `offset` and `angle`. So laps, places,
  ghosts and guessing where another car will be are sums, and a car follows the bends by itself.
  Only `placeOnRoad` turns them into the world's.
- **Everyone's phone decides for its own car**, and the others believe it: no host for the race itself, and
  whoever leaves stops nobody. Cars go through each other, since no two phones see them in quite the same place.
- **Between a message and the next** (`moveOther`) a car goes on at its speed, and leans towards what the
  last one says, never back. Cars only go forward, so a message behind the last was overtaken.
- **One clock for all without comparing phones' clocks**: the host says how long is left, not when.
- **Who waits is said again and again** (`waiting-rooms.js`), each of themselves and whole: joining, leaving
  and a phone that went out of reach are all the same message, or none.
- **`performance.now()`, never the time of day**, for all that lasts.
- **What changes every frame is not in `$ref`s**: the race is a plain object, drawn by the loop, and the clock is
  written in the page by hand.
- **What the phone may refuse or take away**: `openScene` gives `null` without WebGL, and `onLost` is called when
  it stops drawing. Both are said, and the way out stays.
- **Everything is given back on leaving** (`close`): shapes, paints and the WebGL context, of which a page gets few.
- **Fingers, not buttons** (`touch`, `lift`): each does what it touched first until it is lifted, so one turns
  while another brakes. Held sideways, the phone has a brake by each thumb.
- **A write that failed is kept** (`unsavedLapOn`) and offered again with the results.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks on opening, since others have to know who they race with, and
  `introduceMyself` again before racing with them, for who said no.
  `refreshMyProfile` copies again each time the tool opens. Show people with
  `avatarOf` and `nameOf`, which says "tu" for this person and tells apart
  two with the same name.
- **Rules cannot see that a lap was driven**: `add-lap` checks that its path lasts as long as its time and goes no faster
  than a car can. That is for people who know each other, not for prizes.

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
- Only the race is the tool's own, light or dark whatever the phone is. Its colours are each circuit's, in
  `circuits.js`, and what is written over it is in the second half of `style.css`.
