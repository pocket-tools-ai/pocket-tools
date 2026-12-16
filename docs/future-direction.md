# Future direction

Where the app is meant to go, decided but not started. Nothing here is built
yet; keep new code from closing these paths off.

## A tool outside the app

Today a tool only shows inside this app. We want to get to:

1. **A standalone app for one tool.** A Tauri app that ships a single tool,
   built on `tool-node` the way this app is (one node per tool, so
   `tool-node` must stay usable on its own). This app becomes the launcher
   on top: installing, sharing, versions, change requests, the editor and
   the personal space.
2. **A tool opened from a website, read-only.** A page at a link shows a
   tool and reads its data from the relay, checking each operation itself.
   It cannot write, having no key. For looking at a tool, or trying it,
   before installing it. Needs the relay to verify what it stores first.
3. **Later, maybe: a full node in the browser.** p2panda as WebAssembly,
   reading and writing like an installed app. The full `p2panda` crate does
   not build for the browser today, only `p2panda-core`.

### The shape this asks for

What puts a tool on screen (the `tool:` protocol, the tool-call command,
the events carried to the tool, and the frame with its message bridge) is
pulled out of this app into a reusable piece: a Tauri plugin plus a small
JS package. The frame and its bridge talk to "something that answers a
tool's calls", not to Tauri: in an app that is the Tauri command, on a
website a reader over the relay. The tool's own side, `toolkit/api.js`,
stays the same everywhere.

Before the standalone app: the node moves along its tool's versions by
itself, since there is no launcher to do it.
