# Agent gateway

Holds the keys of the models the tool editor uses, so that phones hold none,
and takes what each call cost from whoever signed in and holds a plan.
[The design](../../docs/agent-gateway.md) lists its routes and every
setting; [the tool editor](../../docs/tool-editor.md) is what calls it.

## Running it

```bash
ANTHROPIC_API_KEY=… ELEVENLABS_API_KEY=… ELEVENLABS_AGENT_ID=… cargo run -p agent-gateway -- --free --addr 127.0.0.1:3002
```

With `--free` nobody is charged and anybody may call: never where strangers
can reach it.

`ENV=local just dev` runs it next to the local Supabase, with
the keys in `.env.local` (see `.env.local.example`), and starts the app with
`AGENT_GATEWAY_URL` pointing at it. A key left out turns that half off.
`just dev voice-agent` writes the voice agent to ElevenLabs, and makes it the
first time: its id is `ELEVENLABS_AGENT_ID`.

Rate limits key on the client IP from `X-Forwarded-For` (falling back to the
socket's peer). Run it behind exactly one proxy that overwrites that header,
as Caddy does by default, and never expose its HTTP port directly.
