# This tool is a calendar

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

A calendar everyone who has it shares. One public topic, `topic('events')`:

- `add-event` `{ title, day, start?, end? }`: `day` is `2026-03-14`, the times
  `21:00`. Without `start` it lasts all day; `end` needs a `start`, and is not
  before it: an event ends on the day it starts.
- `edit-event` `{ event, title?, day?, start?, end? }`: only what changes, and
  `null` for a time taken away. `event` is the hash of the `add-event`.
- `remove-event` `{ event }`.

Anyone may edit or remove any event, as on a calendar on the fridge. To let
only its author, compare `ctx.get(event).author` with `op.author` in both rules.

`queries/all-events` works out the events, and all the rest starts from it. Each thing a person
does is a mutation: `add-event`, `edit-event`, `remove-event`.

Other tools reach the events by the hash of their `add-event` as `id`: `manifest.json` exports
`queries/events`, which lists those between two days, and `mutations/add-event`.
`queries/events-of-others` asks the other tools for theirs, with `external-queries/events.json`,
word for word the definition of `events`.

**In a clone.** A clone starts empty. When whoever cloned it opens it, `mutations/bring-in` asks the
tool it was cloned from for all the events, with
`queries/export-calendar`, whose definition is also in its `external-queries/`. The app asks the
person first.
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
  `const events = await follow(context, 'all-events')`, which waits for what the device has, then
  reads `events.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/event/${event.hash}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.event`). A popup is a route too.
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

- **An edit says only what it changes**, so two people changing different things
  of an event both keep what they did.
- **The name of a page about one thing is that thing's** (`detail-title`): whole
  over the page, however long, and in the bar once it has scrolled away.
- **An event has a page of its own** (`EventDetails`), to read it and to remove it;
  changing it is a popup over that page.
- **Days are text**, compared and sorted as they are. A `Date` is only for the
  screen, inside `days.js`: never `toISOString()`, which can give the day before.
- **Framework7's calendar in the page** (`$onMounted` in `Month`): it draws
  itself, so it is told what changed, and its handlers are attached once made.
- **Reading the person's other tools** (`followOthers`): by itself, for the
  month on screen, each event with the tool it came from. The first time, the app
  asks the person which may answer.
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
- **A screen with nothing to show** says why or what to do, in the middle under an icon
  (`emptyScreen`), never as a line of text at the top.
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
