# Deploying

The app runs no server of its own for syncing. Its relay, which holds
operations and the blobs they name for devices that are not online at the
same time, is a Supabase project: a table of operations, two functions to
store and read them, and a public bucket of blobs, all in
`supabase/migrations`. Supabase checks nothing: every device checks what it
takes in, and blobs in private topics are encrypted before they leave it.

You need the `supabase` CLI, which the dev shell has.

1. Create the project at Supabase, then link this folder to it:
   `supabase link --project-ref <the project's ref>`.
2. Run `just deploy`, which applies the migrations (`supabase db push`).
3. Set `SUPABASE_URL` and `SUPABASE_KEY` in `.env.production` to the
   project's URL and its publishable key. The app is built with them; the
   key is public, like an anon key.

Nothing the relay keeps expires: an install link keeps working.

Locally, `just dev` and `just e2e` start Supabase's own stack in docker
(`supabase start`) and point the app at it; it keeps running between runs,
and `just dev clean` empties it.

The agent gateway (`crates/agent-gateway`) has no recipe here yet. What it
needs to serve only who signed in and holds a plan, at Google, in the
stores, at RevenueCat and in its own settings, is in
[its design](agent-gateway.md); without those it runs only with `--free`,
which must never be reachable by strangers.
