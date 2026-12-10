# Agent gateway

Holds the keys of the models the tool editor uses, so that phones hold none.
See [the tool editor](../../docs/tool-editor.md).

## HTTP API

| Route | Does |
| --- | --- |
| `POST /coding/messages` | Relays a [Messages API](https://platform.claude.com/docs/en/api/messages/create) call to the coding model and answers what it answered, errors too. Of the body it passes on `system`, `messages`, `tools` and `tool_choice`; it sets `model` and `cache_control` itself, caps `max_tokens`, and refuses tools the provider would run itself. `503` without a key |
| `POST /voice/session` | Mints a [Live API token](https://ai.google.dev/gemini-api/docs/live-api/ephemeral-tokens) that starts one session within a minute, good for half an hour, tied to the voice model. Answers `{ provider, url, token, model }`: the phone opens `url` with the token and talks to the model directly. `503` without a key |
| `GET /health` | `{ "status": "ok" }` |

Each client IP is rate-limited per route: 30 coding calls a minute after a
burst of 60, 5 voice sessions a minute.

**There are no accounts yet**: whoever reaches the agent gateway spends its keys.
Until there is sign-in, run it only where strangers can't reach it.

## Running it

```bash
ANTHROPIC_API_KEY=… GEMINI_API_KEY=… cargo run -p agent-gateway -- --addr 127.0.0.1:3002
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

Rate limits key on the client IP from `X-Forwarded-For` (falling back to the
socket's peer). Run it behind exactly one proxy that overwrites that header,
as Caddy does by default, and never expose its HTTP port directly.
