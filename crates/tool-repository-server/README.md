# Tool repository server

An always-on node of the tool repository: it keeps eines de butxaca that pass
every check, serves them to phones over iroh, and gives agents and browsers an
HTTP API. The store is `crates/tool-repository` and the checks are
`crates/tool-checks`, which the app runs too, so a tool this server accepts is
one the app installs. Phones serve the tools they installed the same way, but
only this server keeps tools others push to it.

## HTTP API

| Route | Does |
| --- | --- |
| `POST /check` | Runs every check on the `.tool` file in the body, storing nothing; answers `{ valid, problems, notes }`, where each finding is `{ kind, at, message }`: a stable kind such as `accepts-missing-reference`, the file or operation type it is about, and a sentence. `?seed=` tries other made-up operations |
| `POST /tools` | Runs every check and keeps the tool if it passes: `201` new or `200` already kept, with `hash`, `installUrl` and the report; `422` with the report if it fails; `413` over 1 MB |
| `GET /tools/{hash}` | The `.tool` file; counts a download |
| `GET /health` | `{ "status": "ok", "endpointId": … }`: the iroh endpoint id the app fetches from and pushes to |

Each client IP is rate-limited per route group (uploads, checks, reads), and
at most one check per CPU core runs at a time; beyond that the API answers
`503`.

Over iroh, the server speaks iroh-blobs on UDP port 11204: it serves only
tools it keeps (each completed fetch counts as a download) and accepts tools
pushed by phones, which it keeps only if they pass its checks. Tools are not
deleted on a schedule: when the store passes 80% of its quota, the tools with
the lowest score (uploads, downloads and re-shares, halving every week) go
until it is under 60%.

## Running it

```bash
cargo run -p tool-repository-server -- --data-dir /tmp/tool-repository --addr 127.0.0.1:3000
```

`--help` lists the rest: the iroh port and the quota.

Rate limits key on the client IP from `X-Forwarded-For` (falling back to the
socket's peer). Run it behind exactly one proxy that overwrites that header,
as Caddy does by default, and never expose its HTTP port directly.

## Deploying to DigitalOcean

The same way as Dash Chat's servers: nix builds a docker image, the GitHub
container registry holds it, and a droplet runs it behind Caddy, which gets
the HTTPS certificate. You need `nix`, `docker` (logged in to `ghcr.io`),
`doctl` (logged in to the DigitalOcean account) and `jq`.

1. Check `.env.production`: the domain the server will answer at and the
   DigitalOcean project its droplet goes in.
2. Run `ENV=production just infra deploy`. It builds and pushes the image for
   the app's current version if the registry does not have it yet, creates
   the droplet, points the domain at it (or prints the A record to set, if
   DigitalOcean does not host the domain's zone), waits for HTTPS and checks
   the health route.

Each step is also a recipe of its own (`just infra build`, `push`,
`create-droplet`, `point-domain`, `await-https`, `check`); `just --list infra`
shows them. The droplet keeps its state in `/data`; a new version is a new
droplet, so copy `/data` across to keep the tools and the iroh identity.
