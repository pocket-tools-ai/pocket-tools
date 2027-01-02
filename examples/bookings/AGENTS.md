# This tool books shared things by slots

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Things that people share, such as a laundry room, a car or a court, and who has each
slot of them. Two public topic types:

`topic('bookings')`, one for the whole tool:

- `add-thing` `{ name, opens, closes, slotMinutes }`: anyone adds something to book.
  The times are `08:00`, and closing at `00:00` is at the end of the day. The slots
  start at `opens`, one after the other; what is left before closing is no slot.
- `remove-thing` `{ thing }`: only who added it may. Its bookings go with it.
- `book-slot` `{ thing, day, start }`: `thing` is the hash of the `add-thing`, `day` is
  `2026-03-14`, and `start` that of one of its slots.
- `cancel-booking` `{ booking }`: only who booked it may.

A thing cannot be edited: with other hours, the rule of `book-slot` and what is
already booked would no longer be of its slots.

`topic('profiles')`, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

`queries/slots-booked` works out the things and who has each slot, and all the rest starts from
it. `mutations/book-slot` looks again at whether the slot is free as it writes, and says what
happened.

`manifest.json` exports `queries/events`, the slots that the person has, and never those of the
others: it is what they have to attend to. Other tools also have `resources`, the things,
`bookings`, whoever has each slot between two days, and the mutations `add-resource` and
`add-booking`, which books only a free slot. `queries/my-events-during` asks what the person has
elsewhere, with `external-queries/events.json`, word for word the definition of `events`.

In `ui/`, `bookings.js` works out whose each slot is, `slots.js` which slots a thing has
and when they are over, `days.js` has the week and writes days, `other-tools.js` asks what
else the person has, `new-thing.js` is the form and `app.js` has the screens.

**In a clone.** A clone starts empty. When whoever cloned it opens it, `mutations/bring-in` asks the
tool it was cloned from for the things there are to book, with their hours, with
`queries/export-things-to-book`, whose definition is also in its `external-queries/`. The app asks the
person first. The bookings stay: they are of whoever made them.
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
  `const booked = await follow(context, 'slots-booked')`, which waits for what the device has, then
  reads `booked.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href="/mine/">`. A popup is a route too.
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

- **What only one can have, without a server** (`queries/slots-booked`): two people may book the
  same slot before either sees the other's, and no rule can prevent it: a rule
  sees the operations that its own names, not what else there is, and must answer
  the same on every device. So both are valid, and each slot has a queue: the first that
  `operationsInOrder` gives has it, on every device alike. Who has a slot may still change when an
  earlier booking arrives from a phone that was offline. That order can come down to
  the phones' clocks, so one that is behind, or set back on purpose, goes first.
- **Who lost is told** (`lostBooking`), at the top of the first screen, until the slot
  is over or they say that they no longer want it, which cancels their booking.
  Meanwhile they wait their turn, and it is theirs once everyone before them cancels. There is no
  notification: its code sees one operation, not who else had booked.
- **The time is for the page, never for a rule**: `isOver` hides the slots that have
  gone by, and `redrawEveryMinute` keeps that true while the tool is open. A booking
  of a day long gone is valid, and harmless.
- **A second tap** does nothing while the first is being written (`slotBeingBooked`), and
  someone's second booking of the same slot counts for nothing, so cancelling frees it.
- **Asking the person's other tools as they book** (`myEventsDuring`): only what is at
  that same time warns, with the tool it came from, and they may book anyway.
  What lasts all day does not. No answer never stops them. The questions may stay
  open a while, so `mutations/book-slot` looks again as it writes.
- **A week with the look of Framework7's calendar**, which only draws whole months: its
  classes, drawn by us, so it needs no code to keep it up to date.
- **What a popup made is shown behind it**: `NewThing` tells the app `thingAdded` with its
  hash, and the first screen picks it.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks before the first booking, never only to look, and goes on without.
  `refreshMyProfile` copies again each time the tool opens. Show people with
  `avatarOf` and `nameOf`, which says "tu" for this person and tells apart
  two with the same name.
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
