# The agent gateway: who pays for the models

`supabase/functions/agent-gateway`, an Edge Function that holds
the keys of the models the [tool editor](tool-editor.md) uses. Phones hold
none. It serves whoever is signed in and holds a plan with credits left, and
takes what each call cost. It is in the relay's project, but shares no code,
table or sign-in with the relay but the one helper that calls the project's
own API, so either can move elsewhere without the other.

## For now, free

With `FREE_FOR_EVERYBODY` nobody signs in or pays: whoever calls is one account,
and its week of credits is all that everybody can spend together. When it is
used up the editor says so, and when there is more. At most fifty talks may be
unpaid at once, of everybody's. One nobody joined counts for 15 minutes, so
whoever wants to can keep the voice from everybody; typing goes on.

**Anyone who finds its address can use it**, the app or not: the weekly amount
is the only limit, so set it to what may be lost. Talks already under way can
go past it.

The rest of this page is how it charges once that setting goes.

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
out, but by signing everybody out with another secret; and whoever signs in
with Google on one phone and with Apple on another is two accounts.

## Credits

A credit is a hundredth of a cent of what the models cost us. A plan gives
the same **every week**, and what is left does not pile up. A free trial may
give less. How much is a setting; what the models cost is in `prices.ts`.

As an example only, with the store keeping 15%, a fifth kept for upkeep and
VAT not counted: a $20 plan leaves $13.60 a month for models, about 31,400
credits a week.

## What it answers

| Route | Does |
| --- | --- |
| `POST /session` | Signs someone in: `{ provider, token }` in, `{ session }` out, where the provider is `google` or `apple`. |
| `POST /purchases` | Takes the plan a phone bought, `{ platform, token }`, and asks its store about it. |
| `GET /credits` | What is left this week, and when the next week's credits come: `{ left, renews }`. |
| `POST /v1/messages` | Relays a [Messages API](https://platform.claude.com/docs/en/api/messages/create) call to the coding model. Of the body it passes on `system`, `messages`, `tools` and `tool_choice`: the model, its effort and the most it may write are the gateway's to say. Of the tools the provider runs itself it lets through only searching the web and reading a page, 3 of each a call. Images and documents are refused, and a PDF it fetched before is left out: their size does not say what they cost. |
| `POST /voice/talk` | Lets the phone begin one talk with the voice agent, on a URL signed with the gateway's key. The phone then talks to ElevenLabs directly. |
| `GET /health` | `{ "status": "ok" }` |

Sessions travel as `Authorization: Bearer …`. A refusal of the gateway's own is
`{ "error": …, "kind": … }`, in fixed words (`refusal.ts`): what went wrong
underneath is in the log, never in the answer. Each coding call leaves one line
in the log as it ends, `a coding call ended`: one whose
`cache_read_input_tokens` is 0 after the first of a request read nothing from
the cache.

## What the gateway keeps

Two tables, which only the function reads and writes:

- `plan_purchases`: each plan's purchase, whose account it is, when it began
  and when it runs out.
- `model_charges`: what each call and talk cost. Those older than 60 days go
  when their account next hands its plan over.

**If they are lost**, the plans come back by themselves: the app hands the
store's plan over whenever the editor opens, and the store is asked again.
Someone who only uses a computer has to open the editor on their phone once.
Everybody has a full week again, and talks not paid yet go unpaid. Sessions
are not kept at all, so nobody is signed out.

## Plans

- **The stores are asked directly**: Google Play's `subscriptionsv2`, and the
  App Store Server API. The phone's word is never enough: Google is asked about
  the token, and Apple's transaction must carry Apple's signature.
- **They are asked again** when a plan is handed over, when it has run out (at
  most once a minute), and once a day while it runs. There are no store
  notifications to receive: a refund shows within a day.
- **While a store can't be reached** a plan that has not run out goes on, and
  the store is asked again after ten minutes.
- **A plan is the account's that handed it over first.**
- **Subscribing again before the end** gives Google Play another token, which
  names the one it replaces: the weeks go on as they were, and the old one ends.
  Under another sign-in the plan moves there, with what the week has spent.
- **An account has a store asked at most 60 times an hour** for what it hands
  over. The app does it each time the editor opens.
- **Testers' plans stop paying** as soon as `ACCEPT_TEST_PURCHASES` is off.
- **A purchase Google has not seen acknowledged is acknowledged**, or Google
  gives the money back after three days.
- **Weeks count from the day the plan began.** `renews` in `GET /credits` is
  when the next week's credits come, or `null` if none will.

## Paying for calls

- **A coding call is charged the most it may cost before it is made**, and what
  it did cost once it ends. Whatever goes wrong in between, it was charged.
- **Supabase ends a function after 400 seconds**, or 2 seconds of computing, and
  one may serve several calls. So an answer holds at most 32,000 tokens, about
  150 seconds of writing. Fewer cut off a new tool written in one answer, and
  the phone loses all that was in it. When Supabase warns that the end is
  near, what was used until then is charged.
- **What the model writes goes to the phone once a second.** Each write costs
  computing: at one every 150 ms the local runtime stopped a worker after 188
  seconds, with a 200-second answer of 25 events a second and a slow one in it.
  At one a second the same answer arrived whole. Several long answers in one
  worker may still be cut. How many events a second Claude sends is to be
  measured with the real one.
- **A phone that hangs up before the model answers** pays for what the call
  had it read, which the model may bill.
- **A phone that hangs up is noticed at a later write**, about 3 seconds after:
  what the model wrote until then is charged.
- **An answer cut off**, by that or by its length, is not the end of a request:
  the editor asks the model to go on from the last tool that ran, up to three
  times.
- **A talk is paid the next time its account does anything**: ElevenLabs is
  asked what the talks before cost. At most five may be unpaid at once.
  One that ended without a cost is given up on an hour after it began, and one
  ElevenLabs only answers errors for after a week. ElevenLabs is asked for a talk only once a plan pays.
- **Nothing limits calls by IP address.** Without a session a request goes no
  further than the check of its signature.

## On the phone

- **Signing in** is `tauri-plugin-google-auth`, and **the store** is
  `tauri-plugin-iap` (StoreKit 2 and Play Billing behind one interface):
  the most used plugins there are for each, by the same author.
  `ui/src/lib/account.ts` and `ui/src/lib/plan.ts` are all that talks to
  them.
- **The session** is kept by the app's own page, and handed to the app
  when the editor opens.
- **A call the gateway refuses** fails with `signed-out` or `unpaid`. The
  editor then asks to sign in. For `unpaid` it asks `GET /credits` first: if
  more are coming, it says when. If not, it hands the store's plan over again:
  if the gateway takes it only now, what was refused can be asked again; if
  there is none, it offers the plan.
- **The plan's sheet** says what is left and when the credits renew, from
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
- **More than one plan.** A second one is a product in the stores, its id in
  the app's and the gateway's code, and credits of its own.

## Setting it up

For now, free: steps 3, 4 and 8, and of the secrets `FREE_FOR_EVERYBODY`,
`PLAN_WEEKLY_CREDITS` and the models'. The app needs nothing more: it reaches the gateway at
`<SUPABASE_URL>/functions/v1/agent-gateway`, of the project it syncs through.
To charge, all of it, without `FREE_FOR_EVERYBODY`.

1. **Google's sign-in**: at Google Cloud, OAuth clients for the app. An
   **Android** one, with the package name and the signing key's SHA-1, which
   only lets Google know the app; a **Web application** one, whose client id
   is the one the phones' tokens are for; and a **Desktop app** one, for
   computers, which sign in in the browser with its id and secret. Google
   does not count an installed app's secret as secret, which is why it is
   not the web client's. The same person's tokens name them the same way
   for both, so the account and its plan are the same.
2. **The plan**: in each store, a subscription with the product id
   `plan_monthly`.
3. **The voice agent**: `just dev voice-agent` writes it to ElevenLabs from
   `ui/src/lib/voice/agent.ts`, and makes it when there is no id yet.
4. **Supabase's paid plan**: on the free one a function ends after 150 seconds.
5. **Google Play**: a service account in Google Cloud with the Google Play
   Android Developer API on, invited in the Play Console with permission to see
   financial data and manage orders and subscriptions. Its JSON key.
6. **The App Store**: an In-App Purchase key from App Store Connect (Users and
   Access, Integrations), its id and the issuer's.
7. The secrets, with `supabase secrets set NAME=…`:

| Secret | Is |
| --- | --- |
| `SESSION_SECRET` | What sessions are signed with: random, of 32 characters or more. Another one signs everybody out. |
| `FREE_FOR_EVERYBODY` | `true` while nobody signs in or pays. |
| `PLAN_WEEKLY_CREDITS` | What the plan gives each week, in hundredths of a cent; while free, what everybody shares. |
| `TRIAL_WEEKLY_CREDITS` | The same while on a free trial; as much as the plan unless set. |
| `ANTHROPIC_API_KEY`, `ELEVENLABS_API_KEY`, `ELEVENLABS_AGENT_ID` | The models'. |
| `GOOGLE_CLIENT_ID`, `GOOGLE_DESKTOP_CLIENT_ID` | Who Google's sign-in tokens must be for. |
| `APPLE_BUNDLE_ID` | Who Apple's must be for, and the App Store app. |
| `GOOGLE_PLAY_PACKAGE`, `GOOGLE_PLAY_SERVICE_ACCOUNT` | The app's package name, and the service account's JSON. |
| `APP_STORE_ISSUER_ID`, `APP_STORE_KEY_ID`, `APP_STORE_PRIVATE_KEY` | The In-App Purchase key, the last one as in its `.p8` file. |
| `ACCEPT_TEST_PURCHASES` | `true` lets purchases that cost testers nothing pay for real calls. Apple's reviewers buy that way. |

8. `just supabase deploy`, which stops before deploying anything while a
   secret the gateway needs is missing.
9. Build the app as usual: it finds the gateway in its Supabase project
   (another project's address has to be let in `src-tauri/capabilities/gateway.json`).
   For phones it needs `GOOGLE_CLIENT_ID`; for computers,
   `GOOGLE_DESKTOP_CLIENT_ID` and `GOOGLE_DESKTOP_CLIENT_SECRET`.

## In development

The local Supabase that `just dev` starts serves it with its other functions,
at `$SUPABASE_URL/functions/v1/agent-gateway`, free for everybody and with the
model keys in `.env.local`. `just supabase _local-env` writes those to
`supabase/functions/.env`, which git ignores, and restarts the
functions server when they change.

## In the end-to-end tests

The apps in `just e2e` reach the real gateway the same way, at
`$SUPABASE_URL/functions/v1/agent-gateway`, of a local Supabase of the tests'
own: `just supabase _e2e-env` starts it as the project `einesdebutxaca-e2e`,
on ports 55xxx where `just dev`'s are on 54xxx, from a copy of
`supabase/` in `~/.cache/einesdebutxaca/e2e-supabase`. Its
gateway is free for everybody, and its `ANTHROPIC_API_URL` and
`ELEVENLABS_API_URL` are the scripted model's.

- **Why a stack of its own.** The functions server reads its settings only as
  its container is made. Test settings in `just dev`'s would make it again,
  and point its gateway at the scripted model. Another stack costs
  more memory and a slower first run; the two never meet.
- **The scripted model** (`supabase/tests/scripted-model`) stands in for
  Claude's Messages API, streaming as it does, and for the ElevenLabs calls
  the gateway makes. It runs in a container on the stack's network, by the
  edge runtime's image: a rootless docker reaches no port on this computer's
  loopback, so a server the tests ran themselves would be out of reach. The
  tests reach it at `SCRIPTED_MODEL_URL`, `127.0.0.1:55330`.
- **Whose call it is.** Specs run side by side, each with its own answers.
  Each spec makes a script with a name of its own, which its apps inherit as
  `CODING_MODEL_SCRIPT`; an e2e build adds `Script: <name>` to the editor's
  instructions, which the gateway passes on as the system prompt. The spec
  takes the calls made under its script, answers them with what it was
  written to say (`e2e/setup/coding-model.ts`), and the scripted model
  streams that as Claude would.
- **Credits.** The scripted model says it read and wrote nothing, so an
  answered call costs nothing. One left unanswered, to keep a change running,
  is charged as any cut off.
- **Nobody signs in** while the gateway is free, so signing in and out on the
  usage page goes untested.

The stack and the scripted model keep running between runs, shared by every
worktree. The last run to start serves its own functions: a run started in
another worktree meanwhile may change them under one still going.

## Not known yet

The tests simulate Google, Apple, both stores, Claude and ElevenLabs, by their
documentation. None of this has met the real ones.

- Whether a talk's `cost_fiat` is what ElevenLabs bills us for it, and how
  long after a talk ends it is there.
