# Tools server

What agents talk to while they build eines de butxaca: it runs every check
on a tool and hands one that passes to the mailbox, where phones fetch it by
its hash. It keeps nothing itself. Reading the tool (`crates/tool`) compiles its
rules and plays its `scenarios.json`, the same as the app does before
installing; on top of that, `crates/tool-fuzzer` tries every `validate.js` on
made-up operations, as feedback for the agent.

## HTTP API

| Route | Does |
| --- | --- |
| `POST /check` | Runs every check on the `.tool` file in the body, keeping nothing; answers `{ valid, problems, notes }`, where each finding is `{ kind, at, message }`: a stable kind such as `accepts-missing-reference`, the file or operation type it is about, and a sentence. `?seed=` tries other made-up operations |
| `POST /tools` | Runs every check and, if the tool passes, uploads it to the mailbox: `200` with `hash`, `installUrl` and the report; `422` with the report if it fails; `413` over 1 MB |
| `GET /health` | `{ "status": "ok" }` |

Each client IP is rate-limited per route group (uploads, checks), and at most
one check per CPU core runs at a time; beyond that the API answers `503`.

The mailbox is Dash Chat's: it keeps blobs for a week, so an install link
works for a week after the tool was last uploaded or shared. Phones fetch the
tool from it over iroh-blobs; there is no HTTP download.

## Running it

```bash
cargo run -p tools-server -- --addr 127.0.0.1:3001 --mailbox-url http://127.0.0.1:3000
```

`just dev` runs it next to a local mailbox.

Rate limits key on the client IP from `X-Forwarded-For` (falling back to the
socket's peer). Run it behind exactly one proxy that overwrites that header,
as Caddy does by default, and never expose its HTTP port directly.

## Deploying to DigitalOcean

The same way as Dash Chat's servers: nix builds a docker image, the GitHub
container registry holds it, and a droplet runs it behind Caddy, which gets
the HTTPS certificate. The mailbox it hands tools to is deployed next to it:
Dash Chat's mailbox server, at the revision `scripts/mailbox.just` pins. You
need `nix`, `docker` (logged in to `ghcr.io`), `doctl` (logged in to the
DigitalOcean account) and `jq`.

1. Check `.env.production`: the domains the two servers will answer at and
   the DigitalOcean project their droplets go in.
2. Run `ENV=production just infra deploy-all`. For the app's current version
   and each server, the mailbox first, it builds and pushes the image if the
   registry does not have it yet, creates the droplet, points the domain at
   it (or prints the A record to set, if DigitalOcean does not host the
   domain's zone), waits for HTTPS and checks the health route.
   `ENV=production just infra tools-server deploy` does the same for the
   tools server alone.

Each step is also a recipe of its own: `build`, `push`, `create-droplet` and
`check` under `just infra tools-server` and `just infra mailbox-server`, and
`point-domain`, `await-https` and `check` under `just infra`;
`just --list --list-submodules` shows them. The tools server keeps no state,
so a new version is simply a new droplet. The mailbox keeps the tools it was
handed, for a week, on its droplet's disk.
