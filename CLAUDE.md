# einesdebutxaca

Design docs live in `docs/`. Read [docs/future-direction.md](docs/future-direction.md)
before reshaping how a tool is shown or how `tool-node` is used: we want a
tool to run as a standalone app and to be readable from a website later, so
`tool-node` stays usable on its own (one node per tool) and the tool frame
must not assume Tauri.
