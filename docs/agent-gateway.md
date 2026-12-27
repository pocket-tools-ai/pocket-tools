# The agent gateway: who pays for the models

> [The one on Supabase](agent-gateway-on-supabase.md) is to take this one's
> place, without a server of its own or RevenueCat.

`crates/agent-gateway`, a small server that holds the keys of the models the
[tool editor](tool-editor.md) uses. Phones hold none. It serves whoever is
signed in and holds a plan with credits left, takes what each call cost,
and keeps nothing about anybody.

## What the person sees

- Using tools costs nothing and asks for nothing. Signing in and paying
  begin at the tool editor.
- The first time, a sheet asks them to sign in: **Continue with Google**,
  in the phone's own sheet. Then it offers the plan: what it costs a month,
  **Subscribe**, and **I already have a plan**. Paying is the store's own
  sheet, free trial included if the store has one for the plan.
- A plan gives an amount of model use **each week**. When it is used up the
  editor says so, and there is more the week after; what was not used does
  not pile up.
- On another phone, signing in is all it takes: the plan is the person's.
- On a computer, signing in opens Google's page in the browser. There is
  no store there: the plan is the one the person bought on their phone,
  and the sheet says to get it there if there is none.

## Who keeps what

| Who | Keeps |
| --- | --- |
| Google | Who the person is. |
| The store | Who paid, and with what. |
| RevenueCat | For each account: its purchase and its **credits**. |
| The phone | The session the gateway gave it when the person signed in. |
| The agent gateway | The model keys, what the models cost, and the secret it signs sessions with. No database, no accounts. |

RevenueCat is a service between an app and the two stores. It checks
purchases, follows renewals, cancellations and refunds, and keeps a balance
of credits per customer that a server can take from. It knows nothing about
models, and the app never talks to it: there is no RevenueCat SDK for Tauri.

## Signing in

1. The phone shows Google's sheet (`tauri-plugin-google-auth`, Android's
   Credential Manager) and gets a token Google signed for this app.
2. `POST /session` hands it to the gateway, which checks it against the
   keys Google publishes: the signature, that it is for this app, that it
   has not run out.
3. The gateway answers a **session**: the account and a date a month away,
   signed with the gateway's secret. The **account** is a hash of the
   person's number at Google, which is the same wherever they sign in.
   Apple's tokens are taken the same way, against Apple's keys.
4. Every call carries the session. The gateway believes it for its
   signature; nothing is looked up, and nothing is stored.

The sheet is asked for nothing but who the person is. Google's token may
still carry their name and address: the gateway reads only the number, and
keeps none of it.

What having no storage costs: a session cannot be taken back before it runs
out; nobody can be shut out at the gateway, only at RevenueCat, by taking
their credits; and whoever signs in with Google on one phone and with Apple
on another is two accounts.

## Credits

A credit is a hundredth of a cent of what the models cost us. What a plan
gives is set in RevenueCat, not in code:

- **Credits every week**, and **what is left runs out when the next week's
  land**. That is the weekly cap, and it needs no counter of ours.
- **A smaller amount when a free trial starts**, if the plan has one. The
  stores allow one trial per store account.
- A refund takes back its share.

As an example only, with the store keeping 15%, a fifth kept for upkeep and
VAT not counted: a $20 plan leaves $13.60 a month for models, about 31,400
credits a week.

## What the gateway does

| Route | Does |
| --- | --- |
| `POST /session` | Signs someone in: `{ provider, token }` in, `{ session }` out, where the provider is `google` or `apple`. `401` for a token they did not sign for this app, `502` if their keys could not be fetched. |
| `POST /purchases` | Takes the plan a phone bought, `{ platform, token, product }`, for whoever is signed in, and passes it to RevenueCat, which checks it with the store, follows it there from then on, and gives the account its credits. `204`; `401` without a session; `400` for a store whose purchases the gateway has no key to pass on. |
| `GET /credits` | What the plan of whoever is signed in has left, and when it renews: `{ left, renews }`, where `renews` is in milliseconds since the epoch, the soonest end of a period among the account's subscriptions that give access and renew, or `null`. `left` is what RevenueCat says now, less what is owed. `401` without a session, `503` while RevenueCat can't be asked. |
| `POST /v1/messages` | Relays a [Messages API](https://platform.claude.com/docs/en/api/messages/create) call to the coding model at the API's own path (`?beta=true` too, as its clients call it), and streams back what it answers event by event as it comes, errors too. Of the body it passes on `system`, `messages`, `tools` and `tool_choice`; it picks the model, caps `max_tokens` at 32,000 and at what the credits left pay for, turns prompt caching on, and refuses tools the provider would run itself, but for searching the web and reading a page (`web_search` and `web_fetch`): those it passes on in the version the coding model takes, at most 3 searches and 3 pages of 10,000 tokens a call, and their worst case is reserved too. A search costs a cent on top of the tokens, taken from the `server_tool_use` the stream reports. `401` without a session, `402` without credits or with too few for 1,000 tokens, `502` if the provider refuses the gateway itself, `503` without a key, while RevenueCat can't be asked, or while an earlier call is owed. It reads the tokens used from the stream as it goes by, and takes their price once it ends. A refusal of the gateway's own says `x-should-retry: false`. |
| `POST /voice/talk` | Lets the phone begin one talk with the voice agent at ElevenLabs: it asks ElevenLabs for a URL signed with the gateway's key, and answers it as TanStack AI's realtime token, which the app hands its ElevenLabs adapter as it is: `{ "provider": "elevenlabs", "token": <signed URL>, "expiresAt": <ms since the epoch>, "config": { "providerOptions": { "agentId": … } } }`. The URL begins a talk only within 15 minutes. The phone then talks to ElevenLabs directly, and the gateway asks ElevenLabs what the talk cost once it is over. `401` without a session, `402` without credits, `502` if ElevenLabs can't be reached or refuses the gateway, `503` without the key or the agent's id, or while RevenueCat can't be asked. |
| `GET /health` | `{ "status": "ok" }` |

Sessions travel as `Authorization: Bearer …`. With `--free`, `/session`,
`/purchases` and `/credits` answer `404`: there is nothing to sign in to.

A refusal of the gateway's own is `{ "error": …, "kind": … }`: fixed words,
and a kind such as `signed_out`, `sign_in_not_taken`, `unpaid`,
`too_few_credits` or `earlier_call_unpaid`. What went wrong underneath is
in the gateway's log, never in the answer.

Each coding call that streams leaves one line in the log as it ends, `a
coding call ended`: how long it took, how long it thought before writing
anything (`thought_ms`), why it stopped, the tools it called, and the
tokens it read, read from the cache, wrote to the cache and wrote. A call
whose `cache_read_tokens` is 0 after the first of a request read nothing
from the cache.

- **Being let in** is one question to RevenueCat: what does this account
  have left? The answer is believed for a minute, in memory.
- **A coding call reserves the most it may cost**: what it reads, guessed
  from its size at four bytes a token and priced as written to the cache,
  and the tokens it may write. It may write only as many as the credits
  left pay for, past what the account's other calls under way reserved,
  and it is refused if that is fewer than 1,000. Calls side by side, of
  one phone or several, are let in while the credits cover them all. What
  a call reserved is let go when it ends, however it ends.
- **A talk reserves nothing**, and begins only on credits no call has
  reserved. It is paid once it is over: the gateway asks ElevenLabs every
  half a minute how the talk goes, and once it is done takes what ElevenLabs
  says it cost (`cost_fiat`, in dollars). Credits running out do not end a
  talk: the agent ends it after half an hour at most, so a talk costs at
  most that much past what was left. A talk ElevenLabs has said nothing of
  for 15 minutes after its URL could last be used, half an hour of talk and
  15 minutes more is given up on, and goes unpaid. What is followed is in
  the gateway's memory: a restart leaves the talks under way unpaid. Each
  talk leaves one line in the log once it is paid, `a talk ended`: how long
  it was and the credits it took.
- **Taking credits** is one call to RevenueCat, which refuses it when there
  are not enough. Then the gateway takes what is left: only a call that
  read far more than guessed, or a talk, goes over.
- **What a call is charged**: the tokens the answer says it used; nothing
  if the provider refused it or was never reached; and the most it was let
  in for if it never said what it read. A phone that hangs up (its Stop)
  hangs up on the provider too, which stops writing: the call is charged
  what it read and what came back until then, at four bytes a token, or
  nothing if nothing came back yet. An answer silent for two minutes has
  broken off, and is charged the same way.
- **A charge RevenueCat does not take** is tried three times, a quarter of
  a second and then half a second apart. Then it is owed: the account's
  next call takes it first, and is refused with `503` until RevenueCat
  does. What is owed and what is reserved are in the gateway's memory: it
  is one process, and a restart forgets only what went unpaid while
  RevenueCat was down.
- **The gateway does not check purchases.** That is RevenueCat's to do with
  the stores. The phone hands its store's plan over when it is bought, and
  again whenever the editor opens, so that one that never arrived does.
- **Prices** are the gateway's, in dollars for a million tokens of each
  kind, as the providers list them, written in its code next to the models
  they are for. They change with a new gateway, without a new app.
- **Voice does not go through the gateway**: the phone talks to the agent at
  ElevenLabs on the URL the gateway signed, and ElevenLabs says what each
  talk cost. Before, the gateway passed the sound along and guessed the
  cost itself; that was one more hop for the sound, and a guess.
- Each client IP is rate-limited per route, against floods: 30 coding
  calls a minute after a burst of 60, and 3 of the others a minute after a
  burst of 10.
- Without its settings for who pays the gateway does not start, unless it
  is told `--free`: nobody is charged and anybody may call, for
  development.

## On the phone

- **Signing in** is `tauri-plugin-google-auth`, and **the store** is
  `tauri-plugin-iap` (StoreKit 2 and Play Billing behind one interface):
  the most used plugins there are for each, by the same author.
  `ui/src/lib/account.ts` and `ui/src/lib/plan.ts` are all that talks to
  them.
- **The session** is kept by the app's own page, and handed to the app
  when the editor opens.
- **A call the gateway refuses** fails with `signed-out` or `unpaid`. The
  editor then asks to sign in, or hands the store's plan over again: if the
  gateway takes it only now, what was refused can be asked again; if it
  had it already, the editor says the week's credits are spent, and when
  the plan renews; if there is none, it offers the plan.
- **The plan's sheet** says what is left and when the plan renews, from
  `GET /credits`, and signs out: the session is forgotten, and the sheet
  asks to sign in again.
- **Apple's button** shows on iPhones, beside Google's, and calls
  `tauri-plugin-sign-in-with-apple` by its command's name. The app does not
  register that plugin yet: see below.
- **Voice** asks `POST /voice/talk` for its token and talks to the agent at
  ElevenLabs with it.

## Left out on purpose

- **Apple's plugin**, until there is an iPhone build to try it in. The
  gateway takes Apple's tokens already, checked the way Google's are, and
  the interface asks for one. What is missing: `tauri-plugin-sign-in-with-apple`
  in `src-tauri/Cargo.toml` for iOS, `.plugin(tauri_plugin_sign_in_with_apple::init())`
  in `src-tauri/src/lib.rs`, its `sign-in-with-apple:default` permission in
  `src-tauri/capabilities/main.json`, the `com.apple.developer.applesignin`
  entitlement in the iOS project `tauri ios init` makes, Sign in with Apple
  turned on for the app's id at Apple, and `APPLE_BUNDLE_ID` on the
  gateway.
- **More than one plan.** A second one is a product in the stores, a line
  in RevenueCat and a second id in `plan.ts`.

## Not known yet

None of this has met Google's sign-in, the stores or RevenueCat. The tests
stand in for all three, by their documentation.

- Whether weekly credits on a monthly plan behave as RevenueCat's pages
  suggest, and how soon after a purchase is handed over its credits are
  there. If not at once, a first call right after buying is refused.
- Whether a subscription's `current_period_ends_at` is when the next
  credits land. On a monthly plan that gives credits weekly it is not: the
  sheet and the editor then name the plan's renewal, not the next week.
- Which of RevenueCat's keys `POST /v1/receipts` takes from a server. The
  gateway sends the public key of the store's app, as RevenueCat's own SDKs
  do.
- What RevenueCat answers when credits are taken from an account that has
  too few. The gateway reads `422` as that.
- Whether RevenueCat can tell a charge tried again from a new one. If an
  answer is lost on its way back, the charge tried again takes twice.
- Whether a talk's `cost_fiat` is what ElevenLabs bills us for it, and how
  long after a talk ends it is there. The gateway waits 15 minutes past the
  longest talk.
- RevenueCat lets a project take credits 480 times a minute. Past that the
  gateway would add up an account's calls and take them in one go.

## Setting it up

1. At Google Cloud, two OAuth clients for the app: an **Android** one,
   with the package name and the signing key's SHA-1, which only lets
   Google know the app; a **Web application** one, whose client id is
   the one the phones' tokens are for; and a **Desktop app** one, for
   computers, which sign in in the browser with its id and secret. Google
   does not count an installed app's secret as secret, which is why it is
   not the web client's. The same person's tokens name them the same way
   for both, so the account and its plan are the same.
2. In each store, the plan as a subscription with the product id
   `plan_monthly`.
3. A RevenueCat project with the store apps, each store's server
   notifications on, and one currency with the code `CRD` that the
   plan's product gives weekly and that runs out at the next grant, with a
   trial amount if there is a trial. Two of its settings matter: whether
   testers' purchases get credits, and what happens when a purchase already
   known is handed over by another account. By default the plan moves to
   whoever handed it over last; **keeping it with the first** is what stops
   a copied purchase from taking a plan away.
4. The app is built with `AGENT_GATEWAY_URL` and, for phones,
   `GOOGLE_CLIENT_ID`; for computers, `GOOGLE_DESKTOP_CLIENT_ID` and
   `GOOGLE_DESKTOP_CLIENT_SECRET`.
5. The gateway's settings, each also an option of the same name:

| Variable | Is |
| --- | --- |
| `ANTHROPIC_API_KEY`, `ELEVENLABS_API_KEY` | The models' keys. |
| `ELEVENLABS_AGENT_ID` | The id of the voice agent at ElevenLabs. `scripts/voice-agent.mts` (`just dev voice-agent`) writes the agent from `ui/src/lib/voice/agent.ts`, with its prompt, its functions and its voice, and makes it when there is no id yet. |
| `GOOGLE_CLIENT_ID` | The web application client id: the tokens of phones' sign-in must be for it. |
| `GOOGLE_DESKTOP_CLIENT_ID` | The desktop app client id, if computers sign in: their tokens are for it. |
| `APPLE_BUNDLE_ID` | The app's bundle id in the App Store: Apple's must be for it. One of the two is enough. |
| `SESSION_SECRET` | What sessions are signed with: long and random, and the same after a restart, or everybody signs in again. |
| `REVENUECAT_SECRET_KEY`, `REVENUECAT_PROJECT` | A secret key of the project's v2 API, and the project's id. |
| `REVENUECAT_GOOGLE_KEY`, `REVENUECAT_APPLE_KEY` | The public keys of the project's store apps. One is enough to start. |

And `--addr`, where it listens, `0.0.0.0:3000` unless told otherwise.

What stays fixed in code, and changes with a new gateway: the coding model,
Claude Sonnet 5.6 (`claude-sonnet-5-6`), at `medium` effort, and its prices,
in dollars for a million tokens (2 read, 2.5 written to the cache, 0.1 read
from it, 10 written); how long a talk is followed until it is paid (15
minutes for its URL, the agent's longest talk of half an hour, and 15 minutes
more) and how often ElevenLabs is asked how it goes (every half a minute);
the `anthropic-version` the app reads answers in (`2023-06-01`), the
`max_tokens` cap and the 1,000 tokens a call must be able to pay for, how
often a charge is tried (three times), how long a coding call may take (5
minutes), how big a body may be (4 MB), how long a session lasts (30 days)
and the currency's code (`CRD`).

Voice is an ElevenLabs agent running Eleven Realtime Max, since Mini calls
none of the editor's functions: ElevenLabs reports each talk's cost, so the
gateway holds no price for it. The agent itself, its model, voice, prompt,
functions and longest talk, is ElevenLabs' to keep, written there by
`scripts/voice-agent.mts` from `ui/src/lib/voice/agent.ts`.

RevenueCat is free under $2,500 of tracked revenue a month, then 1%.
