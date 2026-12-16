# Deploying

The app runs no server of its own for syncing. Its relay, which holds
operations and the blobs they name for devices that are not online at the
same time, is a Supabase project: a table of operations, one of how far each
log goes, two database functions to store and read them, and a public bucket
of blobs, all in `supabase/migrations`; and the `store-operations` Edge
Function, in `supabase/functions`, the only way a device stores operations.
It keeps an operation only once p2panda's own checks
(`crates/relay-verifier`, built to WebAssembly) find it signed by the author
its header names, over the body it comes with; it keeps it at the log and
sequence number its header says, and only as the next one of its log, so a
log has no gaps. Every device still checks what it takes in, and blobs in
private topics are encrypted before they leave it.

You need the `supabase` CLI and the Rust toolchain, which the dev shell has,
and Docker running, which `supabase functions deploy` bundles the function
in.

1. Create the project at Supabase, then link this folder to it:
   `supabase link --project-ref <the project's ref>`.
2. Run `just deploy`. It runs, in order:
   - `just build-store-operations`: builds `crates/relay-verifier` for
     `wasm32-unknown-unknown` and copies it to
     `supabase/functions/store-operations/verify.wasm`, which is not
     committed;
   - `supabase db push`: applies the migrations, the last of which lets
     only the function's key store operations;
   - `supabase functions deploy store-operations`: uploads the function with
     `verify.wasm`, and without checking for a JWT, as `supabase/config.toml`
     says, since devices call it with the publishable key.

   The function reaches the database with the `SUPABASE_URL` and
   `SUPABASE_SERVICE_ROLE_KEY` Supabase gives every function; there is no
   secret to set.
3. Set `SUPABASE_URL` and `SUPABASE_KEY` in `.env.production` to the
   project's URL and its publishable key. The app is built with them; the
   key is public, like an anon key.

To redeploy only the function after changing it or the verifier:
`just build-store-operations && supabase functions deploy store-operations`.

Nothing the relay keeps expires: an install link keeps working.

Devices that are online together also reach each other directly: on the
local network through mDNS, and over the internet through an iroh relay,
which gets them through NATs. Every device homes on the same one, n0's
public relay in Europe, so a device is reached by its key alone, and a
tool's node dials the tool's author and everyone else it has a valid
operation of, in the tool's topics or among its change requests: all of
them when it starts, and each new one as it arrives. `IROH_RELAY_URL`,
when the app is built or run, names another. n0 runs its public relays
for development and limits them: a relay of n0's paid service, or our own
`iroh-relay`, takes its place by that setting.

Locally, `just dev` and `just e2e` start Supabase's own stack in docker
(`supabase start`) and point the app at it; it keeps running between runs,
and `just dev clean` empties it. Each time they build the verifier, apply
any migration the running database lacks, and restart a stack started
without the edge runtime. Its edge runtime serves `supabase/functions` of
the checkout that started it. `just e2e` also runs the tests of
`crates/supabase-relay` against it, the only check of the migrations'
functions and of the Edge Function.

The agent gateway (`crates/agent-gateway`) has no recipe here yet. What it
needs to serve only who signed in and holds a plan, at Google, in the
stores, at RevenueCat and in its own settings, is in
[its design](agent-gateway.md); without those it runs only with `--free`,
which must never be reachable by strangers.
