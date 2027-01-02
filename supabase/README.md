# Supabase

Everything the app runs on Supabase, in one folder that deploys as one
project: the relay of every tool's operations and blobs, the sign-in with a
p2panda key, and the push notifications the relay sends as it stores. Next to
it, and using none of it, the agent gateway: who pays for the tool editor's
models ([its page](../docs/agent-gateway.md)).

```
config.toml          # Sign in with Solana on, rate limits, the functions
migrations/          # the relay's tables, the push tables, the invite links,
                     # their functions;
                     # the agent gateway's, in a migration of its own
functions/
  _shared/           # the verifier (built to verify.wasm), service calls, FCM
  store-operations/  # verifies, stores, and pushes what it newly stored
  store-blob/        # verifies a blob against its hash and stores it
  agent-gateway/     # sign-in, plans, credits, the coding model and voice
tests/
  agent-gateway/     # against the tests' local stack: `just supabase test-agent-gateway`
  scripted-model/    # Claude and ElevenLabs for the gateway in `just e2e`
  claude-events.ts   # what Claude streams, for both
crates/
  relay-verifier/    # p2panda's checks, built to WebAssembly for the functions
  supabase-relay/    # the Rust client: sign-in, sync, blobs, push registration
supabase.just        # build verify.wasm, start the local stack
```

The CLI finds this folder from the root of the repository.

## Signing in

A device signs in with its p2panda key through Supabase Auth's Sign in with
Solana: both are ed25519 over the raw message, so the key, written in base58,
is the wallet address. The session's user carries the key as
its Web3 identity, which the push tables' row-level security reads; the
gateway checks the session for store-operations (`verify_jwt`), and the
function that it is a Web3 sign-in's. One session per device, signed in for
again when it runs out or Auth turns it down. See
`crates/supabase-relay/src/sign_in.rs`.

## Invite links

An invite link carries a code, and `invite_links` says which tool it stands
for: the key of whoever made it and the bundle whoever opens it installs. Resetting the
link gives the tool another code, and the one before leads nowhere. Nobody
reads the table itself, only through its functions:

- `open_invite_link(code)`, for anyone: the author and the bundle, or null.
- `invite_code_of(author, network_id)`, for whoever has the tool, to invite others.
- `publish_invite_link(author, network_id, bundle, authors)` and
  `reset_invite_link(author, network_id, bundle, authors)`, for a device signed in
  with its key: the code, or null if it may not change that link. A tool's first
  link is made under one's own key, as `author`. From then on, those in its
  `authors` change it, and say who may from then on.

The database does not check that the key made the tool, nor who its authors are:
it goes by what whoever may change the link says. Whoever opens a code
must check that `author` is the one the bundle's genesis names: otherwise
anybody who has a tool could make a link to it that its authors can't reset.

## Push notifications

A device registers its FCM token (`push_tokens`) and the topics it follows in
each network (`push_subscriptions`), each row its own key's only. When
store-operations stores an operation the relay did not hold before, it sends
every subscriber of that network and topic but its author and its uploader a
data push of `{ title: "<network>.<topic>", body: "<hash>" }` (the shape the
notification plugin reads a push as), with `mutable-content` for the iOS
extension, after answering the device.

Secrets the function reads, one Firebase project for the app:

- `FCM_SERVICE_ACCOUNT`: the service account key, as JSON.

The local Supabase reads it, on one line, from `supabase/functions/.env` (ignored by
git) as it starts, so pushes reach a phone from `just dev` too.

Without it, operations are stored as before and nothing is pushed.
