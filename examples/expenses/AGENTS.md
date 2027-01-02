# This tool is shared expenses

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

What a flat or a trip spends, and who owes whom. Two public topic types:

`topic('expenses')`, one for the whole tool. Money is whole cents of a euro, days
are `2026-03-14`, and a person is the id of whoever has the tool or `name:Pere` for
whoever takes part without it:

- `add-expense` `{ title, amount, payer, among, day }`: shared equally between the
  people in `among`. Who paid may not be one of them.
- `edit-expense` `{ expense, title?, amount?, payer?, among?, day?, after? }`: only
  what changes. `expense` is the hash of the `add-expense`, and `after` the
  `edit-expense` it was changed from.
- `add-payment` `{ from, to, amount, day, after? }`: one paid another back. `after`
  is the last `add-payment` from the one to the other that its author had seen.
- `remove-entry` `{ entry }`: takes away an expense or a payment.
- `claim-name` `{ name }`: its author is who the others had written as `name:…`.
  The first to claim a name has it, and it cannot be undone. A rule sees no time, so
  a modified app could say that it claimed one earlier: that is for people who know each other.

`topic('profiles')`, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

Anyone may change or remove anything, as on a sheet of paper on the fridge. To let
only its author, compare `ctx.get(expense).author` with `op.author` in the rules.

`queries/ledger` works out what was spent and paid back, `debts` who owes whom from it, and
`everyone` who takes part. Each thing a person does is a mutation, such as `add-payment`.

`manifest.json` exports `queries/expenses`, those between two days, `queries/balances`, what the
person and the others owe each other, and `mutations/add-expense`. They say people by their
names: a name of someone here is that person, and any other is `name:…`, while the page's
`mutations/write-expense` has their ids. Payments are not exported: settling up is what the tool
shows, and others read it in `balances`.

In `ui/`, `ledger.js` works everything out from the operations and knows nothing of the
screen, `people.js` says who is who and who paid whom, `money.js` and `days.js` read and
show amounts and days, and `app.js` has the screens.

## How it is built

Framework7's core, with nothing on top, loaded as the global `Framework7` from
`lib/`. Never edit the files in `lib/`; add your own beside them.

- **A component for each screen**: a function given `props` and a context, that
  returns the function that draws it with `$h`. What is in `${…}` is always text,
  never markup. Docs: https://framework7.io/docs/router-component
- **`follow` for the data** (`lib/queries.js`). A component asks for what a query gives,
  `const ledger = await follow(context, 'ledger')`, which waits for what the device has, then
  reads `ledger.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/entry/${entry.hash}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.entry`). A popup is a route too.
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

- **Sums that never fail by a cent**: amounts are whole numbers, and
  `splitEqually` gives the cents left over in an order that is the same on
  every device. Totals, shares and debts are never stored.
- **The same thing written down twice**: when two people say at once that a debt is
  paid, both payments name the same one before them in `after`. Alike and after the same
  one, `queries/ledger` counts one. A later payment of the same amount names the first.
- **An edit says only what it changes**, and names the one it follows: two people
  changing different things both keep what they did, and the last to change
  the same thing wins even if the other's clock is ahead.
- **People who do not have the tool** are the name they are written by. Nobody is
  stored apart: they are whoever the expenses name, so a name that was a mistake
  goes when its expense is corrected. Whoever has not
  said that they are one of those is asked (`namesToClaim`), first of all while they take part in nothing, and `queries/ledger` reads that name as
  theirs from then on, in what was written before too.
- **The fewest payments** (`fewestPayments`): people split in as many groups that are
  even among themselves as there can be, each settled from the largest debts down.
- **Amounts as people type them** (`centsFrom`): a comma or a point for the decimals, with
  what is wrong said under the field.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `introduceMyself` asks
  before someone's first expense, which is not written without a name.
  `refreshMyProfile` copies again each time the tool opens. Show people with
  `avatarOf` and the sentences of `people.js`, which say "tu" for this person.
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
