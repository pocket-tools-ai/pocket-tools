# This tool is a game

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this kind of tool
is built. The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are
in `view/ui/`, and the rules in `rules/topics/`.

Something playful, drawn on a canvas. Everything the game must remember,
moves included, goes through operations in a topic. What only matters live
between players who both have it open, such as where the other one is
pointing or a piece being dragged, can be a short-lived message
(`sendEphemeral` and `onEphemeral`, see the guide):
never stored, so never the only record of a move.

## This tool

Rewrite this section for the game you make, and keep it true: it is what the
next agent reads to change the game without breaking its data.

Tic-tac-toe for two. Two public topic types:

- `topic('lobby')`, one for the whole tool:
  - `set-name` `{ name }`: the name others see; your latest one counts.
  - `announce` `{ key }`: a new game, whose operations are in
    `topic('game', key)`. `key` is 16 random hex characters.
- `topic('game', key)`, one per game:
  - `start` `{}`: whoever writes it plays X and goes first.
  - `join` `{ start }`: someone else takes O.
  - `move` `{ after, cell }`: `cell` is 0–8, left to right and top to
    bottom. `after` is the move before it, or the join for the first move.

## How it is built

- Plain HTML and CSS, styled in `style.css` with colors as CSS variables,
  redefined for dark mode. The board is a `<canvas>`.
- **Signalium** (`lib/signalium.js`) holds state: `signal(value)` for
  something that changes, such as which game is open, and
  `reactive(() => …)` for what is worked out from signals.
- `lib/logs.js` exports `ops(topicId)`: a reactive function returning every
  operation of a topic, from all authors, in an order that is the same on
  every device, built on the tool API's `topicLogs`. Derive what the
  screen shows from it; never keep a second copy.
- `lib/ui.js`: `el(tag, className, ...children)` builds DOM nodes (strings
  become text, never markup), and `drawWhenChanged(compute, draw)` calls
  `draw` now and whenever `compute`'s result changes.
- Never edit the files in `lib/` other than adding your own.
- **A loading screen from the first frame.** `<body class="loading">` shows
  only a spinner, in the game's colours, until the lobby's operations are in
  (`lobbyOps.loaded`). A screen of your own that is drawn from a topic waits
  for its `ops(…).loaded` the same way.
- **Each platform's way.** The app says which look it shows in the tool's
  address, `theme` (`ios`, `md`, or `auto` for the platform's own): `app.js`
  draws `#back` as iOS's chevron or Material's arrow from it. Do the same
  for anything else that differs, and keep what is tapped at least 44px.
- **Read-only on the web.** Opened from its link without the app, `readOnly`
  (from `./__api.js`) is `true`, and `#read-only`, a bar along the bottom,
  says it is read-only ("Només de lectura"); tapping it calls `offerApp()`,
  which offers the app. Keep it, and the room `style.css` makes for it.

## Shape of `app.js`

1. Get `me()` and the lobby with `topic('lobby')`.
2. Follow every announced game: `topic('game', key)` and `ops()` of each.
3. `play(gameOps)` works out how a game stands from its operations, in
   order: the board, whose turn it is, the winner.
4. `drawWhenChanged` shows the lobby, or the open game and its canvas.
5. Taps call `write`, which calls `createOperation` and shows a toast if it
   fails, and nothing else: the board changes when the move comes back
   through the log.

## Patterns this template shows, to reuse

- **A topic per game.** Each game's operations live in its own topic, and
  the lobby only announces the key. A rule's `ctx.get` reaches only
  operations in the same topic, so everything a rule must check against
  (the start, the join, the earlier moves) has to be in the game's topic.
- **Turns as a chain.** Each move names the one before it in `after`. The
  rule walks back the chain with `ctx.get` to rebuild the board, and refuses
  a move out of turn, on a taken cell, or after someone has won
  (`rules/topics/game/ops/move/validate.js`). A device that gets a move before
  the one it names holds it until that one arrives and is judged, so moves
  can arrive in any order. Rules cannot import, so what they
  share with `app.js`, such as the winning lines, is written in both.
- **What rules cannot decide, the app does, the same way everywhere.** A rule
  cannot tell whether a `start` or `join` is the first of its topic. `play`
  takes the first in `ops()` order, which is the same on every device, and
  ignores the rest.
- **The canvas redraws when the state changes, not every frame.** A
  `requestAnimationFrame` loop runs only while something moves (here, the
  newest mark growing in). For a game that moves all the time, run the loop
  continuously and draw from the latest state.
- **Sized for the device.** The canvas's pixel size is its CSS size times
  `devicePixelRatio`, so lines stay sharp, and it is drawn again on resize.
- **No `alert()`, `prompt()` or `confirm()`.** Tools run sandboxed, where
  they do nothing: ask with a `<dialog>`, as the name does.
- **Names**: the app keeps none. A `set-name` operation, a `reactive` map of
  the latest name per author, and "tu" for whoever `me()` is.
- **A rule checks what it refers to**: a `join`'s `start` holds the hash of
  a `start`, a `move`'s `after` that of a `move` or a `join`, so each rule
  looks it up with `ctx.get` and refuses when it is of another type.
  `ctx.get` always gives an operation, never `null`: naming one that was
  refused, or one written under later rules, stops the rule there and
  refuses the operation; one of another topic is never answered, and the
  operation waits for ever. Every reason an operation is refused is listed
  under "When an operation is refused" in the editor's instructions. The
  check tries every rule with references to the wrong type. A
  rule sees an operation, its own or one `ctx.get` answers, as
  `{ author, type, payload, blobs, rules }`: its `hash` and `timestamp` come
  with the signature, after the rules are asked.
- **`scenarios.json`** says what this tool means each rule to do: steps it
  must accept and steps it must refuse (such as a move out of turn). The app
  plays them before installing the tool, and refuses it if one goes the
  other way. A later step names an earlier one by `{ "$step": "m1" }`.
  Add steps for every operation type you add.
