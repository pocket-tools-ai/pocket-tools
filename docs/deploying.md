# Deploying

The app needs one server of its own in the open: the mailbox, which holds
operations and shared tools for phones that are not online at the same
time. It is Dash Chat's mailbox server, at the revision `scripts/mailbox.just`
pins, and it is deployed the way Dash Chat's servers are: nix builds a docker
image, the GitHub container registry holds it, and a DigitalOcean droplet
runs it behind Caddy, which gets the HTTPS certificate.

You need `nix`, `docker` (logged in to `ghcr.io`), `doctl` (logged in to the
DigitalOcean account) and `jq`.

1. Check `.env.production`: the domain the mailbox will answer at and the
   DigitalOcean project its droplet goes in.
2. Run `ENV=production just infra deploy-all`. For the app's current
   version, it builds and pushes the image if the registry does not have it
   yet, creates the droplet, points the domain at it (or prints the A record
   to set, if DigitalOcean does not host the domain's zone), waits for HTTPS
   and checks the health route.

Each step is also a recipe of its own: `build`, `push`, `create-droplet` and
`check` under `just infra mailbox-server`, and `point-domain`, `await-https`
and `check` under `just infra`; `just --list --list-submodules` shows them.

The mailbox keeps what it was handed, a shared tool for a week, on its
droplet's disk: an install link works for a week after the tool was last
shared.

The agent gateway (`crates/agent-gateway`) has no recipe here yet. What it
needs to serve only who signed in and holds a plan, at Google, in the
stores, at RevenueCat and in its own settings, is in
[its design](agent-gateway.md); without those it runs only with `--free`,
which must never be reachable by strangers.
