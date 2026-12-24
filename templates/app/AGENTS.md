# This tool is an app

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this kind of tool
is built. The page's files (`index.html`, `app.js`, `style.css`, `lib/`) are
in `ui/`, and the rules in `rules/topics/`.

Lists, trackers and everyday tools with a top navbar, built for a phone
screen first.

## This tool

Rewrite this section for the tool you make, and keep it true: it is what the
next agent reads to change the tool without breaking its data.

A shared list where each item has comments. Two public topic types:

`topic('items')`, one for the whole tool:

- `add-item` `{ text }`: anyone adds an item.
- `edit-item` `{ item, text }`: `item` is the hash of the `add-item`. Only
  its author may.
- `remove-item` `{ item }`: only the item's author may.
- `check-item` `{ item, done }`: anyone ticks an item or unticks it; the
  latest one counts.
- `set-name` `{ name }`: the name others see next to what you add; your
  latest one counts.

`topic('comments', itemHash)`, one per item, found as the item shows:

- `add-comment` `{ text }`: anyone comments on that item.

## How it is built

Three ideas, all Framework7's own (core, no framework on top), loaded as the
global `Framework7` from `lib/framework7-bundle.min.js` with
`lib/framework7-bundle.min.css`:

- **A component for each screen.** A function that is given `props` and a
  context, and returns the function that draws it with `$h`:

  ```js
  async function Comments(props, context) {
  	const { $h, $f7 } = context;
  	const { comments, topicId } = await commentsOf(context, props.item);
  	return () => $h`<div class="page">… ${comments.value.map(comment => $h`<li key=${comment.hash}>${comment.payload.text}</li>`)} …</div>`;
  }
  ```

  Framework7 changes only what differs on each redraw, so rows keep their
  nodes, an open swipeout stays open, and what is in `${…}` is always text,
  never markup: what people type is safe to show. Docs:
  https://framework7.io/docs/router-component
- **`topicStores` for the data** (`lib/logs.js`). Say once, at the top of
  `app.js`, what a type of topic works out from its operations:
  `const itemsOf = topicStores('items', { items: itemsFrom, names: namesFrom })`.
  Each function is given every operation of the topic, from all authors, in
  an order that is the same on every device. A component then opens the
  topic it shows, `const { items, names, topicId } = await itemsOf(context)`,
  or the one of a key, `await commentsOf(context, props.item)`, and reads
  `items.value` as it draws. It redraws whenever that changes. Components on
  the same topic share it, and it closes when the last of them goes.
- **Routes to move between screens**, in `new Framework7({ routes })`. Opening
  something is a link, `<a href="/comments/${item.hash}/">`, and what is
  after `:` in the route's path reaches the component as a prop
  (`props.item`). A popup is a route too (`popup: { component }`), closed
  with `$f7router.back()`. `index.html` holds only the empty main view.

And:

- `lib/sandbox.js` must load before Framework7: tools run in a sandbox where
  reading `navigator.serviceWorker` throws, and Framework7 reads it as it
  starts. Leave it as it is.
- **No `alert()`, `prompt()` or `confirm()`.** In that sandbox they do
  nothing: ask with `$f7.dialog`.
- Never edit the files in `lib/` other than adding your own.

- **A loading screen from the first frame.** `index.html` sets Framework7's
  look and dark mode before anything shows, and `#loading` holds Framework7's
  spinner on the page's ground until `app.js` takes it away at the first
  `pageInit`. Keep both, and the `#loading` colours in `style.css` if you give
  Framework7 a `primary` colour of your own.
- **Read-only on the web.** Opened from its link without the app, `readOnly`
  (from `./__api.js`) is `true`: `app.js` then adds a `toolbar-bottom` to the
  main view that says it is read-only ("Només de lectura"), and tapping it
  calls `offerApp()`, which offers the app. Keep it, on every screen;
  Framework7 makes room for it.

## Shape of `app.js`

1. Get `me()` and the ids of the topics the tool always has, to write to.
2. One plain function per thing worked out from a topic's operations,
   building a map by hash in two passes over them, in order: first every
   `add-*` puts an entry in, then the operations about one (`edit-*`,
   `remove-*`, …) find it by the hash in their payload and change it.
   Operations are ordered by their authors' clocks, and a phone whose clock
   is behind can put an edit before the item it is about: in one pass, it
   would be lost. Ignore those whose entry is missing: it was removed. Then
   `topicStores` for each topic type, naming them.
3. `write`, which calls `createOperation` and shows a toast if it fails.
4. A component per screen, and small ones for a part of a row that follows
   a topic of its own (`CommentCount`).
5. `new Framework7` with the routes, then the `route` the address names, if
   it does: a notification's `route` opens the tool there when tapped.

What to keep to, or the screen stops following the data:

- **Open topics at the top of a component, never inside the function it
  returns.** That one runs on every redraw.
- **Draw only from `.value`s, props and `$ref`s.** State of a screen that is
  not in a topic, such as the open tab, is `const tab = $ref('all')` from the
  context: setting `tab.value` redraws. A plain variable does not.
- **Handlers only write**: `@click=${() => write(…)}`, `@click.prevent` on a
  link. The screen changes when the new operation comes back through the
  topic, never by hand.
- **Give every row of a list a `key`**, the hash of what it shows.
- **An input's `value` is worked out once**, before the function that draws
  (`textAtOpening` in `ItemPopup`), so that a redraw never writes over what
  someone is typing.
- **A part that follows its own topic is its own component**, placed as
  `<${CommentCount} item=${item.hash} />`. The list around it cannot see
  into those topics, so it cannot sort or filter its rows by them: what a
  list is ordered by must be in the list's own topic.

Patterns this template shows, to reuse:

- **Only the author may change something**: the rule looks the item up and
  compares authors (`rules/topics/items/ops/edit-item/validate.js`). Put such
  checks in the rules, never only in `app.js`: anyone can write to a public
  topic, and only the rules hold for everyone. A rule sees an operation as
  `{ author, type, payload, blobs, rules }`: its `hash` and `timestamp` come
  with the signature, after the rules are asked, so only the page reads them.
- **Names**: the app keeps none. A `set-name` operation, a map of the latest
  name per author worked out from the topic, and "tu" for whoever `me()` is.
- **Adding and editing in one popup with two addresses**, `/item/new/` and
  `/item/:item/edit/`, opened from the `+` button or from a row's swipeout,
  which only the author's rows have.
- **A topic per thing, found while the tool runs**: each item's comments are
  `topic('comments', itemHash)`, opened by the row that counts them and by
  the page that lists them. A rule sees only its own topic, so
  `add-comment` cannot check that the item exists.
- **A rule checks what it refers to**: `item` in `check-item`, `edit-item`
  and `remove-item` holds the hash of an `add-item`, so each rule looks it up
  with `ctx.get` and refuses when it is of another type. `ctx.get` always
  gives an operation, never `null`: naming one that was refused, or one
  written under later rules, stops the rule there and refuses the
  operation, and a device that gets an operation before the one it names
  holds it until that one arrives and is judged. One of another topic is
  never answered: the operation naming it waits for ever. Every reason an
  operation is refused is listed under "When an operation is refused" in
  the editor's instructions. The check tries every rule with references to
  the wrong type.
- **`scenarios.json`** says what this tool means each rule to do: steps it
  must accept and steps it must refuse (such as someone else editing your
  item). The app plays them before installing the tool, and refuses it if
  one goes the other way. A later step names an earlier one by
  `{ "$step": "pomes" }`. Add steps for every operation type you add.

## The look: Framework7 for everything

The tool must look and behave like a native app: Material on Android, iOS on
an iPhone, light or dark as the phone is. Framework7 does all of that on its
own (the theme the app names in the address, `darkMode: 'auto'`) as long as the screen is made only
of its components. So:

- **Build every part of the screen from Framework7 components**, with their
  documented HTML structure and classes: `navbar`, `toolbar`/`tabbar`, `list`
  (with `item-content`, `item-media`, `item-after`, swipeouts, sortable),
  `card`, `block`, `button`, `segmented`, `chip`, `badge`, `fab`, `searchbar`,
  form inputs (`item-input`, `checkbox`, `radio`, `toggle`, `stepper`,
  `range`), `progressbar`, `skeleton` for loading. Overlays through the JS
  API, on `$f7` in a component: `$f7.dialog`, `$f7.actions`, `$f7.sheet`,
  `$f7.toast`, `$f7.popover`; a popup is a route. Docs: https://framework7.io/docs/ (version 9).
- **Do not make your own boxes, buttons, cards, lists or controls**, and do
  not restyle Framework7's: no custom colors, borders, shadows, radii, fonts
  or spacing on its components.
- Colors come from Framework7's CSS variables (`--f7-theme-color`,
  `--f7-text-color`, …), never written by hand, so dark mode keeps working. To
  give the tool its own accent, pass `colors: { primary: '#…' }` to
  `new Framework7` and nothing else.
- Icons: Framework7's icon fonts are in `lib/` and loaded, so write icons as
  Framework7's docs do, one per theme:
  `<i class="icon f7-icons if-not-md">xmark</i><i class="icon material-icons md-only">close</i>`.
  The text inside is the icon's name in that font, in English: never a word
  for people such as "tancar", which shows as text. Names are listed at
  https://framework7.io/icons/ (f7-icons) and https://fonts.google.com/icons
  (material-icons). A button with only an icon needs an `aria-label`.
  A `fab` is Material's alone: give it `md-only`, and one Material icon (a
  second `<i>` would be taken for its open state and hidden).
- Navbar actions follow each platform: on iOS they are words (`Cancel·la`,
  `Desa`, `Comenta`); on Android, Material's app bar actions are icons, and a
  popup that edits closes with `close`. Write both, one per theme:
  `<a href="#" class="link popup-close" aria-label="Cancel·la"><span class="if-not-md">Cancel·la</span><i class="icon material-icons md-only">close</i></a>`.
- Adding something: on Android a floating button (`fab md-only`); on iOS a
  `plus` in the navigation bar (`link icon-only ios-only`), since iOS apps
  have no floating buttons. Confirming a popup (`Desa`) is the same: on
  Android a floating button with `check`, on iOS the word in bold (`<b>`) in
  the navigation bar, as iOS's own sheets have it. `ItemPopup` draws each
  only in its own look (`$theme.md`, `$theme.ios` from the context), so the
  two can share an `id`.
- On Android the navbar is the page's own ground until the page scrolls
  under it: `navbarClass($theme)` adds Framework7's `navbar-transparent`
  there, and `style.css` keeps its title showing. Give every page's navbar
  that class.
- A form is its inputs, in a plain `list`: no `list-strong` or `inset`
  panel around them.
- A confirmation names what it does on its button (`Esborra`, not
  `D'acord`), and a destructive one is `color: 'red'`. Framework7's own
  dialog buttons are set in Catalan in `new Framework7({ dialog })`.
- A component made through `$f7` (`$f7.calendar.create`, `$f7.picker.create`)
  calls its `on` handlers while `create` is still running, before the
  variable it returns exists: attach them after, `calendar.on('change', …)`.
  Framework7 names months and days in the phone's language already.
- `style.css` is only for what Framework7 has no component for, such as the
  board of a game or a chart, and for small layout touches (a gap, a width).
  If it grows past a few rules, look for the component you missed.
