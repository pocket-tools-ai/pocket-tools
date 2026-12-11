# Agent gateway

Holds the keys of the models the tool editor uses, so that phones hold none.
See [the tool editor](../../docs/tool-editor.md).

## HTTP API

| Route | Does |
| --- | --- |
| `POST /session` | Signs someone in with the token the phone's own sheet gave for them: `{ provider, token }` in, `{ session }` out, where the provider is `google` or `apple`. `401` for a token they did not sign for this app |
| `POST /purchases` | Passes the plan a phone bought, `{ platform, token, product }`, on to RevenueCat for whoever is signed in. `204`; `401` without a session; `400` for a store whose purchases the gateway has no key to pass on |
| `POST /coding/messages` | Relays a [Messages API](https://platform.claude.com/docs/en/api/messages/create) call to the coding model and answers what it answered, errors too. Of the body it passes on `system`, `messages`, `tools` and `tool_choice`; it sets `model` and `cache_control` itself, caps `max_tokens`, and refuses tools the provider would run itself. `401` without a session; `402` without credits left; `429` while the account pays for another call; `502` if the provider refuses the gateway itself. `503` without a key |
| `GET /voice/live` | A WebSocket to the [Live API](https://ai.google.dev/api/live) through the gateway. The first message is `{ "session": … }`, the second the Live API's `setup`, whose `model` the gateway sets and whose tools may only be functions the phone answers itself; from then on everything is passed along both ways. Closes with `4401` without a session, `4402` without credits or when they run out, `4400` if it began wrong, `1011` if the model can't be reached. `503` without a key |
| `GET /health` | `{ "status": "ok" }` |

Sessions travel as `Authorization: Bearer …`. Each client IP is rate-limited
per route: 30 coding calls a minute after a burst of 60, and 3 of the others
a minute after a burst of 10.

**Who pays**: whoever signed in and holds a plan bought in the
App Store or Google Play, from credits RevenueCat keeps.
[The design](../../docs/agent-gateway.md) says how, and lists every setting.
With `--free` nobody is charged and anybody may call: never where strangers
can reach it.

## Running it

```bash
ANTHROPIC_API_KEY=… GEMINI_API_KEY=… cargo run -p agent-gateway -- --free --addr 127.0.0.1:3002
```

`ENV=local just dev` runs it next to the local mailbox and tools server, with
the keys in `.env.local` (see `.env.local.example`), and starts the app with
`AGENT_GATEWAY_URL` pointing at it. A key left out turns that half off.

| Option | Default |
| --- | --- |
| `--coding-model` | `claude-sonnet-5-5` |
| `--coding-api-version` | `2023-06-01`, the `anthropic-version` whose answers the app reads |
| `--voice-model` | `gemini-3.8-live` |
| `--voice-api-version` | `v1beta` |
| `--coding-prices` | `2,2.5,0.1,10`: dollars for a million tokens read, written to the cache, read from it, written |
| `--voice-prices` | `0.75,3,4.5,12`: text in, sound in, text out, sound out |

Rate limits key on the client IP from `X-Forwarded-For` (falling back to the
socket's peer). Run it behind exactly one proxy that overwrites that header,
as Caddy does by default, and never expose its HTTP port directly.
