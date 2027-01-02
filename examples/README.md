# Example tools

Small whole tools for [Eines de Butxaca](https://einesdebutxaca.cat). The app's
tool editor reads `index.json`, and starts from a copy of the one nearest to what
someone asked for, or takes only the parts it needs. You can do the same, by hand
or with your own agent.

Each folder is a complete tool with nothing outside it: zip what is inside
and it installs. Its `README.md` says what it can do, and its `AGENTS.md` how it is
built.

## Adding one

Open a pull request with a folder and its entry in `index.json`:
`description` says what the tool does, `shows` what someone can learn from it
that the others do not show. Keep it small, and give it a `scenarios.json`
with what its rules must accept and refuse.

A tool reads and writes through its `queries/` and `mutations/`, and other tools can call
those its `manifest.json` exports. They meet only on a definition that is word for word the
same. Before writing one, look
for it in the others: `grep -rl '"name": "events"' .`. One is about a kind of
thing many tools have (`events` between two days, `tasks` still to do), and
takes what most would ask with: neither "events tomorrow evening" nor "everything".

An example whose data would be as useful with other people, or alone, exports a query with
all of it, `export-…`, and has `mutations/bring-in`, with which a clone asks its original for it the
first time it opens (`ui/lib/from-the-original.js`, the same in nearly all).

Export only what other tools would ask for, most often one query that lists and one mutation
that adds: the person is asked about each.

What is merged here ends up in people's tools and is read by the model that
edits them, so every pull request is read by a person first.

## Trying them

`node play/server.mjs` shows them at http://localhost:4180, as two people side
by side, on a stand-in for the app that keeps everything in memory.

## Testing them

`pnpm install`, then `test/run.sh` plays each as two people in both looks, with wrong
clocks, slow connections and writes that fail. An example you add needs its own
`test/<folder>.mjs`.
