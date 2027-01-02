# This tool is a habit tracker

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

What one person wants to do often and the days they did it. Only for them, so it is all
in a private topic of their own, of type `habits`, that nobody is added to. It is made with
`createSpace` the first time they add a habit, and found with `listTopics`. Two devices that
each started one make two: all are read, a habit is changed in the topic it is in
(`topic` in `queries/all-habits`), and new ones go to the first by id.

- `add-habit` `{ name, weekdays }`: `weekdays` are from 1, Monday, to 7, Sunday.
- `mark-day` `{ habit, day, done, after? }`: it was done on that day, `2026-03-14`, or it
  was not after all.
- `plan-weekday` `{ habit, weekday, planned, from, after? }`: from the day `from` on, it
  is for that weekday too, or no longer. One weekday each, so that quick taps, or
  two devices, never undo each other.
- `edit-habit` `{ habit, name?, archived?, after? }`: only what changes.
- `remove-habit` `{ habit }`.

`habit` is the hash of the `add-habit`, and `after` that of the last `mark-day`,
`plan-weekday` or `edit-habit` of the same habit that this device had seen. The rules do not look
at authors: only the person is in the topic.

Streaks and the days of each week are worked out, never written. A streak breaks on a day
it was planned for and not done, today not until it is over, and a day
it was done without being planned counts too.

`queries/all-habits` works out the habits, and all the rest starts from it. Each thing a person
does is a mutation. `add-habit` starts the topic the first time.

`manifest.json` exports `queries/habits`, with the days each was done, and `mutations/add-habit`.

In `ui/`, `habits.js` finds, reads and changes the habits, `progress.js` counts streaks and
weeks, and `days.js` has the days. `habit-page.js` is a habit's page, with `habit-month.js` and
`weeks-chart.js` in it, `new-habit.js` the form, and `day-buttons.js` the seven round
buttons that the list, the page and the form share.

**In a clone.** A clone starts empty. When whoever cloned it opens it, `mutations/bring-in` asks the
tool it was cloned from for the habits, with the days they were done, with
`queries/export-habits`, whose definition is also in its `external-queries/`. The app asks the
person first. They are in a private topic, but one with only this person in it, and go to another such one.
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
- **`habits.js` for the data**: it follows `queries/all-habits` for as long as the tool is open, and
  `allHabits()` and `habitWith(hash)` are what it gives. A component calls
  `redrawWithHabits(context)` at its top, reads those as it draws, and redraws whenever they
  or the day change.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/habit/${habit.hash}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.habit`). A popup is a route too.
- **`lib/screens.js` for what every screen needs**: `startApp` with the routes, `write` to
  run a mutation, which says it when it fails, `toast`, `confirmDestructive`, `confirmDiscard`,
  `emptyScreen`, and the classes of the bars. `lib/look.css` is what every tool's look has in common.

What to keep to:

- **The order is `operationsInOrder`'s, never `timestamp`'s.** A phone's clock can be wrong,
  and its owner can set it. It gives operations after those before them in their
  author's log and after those their payload names by hash. So one pass is enough
  to work things out, and an operation that must come after another names it.
- **Draw only from `habits.js` and props**; what is only of the screen is a `$ref`.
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

- **Something only for the person** (`mutations/add-habit`): a private topic, made the first time there is
  something to write in it, never only to look. Hiding it on the screen would
  not be enough: everyone who has the tool gets what is in a public topic.
- **What day it is changes with the tool open**: `redrawWithHabits` redraws after midnight too,
  and when the phone wakes up. A tap is for the day that was on the screen.
- **A plan with the day it starts** (`isWeekdayPlanned`): changing it today does not
  change what was missed or done before.
- **The same change twice is one** (`changeHabit`): a double tap asks for what is already
  being written, and that does nothing.
- **Each change names the one it follows**, so it comes after it even if that one came from a
  phone whose clock is ahead.
- **Framework7's calendar to mark days** (`habit-month.js`): with `multiple`, its picked days are
  those that were done. It changes by itself when tapped, so it is put back if that could
  not be saved.
- **Framework7's area chart** (`weeks-chart.js`): it is as tall as its largest value, so what is
  left of each week goes over what was done, and seven days are always the top.
- **What draws itself is a component of its own**, like the calendar and the chart: made once it
  is in the page, told what changed in `$onUpdated`, and destroyed with it.
- **A name is changed where it is read** (`#habit-name`): touching it is enough, and
  Enter or leaving it saves it. What is being typed is never written over, and
  stays if it could not be saved.
- **Days are text**, compared and sorted as they are. A `Date` is only for the
  screen and to count, inside `days.js`: never `toISOString()`, which can give the day before.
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
