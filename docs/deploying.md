# Deploying

The app runs no server of its own for syncing. Its relay, which holds
operations and the blobs they name for devices that are not online at the
same time, is a Supabase project: a table of operations, one of how far each
log goes, the database functions that store and read them, and a public
bucket of blobs, all in `supabase/migrations`; and two Edge Functions, in
`supabase/functions`, the only ways a device stores anything:

- `store-operations` keeps an operation only once p2panda's own checks
  (`supabase/crates/relay-verifier`, built to WebAssembly) find it signed by the
  author its header names, over the body it comes with, and of the topic it
  is sent in; it keeps it at the log and sequence number its header says,
  only as the next one of its log and linked to the one before it, so a log
  has no gaps and no forks. A log it refuses is refused from that operation
  on, and the answer says which and why; every other log is kept.
- `store-blob` keeps a blob only once its verified streaming encoding
  matches the hash it is stored under, so nobody can take a blob's name
  first with other bytes.

Every log change is numbered, so a device asks only what changed since it
last asked about each topic it has open, not how far every log goes. Every
device still checks what it takes in, and blobs in private groups are
encrypted before they leave it.

You need the `supabase` CLI and the Rust toolchain, which the dev shell has,
and Docker running, which `supabase functions deploy` bundles the function
in.

1. Create the project at Supabase, then link this folder to it:
   `supabase link --project-ref <the project's ref>`.
2. Set the agent gateway's secrets ([which](agent-gateway.md#setting-it-up)),
   and run `just supabase deploy`. It checks that they are set, and runs, in
   order:
   - `just supabase build-store-operations`: builds `supabase/crates/relay-verifier` for
     `wasm32-unknown-unknown` and copies it to
     `supabase/functions/_shared/verify.wasm`, which is not committed;
   - `supabase db push`: applies the migrations, which let only the
     functions' key store operations and blobs, and each signed-in key keep
     its own push token and subscriptions. The earlier migrations were
     squashed into it, so the hosted project's history no longer matches:
     on the next deploy, reset its database first
     (`supabase db reset --linked`), which empties the relay;
   - `supabase functions deploy store-operations` and
     `supabase functions deploy store-blob`: upload the functions with
     `verify.wasm`, as `supabase/config.toml` says:
     store-operations only for a device's session token, which the gateway
     checks, and store-blob for the publishable key alone;
   - `supabase functions deploy agent-gateway`.

   The functions reach the database and the bucket with the `SUPABASE_URL`
   and `SUPABASE_SERVICE_ROLE_KEY` Supabase gives every function. Deploy the
   migrations and both functions together: a device of this version stores
   through them, signed in with its key.
3. Let devices sign in with their p2panda key: in the project's Auth
   settings, turn on Web3 (Solana) and add the project's own URL,
   `https://<ref>.supabase.co` and `https://<ref>.supabase.co/**`, to the
   redirect URLs. A device signs its sign-in message for that URL, and Auth
   takes it only from an allowed one. Raise the Web3 sign-in rate limit
   (30 per 5 minutes per IP by default): each device signs in about once an
   hour while it syncs, and many phones share an address behind a carrier's
   NAT.
4. For push notifications, set the Firebase project's service account key:
   `supabase secrets set FCM_SERVICE_ACCOUNT="$(cat service-account.json)"`,
   and upload the APNs key to that Firebase project. Without the secret,
   store-operations stores as before and pushes nothing. The Android app
   needs the same project: add an Android app for `ai.pockettools.pockettools`
   to it, and put its `google-services.json` in `src-tauri/gen/android/`
   (gitignored). The notification plugin reads its keys as the app builds;
   a build without it runs, but never gets a push token.
5. Set `SUPABASE_URL` and `SUPABASE_KEY` in `.env.production` to the
   project's URL and its publishable key. The app is built with them; the
   key is public, like an anon key.

To redeploy only the functions after changing them or the verifier:
`just supabase build-store-operations && supabase functions deploy
store-operations && supabase functions deploy store-blob`.

Nothing the relay keeps expires: an install link keeps working.

Nothing limits how often anyone asks or stores yet. A device asks
`changed_logs` once per round, at most every 2 s while things change and
every 30 s while they don't, and pushes only what the relay lacks; but
anyone with the publishable key can call the functions as often as they
like, and every operation and blob is kept for good. Before opening the
relay to strangers, limit them: Supabase's API gateway has no per-IP rate
limit for PostgREST or Edge Functions, so either put the project behind a
proxy that limits by IP (Cloudflare's rate limiting rules in front of a
custom domain), or have each Edge Function count requests per IP and per
topic in a table and refuse past a limit, and move `changed_logs` and
`operations_above` behind an Edge Function so they are counted too.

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

Locally, `just dev` starts Supabase's own stack in docker
(`supabase start`) and points the app at it; it keeps running between runs,
and `just dev clean` empties it. Each time it builds the verifier, applies
any migration the running database lacks, and restarts a stack started
without the edge runtime. Its edge runtime serves `supabase/functions` of
the checkout that started it. `just e2e` does the same with a stack of its
own, beside that one ([why](agent-gateway.md#in-the-end-to-end-tests)), and
also runs the tests of `supabase/crates/supabase-relay` against it, the
only check of the migrations' functions and of the Edge Function.

The agent gateway is an Edge Function of the same project, deployed with
the others. For now it is free for everybody, up to one amount a week; how to
set that up, and what charging takes, is in
[its design](agent-gateway.md#setting-it-up).

## Servers

A server is a crate with an `image.nix`, its Docker image
(`nix build .#<crate>-image`), and a `deploy.env`: its domain, the port it
listens on, and which settings it gets. Each runs on its own DigitalOcean
Droplet, `<crate>-<ENV>`, with Caddy in front for HTTPS. Today: the tool
viewer.

Once, before the first deploy:

1. `doctl auth init` with a DigitalOcean token, and
   `doctl compute ssh-key import <name> --public-key-file ~/.ssh/id_ed25519.pub`
   if DigitalOcean has none of your keys: every Droplet gets them all.
2. `gh auth refresh -s write:packages`: images are pushed to
   `ghcr.io/pocket-tools-ai` with your `gh` login.
3. The images are public, so the Droplets pull them without signing in. A
   new package starts private: after a server's first push, make it public
   in the package's settings at `github.com/orgs/pocket-tools-ai/packages`.
4. Settings that are secret go in `.env.production.local`, never
   committed: any a server's `deploy.env` names in its `SETTINGS`. The
   rest come from `.env.production`.

Then `ENV=production just deploy` deploys Supabase (`just supabase deploy`)
and every server, creating any Droplet that is missing. It prints each
Droplet's address: point its `DOMAINS` at it, A records, and Caddy gets
the certificate by itself. Later, `ENV=production just droplet deploy
<crate>` deploys one server again, tagged with the commit it was built
from.

## The tool viewer

A tool's link, `https://tool.pockettools.ai/<bundle>#<route>` (the bundle's hash in base64url),
opens the app where it is installed and the tool viewer
(`crates/tool-viewer`) anywhere else: the tool, live and read-only, synced
from the relay like any device. It runs on its own subdomain, `tool.`,
since the main site `pockettools.ai` is static on GitHub Pages, which
can't hand one path to a server. Shared in Catalan, a link is at
`eina.einesdebutxaca.cat`, where the viewer answers too.

Its data is disposable: everything it keeps came from the relay and is
fetched again on the next visit, so the server needs no backups and can be
rebuilt at any time. How to run it, its settings, and the two
`.well-known` files that let the app open these links (which need the
app's signing key's fingerprint) are in [its README](../crates/tool-viewer/README.md).
Point `tool.pockettools.ai` and `eina.einesdebutxaca.cat` at it, behind
one proxy that sets `X-Forwarded-For`.

## Testing what is deployed

`ENV=production just e2e` drives the desktop app against the project in
`.env.production`, and opens shared links in the deployed viewer. It needs
everything deployed, and Web3's sign-in rate limit raised: every test device
signs in from one address. It skips:

- the specs that edit tools, whose answers are the scripted model's;
- whether the relay holds private text in the clear, which reads its database;
- the tests of `supabase-relay` and of the agent gateway, which are for a
  local Supabase.

The usage page's spec passes only while the gateway is free for everybody.
What a run writes stays in the relay. Pushes and links that open the app
are Android's, so they are tried by hand on a phone.

### Installing the app from a tool's link

On Android, the page of a tool sends to the Play Store with a link that says
which tool the app is wanted for, and the app offers it once it is installed. Only
an install through the store tells: neither an APK nor `just android
build-install` does. On a phone whose account is among the testers of the Play
Store's closed testing:

1. uninstall the app, and open a shared tool's link in the browser;
2. tap a button that writes, then "Install the app", and install it from the
   store's page that opens;
3. open it: after the welcome and the name, it offers that tool.

Whoever is not a tester finds no app at that link while testing is closed. The
first time an app gets to the store, Play App Signing's fingerprint goes in
`assetlinks.json` too, or shared links go on opening in the browser: see [the
viewer's README](../crates/tool-viewer/README.md).

## Releasing the app

Pushing a version tag, `v<the version in src-tauri/tauri.conf.json>`, runs
`.github/workflows/release.yml`. It makes a draft release with the app for
Arm and Intel Macs, Linux (AppImage and deb), Windows and Android (the AAB
for Play, and APKs), and pushes the tool viewer's image to
`ghcr.io/pocket-tools-ai/tool-viewer`, tagged with the version and the
commit. Publish the draft by hand once it looks right; deploying the
backend (`ENV=production just deploy`) stays by hand too.

The app is built with `.env.production` and these repository secrets.
Without one, the step that needs it does without:

| Secret | For |
| --- | --- |
| `SENTRY_DSN` | Where the app sends reports. |
| `SENTRY_AUTH_TOKEN`, `SENTRY_ORG`, `SENTRY_PROJECT` | The Sentry release and its debug files. |
| `ANDROID_KEY_BASE64`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` | Signing the Android app: the keystore in base64, its key's alias and their one password. Without them the APKs and AAB are unsigned. |
| `GOOGLE_SERVICES_JSON` | The Firebase project's `google-services.json`, for push notifications. |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Signing and notarizing the Mac app. |
