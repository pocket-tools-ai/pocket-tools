# This tool is an app

Lists, trackers and everyday tools with a top navbar, built for a phone
screen first.

## How it is built

- **Framework7** (core, no framework on top) gives the look: write its HTML
  structure and CSS classes directly (`page`, `navbar`, `list`, `item-content`,
  `button`, `fab`, `sheet-modal`…). It is loaded as the global `Framework7`
  from `lib/framework7-bundle.min.js`, with `lib/framework7-bundle.min.css`.
- **Signalium** (`lib/signalium.js`) holds state: `signal(value)` for something
  that changes, `reactive(() => …)` for what is worked out from signals, and
  `watcher(() => …)` with `addListener` to redraw when the result changes.
- `lib/logs.js` exports `ops(ref)`: a reactive function returning every
  operation of a topic, from all authors, in an order that is the same on every
  device. `logs(ref)` gives the same data as one log per author. Derive what
  the screen shows from them with `reactive`; never keep a second copy.
- `lib/sandbox.js` must load before Framework7. Leave it as it is.
- Never edit the files in `lib/` other than adding your own.

## Shape of `app.js`

1. Start Framework7.
2. Find the tool's topic with `listTopics()`, or create it the first time.
3. `ops(topic)` → `reactive` state → a function that redraws the list.
4. Event handlers call `createOperation` and nothing else: the screen changes
   when the new operation comes back through the log.

Build DOM nodes with `document.createElement` and `textContent`, never by
joining strings into `innerHTML`: what people type must not become markup.
