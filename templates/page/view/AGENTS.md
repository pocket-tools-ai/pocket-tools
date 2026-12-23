# This tool is a page

What an eina de butxaca is, its files and rules and the tool API are in the
guide: the one the app's tool editor gave you, or outside the app
https://einesdebutxaca.cat/agents.md. This file says how this kind of tool
is built. The page's files (`index.html`, `app.js`, `style.css`) are
in `view/ui/`.

A simple website: plain HTML and CSS, with JavaScript only where it helps.
It usually has no `rules/` folder at all, because it shares no data.

It is also where a small tool that shares data starts when it should carry
no libraries: add `rules/topics/` and talk to the app from `app.js`, as the guide
says, and keep the screen made for a phone, light and dark
(`prefers-color-scheme`).

- **No `alert()`, `prompt()` or `confirm()`.** Tools run sandboxed, where
  they do nothing: ask with a `<dialog>`.
- `fetch` reaches the tool's own files, such as `manifest.json`, and nothing
  else.
- **Read-only on the web.** Opened from its link without the app, `readOnly`
  (from `./__api.js`) is `true`, and `#read-only`, a bar along the bottom,
  says it is read-only ("Només de lectura"); tapping it calls `offerApp()`,
  which offers the app. Keep it.
