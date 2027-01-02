# This tool is a game for one with a shared leaderboard

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

A flea runs round a sleeping sheep, and a tap makes her jump straight out to the next one
before this one wakes. Everyone plays alone, and their best scores are shared. Two public
topic types:

`topic('scores')`, one for the whole tool:

- `add-score` `{ points }`: what someone made in a game, written only when it is
  their best of this week, which their best of all time always is. The page works out the
  best of each person, of all time and of the week, by when it was written.

`topic('profiles')`, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

**Scores can be faked.** The game runs on the phone of whoever plays, so the rules only
check that a score is a whole number that fits: anyone who writes operations by hand can
have the first place. That is fine among people who know each other. A prize would need
something else, such as writing every jump and having the rules play it again.

The code of the page, by what it does:

- `flock.js`: the rules of the game, with nothing of the screen. How hard it is, is here.
- `scene.js`: how it looks, on a canvas. It never changes what happens in the game.
- `sound.js`: the sounds, made with WebAudio.
- `play.js`: the page where it is played: the loop, the taps, the pause and the end.
- `scores.js`: the scores and what is worked out from them. `app.js`: the first page.

`queries/all-scores` gives every score, and the page works out the ranking, for which week it
is comes from the clock. `mutations/add-score` keeps one. `manifest.json` exports
`queries/scores`, the best of each player of all time, for the person's other tools. Scores are
only made by playing, so nothing that adds one is exported.

## How it is built

Framework7's core, with nothing on top, loaded as the global `Framework7` from
`lib/`. Never edit the files in `lib/`; add your own beside them.

- **A component for each screen**: a function given `props` and a context, that
  returns the function that draws it with `$h`. What is in `${…}` is always text,
  never markup. Docs: https://framework7.io/docs/router-component
- **`follow` for the data** (`lib/queries.js`). A component asks for what a query gives,
  `const scores = await follow(context, 'all-scores')`, which waits for what the device has, then
  reads `scores.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href="/play/">`. A route can have a part that changes, `/player/:player/`, which reaches
  the component as a prop (`props.player`). A popup is a route too.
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

- **A game is apart from how it looks** (`flock.js`, `scene.js`): `step` moves it on and says
  what happened (`landed`, `woke`, `missed`), and the page answers that with points,
  sounds and tufts of wool. So it can be tested, and its difficulty tried, without a screen.
- **Steps that always last the same** (`STEP_SECONDS`): each frame plays as many as fit in the
  time that went by. With one step per frame it would go twice as fast at 120 Hz. A
  long gap between frames counts as a short one.
- **What changes every frame is not in `$ref`s**: plain objects, drawn by the loop. Only the
  points, the pause and the end are, which redraw the page.
- **Harder little by little, and up to a limit** (`goingFrom`): the sheep are smaller and
  the flea faster with each one, always less so. To change it, change those numbers and
  play, and see too that the next one can always be reached.
- **It teaches itself**: the first sheep never wakes, a line of dots says where she would go
  and gets shorter, and who falls at once is told when to jump.
- **It waits when hidden** (`pauseIfHidden`), and goes on only with a tap, which does not jump.
- **What makes it feel alive is drawn only for a moment** (`celebrate`, `animate`): tufts,
  words, a bounce, a trail. The shake is left out for whoever asks their phone for
  less motion.
- **Sound from a few notes** (`sound.js`), with no files. Phones allow it only from a touch
  that ends, so `allowSound` is called there too. Turning it off lasts while the tool is
  open: it has nowhere to keep it but an operation that everyone would get.
- **Vibrating is left out**: the app does not let tools do it on Android, and an iPhone
  has no way to from a page.
- **A score that could not be saved is not lost** (`unsavedPoints`): there is a button to try
  again, and otherwise it goes with the next game, until they leave the page. Leaving halfway
  keeps the points too.
- **A week by the clock**: when a score was written is what its author's phone said, so
  one with a wrong clock is missing from the week. All time does not depend on it. Of
  two alike, the first that `operationsInOrder` gives goes first.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks after the first game with points, before they are published, never only to look, and goes
  on without.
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
- Only the page where it is played is a world of its own, dark whatever the phone is. Its
  colours are in `scene.js`, and its buttons are still Framework7's. The picture on the
  first page is drawn by the game (`paintCover`).
