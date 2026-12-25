# Future direction

Where the app is meant to go, decided but mostly not started; what is
built says so. Keep new code from closing these paths off.

## A tool outside the app

Today a tool only shows inside this app. We want to get to:

1. **A standalone app for one tool.** A Tauri app that ships a single tool,
   built on `tool-node` the way this app is (one node per tool, so
   `tool-node` must stay usable on its own). This app is the launcher
   on top. What it does with many tools (installing and removing them,
   sharing, versions, change requests, the calls between them, and the
   personal space that records it all) is already apart from it, in
   `crates/tools-runtime`, which knows nothing of Tauri or of a screen: a
   program with several tools and no app is built on that. The app keeps
   the windows, the links, the notifications, the dialogs and the editor.
2. **A tool opened from a website, read-only.** Built, differently than
   first thought: rather than reading the relay from the browser, which
   would mean the rules running there too, the tool viewer
   (`crates/tool-viewer`) runs the tool's node on a server, as any device
   does, and the browser only shows the tool's frame, whose calls reach that
   node over a WebSocket. It cannot write: what would offers the app. See
   its README.
3. **Later, maybe: a full node in the browser.** p2panda as WebAssembly,
   reading and writing like an installed app. The full `p2panda` crate does
   not build for the browser today, only `p2panda-core`.

### The shape this asks for

What puts a tool on screen (the `tool:` protocol, the tool-call command,
the events carried to the tool, and the frame with its message bridge) is
pulled out of this app into a reusable piece: a Tauri plugin plus a small
JS package. The frame and its bridge talk to "something that answers a
tool's calls", not to Tauri: in an app that is the Tauri command, on the
web the tool viewer's socket. The tool's own side, `toolkit/api.js`,
stays the same everywhere. Begun: how a tool's folder is served, with its
policy, is `crates/tool-frame`, which the app and the tool viewer share;
the frame's bridge is still written twice, in `ui/src/lib/ToolFrame.svelte`
and `crates/tool-viewer/page/host.js`.

Before the standalone app: the node moves along its tool's versions by
itself, since there is no launcher to do it. What a version is worth, editing
the tool, asking for changes and answering them is already the node's
(`crates/tool-node`, `versions`): what is left is moving to the version it
finds, which `crates/tools-runtime` does today.
