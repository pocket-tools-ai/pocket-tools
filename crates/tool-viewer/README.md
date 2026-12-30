# tool-viewer

What a shared tool's link opens without the app. A tool's link is
`https://tool.pockettools.ai/<invite code>#<route inside the tool>`, the
code in base64url (22 characters), such as `…/<code>#/item/abc/`. The relay
knows which tool the code stands for, until the tool's author resets the link
([Invite links](../../supabase/README.md#invite-links)). Where inside the tool
goes after the `#`, which browsers never send to the server:

- where the app is installed, the phone opens it in the app (App Links on
  Android, Universal Links on iOS), at that route;
- anywhere else, the browser gets this server, which shows the tool itself,
  live, at that route, to look at only.

The app shares links at `eina.einesdebutxaca.cat` instead when it speaks
Catalan. The viewer answers there too, under that address.

`pockettools.ai` and `einesdebutxaca.cat` stay the static websites (Cloudflare
Pages) that say what pocket-tools is, and the viewer sends each visitor to
the one of the address they came by; it has its own subdomains, `tool.` and
`eina.`, since Pages can't hand one path to another server.

## How it shows a tool

The same way the app does, with the same code:

1. Every visit asks the relay what tool the link's code stands for, also when
   the tool is open already or was fetched before. It must be a link the
   tool's own author made. If the code leads nowhere, or the relay can't say,
   nothing is shown. While someone looks, it is asked again every ten seconds,
   and once the link was reset the page shows the tool no more; if the relay
   doesn't answer then, they go on looking.
2. The first visit to a tool fetches its bundle from the relay, checks
   that its author published that version (as installing it does), and opens
   a node of the tool's network (`tool-node`), on the author's newest version.
   A link to a version the author never published opens the newest one they
   did: anyone can make such a link, and the tool's other visitors wait while
   it opens.
3. The page puts the tool's files in a sandboxed frame, each served with the
   policy that keeps it to its own folder (`tool-frame`, as in the app).
4. The tool calls its API as in the app; the page passes each call over a
   WebSocket to the node, which answers from its stores and tells the page
   what the tool hears (new operations, short-lived messages).
5. Whatever would write (`createOperation`, `storeBlob`, `sendEphemeral`, the
   private-topic calls, `myKeyBundle`) is refused: the page offers the app in
   Framework7's dialog, as the app's own dialogs look, and once it is
   closed, the tool's call rejects. `readOnly` from `./__api.js` is `true`
   and `me()` is `null`. The example tools keep the buttons that write, and
   where nothing would be written yet, as with the one that adds, they open
   the same dialog through the tool API's `offerApp()`. It says that this is
   a tool of the app, and the two steps to use it: download the app, and come
   back to the page to add the tool, which opens the app at the same route by
   its `einesdebutxaca://` link. A page can't know whether the app is there,
   so it offers both, stays open while the app is downloaded, and closes if
   the page goes out of sight after the second, as when the app opens over
   it. Without the app that does nothing, or Safari says that it can't open
   the link. On Android the first step is the Play Store, whose link carries the
   tool and the route as its `referrer`: the app reads it as it first opens
   (`crates/tauri-plugin-install-referrer`) and offers the tool by itself, so
   the second step is only to open it. Private topics are never shown: the
   viewer's key joins none.

The page around the tool has nothing of its own on screen: the tool takes
all of it. Its Framework7 (core and the dialog) is bundled from the
interface's by `just viewer-framework7`, into `page/`.

A tool runs once for everyone who looks at it, whichever of its links they
came by, and always on its author's newest version. When a newer one is
published, the next visit moves it there, waiting for the version its link
names if it has not come yet, and the pages already open follow, at the route
they were at. With no new visit, they do within some ten seconds of its files
arriving.

A tool's node closes ten minutes after nobody looks at it, and lets go of
its blobs, which fill the disk the most; its operations stay, so the next
visit is quick. A tool nobody has looked at for a week is let go of
altogether.

## Its data is disposable

Nothing here is the only copy of anything. The bundles, operations and
blobs all come from the relay, and the viewer's key writes nothing anyone
reads. Delete `DATA_DIR`, or the whole server, whenever: no backups. The next
visit to each tool syncs it again, which only makes that first visit slower.
Keep it that way: the viewer must never become the only place something is.

## Running it

`just dev` runs one against the local Supabase, and sets the app's
`VIEWER_URL` to it: the links the app shares then open it. `ENV=production just droplet deploy
tool-viewer` runs it on its Droplet ([deploying](../../docs/deploying.md#servers)).
By hand:

```sh
SUPABASE_URL=… SUPABASE_KEY=… cargo run -p tool-viewer -- \
  --public-urls http://127.0.0.1:3000 --app-sites https://pockettools.ai \
  --data-dir ./data
```

| Setting | Default | |
| --- | --- | --- |
| `ADDR` | `0.0.0.0:3000` | Where it listens. |
| `PUBLIC_URLS` | `https://tool.pockettools.ai,https://eina.einesdebutxaca.cat` | Where browsers reach it, with commas between the addresses; a tool's files may load only from their folder here. |
| `APP_SITES` | `https://pockettools.ai,https://einesdebutxaca.cat` | The website for each of `PUBLIC_URLS`, in their order: "get the app" goes to its `/download/`, but on Android to the Play Store, and `/` to the site itself. |
| `DATA_DIR` | `./data` | What it syncs. Disposable. |
| `SUPABASE_URL`, `SUPABASE_KEY` | | The relay, as the app's. |
| `IROH_RELAY_URL` | n0's in Europe | Where the app's devices home, to reach them directly. |
| `WELL_KNOWN_DIR` | | `assetlinks.json` and `apple-app-site-association`, served at `/.well-known/`. |

It belongs behind exactly one proxy that sets `X-Forwarded-For` (Caddy does),
which the per-address limit on opening tools reads.

## Opening links in the app

The phone opens a link in the app only once the domain says the app may:
`WELL_KNOWN_DIR` must hold

- `assetlinks.json`, with the app's package name and the SHA-256 fingerprint
  of the key that signs it (Play App Signing's, for builds from the Play
  Store);
- `apple-app-site-association`, with the app's team and bundle id under
  `applinks`, once there is an iPhone build.

`well-known/` holds both with the app's ids, and the fingerprints of the
release key (for builds installed by hand) and of Play App Signing's key (for
builds from the Play Store); the Apple team is still a placeholder.
