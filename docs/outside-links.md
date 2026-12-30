# A tool's links to the web

An **outside link** is an `http` or `https` address that is not in the tool's
own folder. A tool has them as any page does, with `<a href>` or
`window.open`, and the app opens them **outside the tool**: the system gives
each to its browser, or to the app it has for that site, such as YouTube's.

The tool's frame could not open them itself: its sandbox lets it open no
window, and a site loaded in the frame would take the tool's place.

## What the person decides

They are asked when they tap a link, over the tool, with the domain it goes to:

- **Permet sempre**: this tool opens any link they tap from then on.
- **Només aquesta vegada**: this link alone. The question names where it goes,
  so the answer is no more than that.
- **No ho permetis**: none, and a toast says so at each tap: a link that does
  nothing looks broken.

It is kept in their personal space, one answer for each tool
(`SetOutsideLinksPermission`), and is changed in the tool's **Permisos** page.
Deleting the tool forgets it. In the tool editor a draft's links open too: it
asks each time, and nothing is kept.

The question shows a globe, not the site's icon. The app would have to ask the
site for it before the person decides, and here the tool alone chose the
address, which could carry its data.

## Only as the person taps

A tool allowed always could otherwise send its data out in an address at any
time, or take the person away from it. The app does not take the tool's word:
the browser marks the app's own page as tapped (`navigator.userActivation`) when
the person taps in a frame of it, and one link a second opens at most. Where a webview doesn't have that (before
Safari 16.4), no link opens.

The browser says that they tapped, not on what. So a tool allowed always can
still open a link of its choice when they tap anything in it, with whatever it
put in the address: they see where it took them.

## In the tool's page

`toolkit/outside-links.js` is loaded before any code of the tool's. It sees each
tap first, and asks the app once the tool's own code has run, so:

- a tool that handles the tap itself (`preventDefault`) opens nothing;
- one that stops the event on its way doesn't lose the link;
- the browser never follows the link itself, so the frame stays on the tool,
  though to the tool's code its event looks as if it would;
- the link gets the class `external`, by which Framework7 leaves it alone.

`window.open` always returns `null`. A tool that sets `location` to an address
of the web still loses its page.

## Where it is different

- On the web, where a tool can only be looked at, a link opens in a new tab,
  and nobody is asked: the browser is where they are already.
- In the page the editor's check renders, none opens.

## Where the code is

| Where | Its part |
| --- | --- |
| `toolkit/outside-links.js` | The links in the tool's page |
| `ui/src/lib/outside-links.ts` | Whether the person tapped, and asking them |
| `crates/tools-runtime`, `outside_links` | What they said |
| `src-tauri/src/commands/outside_links.rs` | Handing it to the system |
| `crates/tool-viewer/page/host.js` | The new tab, on the web |
