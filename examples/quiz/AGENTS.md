# This tool is a live quiz

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `quizzes.js`, `quiz-form.js`,
`live.js`, `game.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Quizzes that one person hosts and many play at once, each on their phone. Two public
topic types:

`topic('quizzes')`, one for the whole tool:

- `add-quiz` `{ title, questions }`: each question is `{ text, answers, right, seconds }`,
  with 2 to 4 different answers, `right` the position of the right one, and
  `seconds` 10, 20, 30 or 60.
- `edit-quiz` `{ quiz, title?, questions? }`: only its author may, and only what changes.
  `quiz` is the hash of the `add-quiz`.
- `remove-quiz` `{ quiz }`: only its author may.
- `add-result` `{ quiz, scores }`: how a game ended, written by whoever hosted it.
  `scores` are `{ player, points }`. The host does not play.
- Short-lived, from the host, every second and whenever something changes:
  - `game` `{ game, sequence, title, phase, questionCount, question? }`. `phase` is `lobby`,
    `question`, `results`, `podium` or `stopped`. `question` says how long ago it was asked
    (`elapsed`), and which answer is right only once it has ended.
  - `players` `{ game, sequence, question, players }`: the points of each, up to 25 in a message.
- Short-lived, from each player, every second: `playing` `{ game, answered? }`.

`topic('profiles')`, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

**The right answers are not a secret.** The page shows the questions only to who wrote
them, but the quiz is in a public topic, and whoever reads the tool's data finds
them there. Players also say themselves how long they took, and the host's word is
taken for the points. That is fine among friends, and not for an exam.

`quizzes.js` works the quizzes and the rankings out, `quiz-form.js` is the form, `live.js` has
all the messages and what the host decides, without drawing anything, `game.js` draws a
game, and `app.js` has the list, the page of a quiz and the invitation.

`queries/all-quizzes` works out the quizzes and how each time they were played ended. Each thing
a person does is a mutation, such as `edit-quiz` or `add-result`. `manifest.json` exports
`queries/quizzes` and `mutations/add-quiz`.

**In a clone.** A clone starts empty. When whoever cloned it opens it, `mutations/bring-in` asks the
tool it was cloned from for the quizzes, with their questions, with
`queries/export-quizzes`, whose definition is also in its `external-queries/`. The app asks the
person first. How those played ended stays: it is of the people who played.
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
  `const quizzes = await follow(context, 'all-quizzes')`, which waits for what the device has, then
  reads `quizzes.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/quiz/${quiz.hash}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.quiz`). A popup is a route too.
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

- **One device decides for many** (`live.js`): the host's keeps the game, and the others draw
  what it says. The host's own screen draws from the same messages, so there is one
  way to draw a game. If the host's tool closes, the game is lost.
- **Each message carries the whole state**, and is said again every second: one that
  was lost is made up for by the next, and who comes in late needs nothing else.
  `sequence` drops the ones that were overtaken, and only the first who spoke for a game is listened to.
- **What a player answered is said again too**, with their `playing`, until the next
  question. The host counts the first.
- **A message takes 4 KB**: that is why the players go apart, some in each message.
- **Clocks are never compared**: the host says how long ago it asked, and each phone
  counts from there with `performance.now()`. Points come from the time each player's
  phone measured, not from when the answer arrived, so a slow network costs nothing.
- **Who is gone is who has not been heard for a while.** The host does not wait for a
  player who left, and keeps their points in case they come back. Players see that the host is silent,
  and go on when it is heard again. A phone that slept adds that time to the question.
- **The same address for everyone** (`/game/:game/`): it is the host's page only on the device that
  has that game, so a shared link always opens it to play.
- **Inviting who has it open** (`inviteToGames`): once for each game, never over a form or
  another game, and the invitation goes when the game does. The list has it too.
- **What must last is an operation**: only the result, at the podium. If it cannot be
  saved, the host can try again there.
- **Fields left empty are none** (`enteredFrom`): an empty answer or question is not saved, and the position of
  the right one is worked out without them.
- **A form that says what is missing** (`whatIsMissingIn`), under each question, so nobody wonders why it cannot be saved.
- **A rule cannot import**: `add-quiz` and `edit-quiz` have the same `isPlayable`. Change them together.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `introduceMyself` asks before
  hosting or playing, which cannot be done without, and `offerToIntroduceMyself` before
  saving a first quiz, which can.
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
  away what was typed (`confirmDiscard`). Its title says what is new (`Concurs nou`), not `Afegeix`. Its list is `list-strong-ios inset-ios`. What is wrong is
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
- Only what is seen while playing is the game's own: the question, the coloured answers, each with
  its shape for who does not tell colours apart, and the podium. Its bars, lists, buttons
  and dialogs are the phone's.
