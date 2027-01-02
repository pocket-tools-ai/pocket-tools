# This tool is a chat

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this one is built.
The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are in `ui/`,
and the rules in `rules/topics/`.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

Private conversations between people who have the tool. Three topic types:

`topic('people')`, public, one for the whole tool:

- `introduce` `{ bundle }`: what others need to add someone to a private topic
  (`myKeyBundle()`). Written again when it changes.
- `invite` `{ conversation, member }`: `member` was added to that conversation,
  so their device joins it. Anyone who has the tool sees who invited whom,
  never what is said.

`topic('profiles')`, public, one for the whole tool:

- `set-profile` `{ name }`, with at most one picture in `blobs`: a copy of who
  someone is in the app, or a name they wrote. The latest one counts.

`conversations`, private, one per conversation, made with `createSpace`:

- `send` `{ text, after? }`: `after`, here and below, is the last thing its author saw
  in the conversation.
- `start-group` `{ name? }`, with at most one picture in `blobs`: for more than two, written
  once they are in.
- `edit-group` `{ name, replaces?, after? }`, or without `name` and with one picture in
  `blobs`: anyone in it changes one of the two. `replaces` is the `start-group` or
  `edit-group` that was the latest.
- `tell-membership` `{ change, member?, after? }`: that its author `added` or `removed`
  `member`, or `left`. It only says so in the conversation.
- `delete-message` `{ message }`: the hash of a `send` or a `tell-membership` of one's own.

**Who is in, and who is an admin, is what the app says** (`topicMembers`), never what an
operation says: an admin is a member with `access: 'manage'`, which whoever starts a
conversation has. The app lets only them add and remove, and anyone remove themself.

A conversation is a group once anything about a group was written in it, or while
more than two are in it, as those made before groups had names are. One without a
name, and one of two, is called after the others in it.

`queries/newest-of` gives who is in a conversation and its newest messages, and `group-of` what
it is called. They are apart because the name may be thousands of messages back, and reading
all of them takes longer. Each thing a person does is a mutation, such as `take-out`, which
tells it and does it at once or not at all.

`manifest.json` exports `queries/conversations`, those the person is in, `queries/messages`, the
newest ones, and `mutations/add-message`.

What the app cannot do today, so do not offer it:

- **Change someone's access.** `addMember` refuses who is in already. So who will be an
  admin is chosen as they are added. Do not remove them and add them again to
  change it: if adding fails they are left out, and each removal makes the next
  ones to be added weigh more, until the app cannot add anyone.
- **Keep what is said later from who left by themself.** Their device can still read
  it, unlike when an admin removes them. `queries/newest-of` does not show it.

## How it is built

Framework7's core, with nothing on top, loaded as the global `Framework7` from
`lib/`. Never edit the files in `lib/`; add your own beside them.

The page's own modules: `app.js` has the list and a conversation,
`people-popup.js` choosing people and naming a new group, `group-page.js` a
group's page, `conversations.js` what they all do with conversations, `group.js`
what a group is called, and `picture.js` a chosen picture made small.

- **A component for each screen**: a function given `props` and a context, that
  returns the function that draws it with `$h`. What is in `${…}` is always text,
  never markup. Docs: https://framework7.io/docs/router-component
- **`follow` for the data** (`lib/queries.js`). A component asks for what a query gives,
  `const bundles = await follow(context, 'bundles')`, which waits for what the device has, then
  reads `bundles.value` as it draws and redraws whenever it changes. It stops by itself.
  What is worked out from the operations is always in a query, never in the page.
- **Routes to move between screens**. Opening something is a link,
  `<a href=${`/conversation/${encodeURIComponent(topicId)}/`}>`, and what is after `:` in the route's path reaches the
  component as a prop (`props.topicId`). A popup is a route too.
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
- **Give a `key` to what stays beside what comes and goes**, such as `messages-content`: replaced by
  another element, it loses what Framework7 listens to on it.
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
- **Messages are Framework7's** (`messages`, `message`, `messages-title`,
  `messagebar`), drawn from the operations, not through its `$f7.messages`. A day
  is said once, above; who writes, only when there are more than two.
- **A long press on one's own message** opens its menu (`openMenu`):
  `$f7.actions` with `forceToPopover`.
- **Older messages come as the page nears its top** (`infinite-scroll-top`).
- **Enter sends** where people write to each other (`sendOnEnter`), and Shift with
  it makes a new line.
- **What can fail in normal use is caught where it is done, and said**: a write, a call to
  another tool, a picture not here yet. Only that: a mistake in the code must
  come out, for the app offers to fix what nothing caught. So never a
  `catch` that says nothing.
- Keep the loading screen (`#loading`), and start with `startApp`: it takes that away, and
  makes `#add-button` offer the app to whoever opens the tool's link without it. So show that button to them too.

Patterns this one shows, to reuse:

- **What is too long to hold whole** (`followConversation`): `queries/newest-of` gives the newest
  messages, `count` of each author, and `older()` follows it with more. All that was read is shown.
- **`followGroup` for something written long ago** (`group.js`): the name may be thousands
  of messages back, so each log is read whole once, a page at a time, keeping only
  what is about the group.
- **Telling before doing** (`takeOut`): nothing someone writes after leaving is taken in, nor
  does what is written after removing them reach them, so `tell-membership` goes first, and is
  taken back if it could not be done.
- **Out, or not known yet** (`queries/newest-of`): `getMembers` is empty for a moment
  each time the tool opens, and for ever for who was removed. What they were told tells them apart.
- **A picture someone chooses** (`picture.js`): a square JPEG drawn on a canvas, which the mutation stores
  with `ctx.storeBlob(…, { topic })` of the conversation, or its operation is refused.
- **Adding someone to a private topic** (`addPeople`): `invite` in public, and
  `addMember` with their bundle last: whoever is in without an invite never knows,
  and is no longer offered to be added again. Each person may fail alone, since a
  bundle runs out: the rest go on, and the person is told who was left.
- **People** (`lib/profiles.js`): the names and pictures of whoever has said who
  they are. The app knows both, and gives them if the person lets it
  (`mutations/introduce-me/external-queries/identity.json`, whose words never change); nobody else can
  ask theirs, so each publishes a copy in `topic('profiles')`. `offerToIntroduceMyself`
  asks on opening, since nobody can write to who has not said it, and
  `introduceMyself` again before starting a conversation, for who said no.
  `refreshMyProfile` copies again each time the tool opens. Show people with
  `avatarOf` and `nameOf`, which says "tu" for this person and tells apart
  two with the same name.
- **Nobody checks who people say they are**: two with the same name show how
  their id begins, a bundle that is someone else's is refused, and an invite to
  a conversation this device was not added to does not show.
- **Being invited is enough to be in** (`joinThoseInvitedTo`): `queries/invites` gives the
  conversations this device does not follow yet, and the page runs `join-conversation` for each.
- **Staying at the newest message** unless the person has scrolled up.
- **Notifications** (`notifications/`): of an invite too, since nothing said in a
  conversation reaches who has not joined it. They are not rules.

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
- A conversation is Framework7's `messages` and `messagebar`.
