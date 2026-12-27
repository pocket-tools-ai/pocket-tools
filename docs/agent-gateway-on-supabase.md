# The agent gateway on Supabase

`supabase-engine/supabase/functions/agent-gateway` does what
[`crates/agent-gateway`](agent-gateway.md) does, at the same routes and with
the same answers, as an Edge Function of the project the relay is in. It needs
no server and no RevenueCat. It shares no code, table or sign-in with the
relay but the one helper that calls the project's own API, so either can move
elsewhere without the other.

What the person sees, signing in and what a credit is are as that page says.
This one says what is different.

## What is kept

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
- **While a store can't be reached** a plan that has not run out goes on.
- **A plan is the account's that handed it over first.**
- **Subscribing again before the end** gives Google Play another token, which
  names the one it replaces: the weeks go on as they were, and the old one ends.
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
  one may serve several calls. So an answer holds at most 16,000 tokens, about
  200 seconds of writing. When Supabase warns that the end is near, what was
  used until then is charged.
- **What the model writes goes to the phone once a second.** Each write costs
  computing: at one every 150 ms the local runtime stopped a worker after 188
  seconds, with a 200-second answer of 25 events a second and a slow one in it.
  At one a second the same answer arrived whole. Several long answers in one
  worker may still be cut. How many events a second Claude sends is to be
  measured with the real one.
- **A phone that hangs up is noticed at a later write**, about 3 seconds after:
  what the model wrote until then is charged.
- **An answer cut off**, by that or by its length, is not the end of a request:
  the editor asks the model to go on from the last tool that ran, up to three
  times.
- **A talk is paid the next time its account does anything**: ElevenLabs is
  asked what the talks before cost. At most five may be unpaid at once.
  One that ended, or that ElevenLabs only answers errors for, is given up on an
  hour after it began. ElevenLabs is asked for a talk only once a plan pays.
- **Nothing limits calls by IP address.** Without a session a request goes no
  further than the check of its signature.

## Setting it up

Google's sign-in, the stores' product and the voice agent are as in
[the other page](agent-gateway.md#setting-it-up). Then:

1. **Supabase's paid plan**: on the free one a function ends after 150 seconds.
2. **Google Play**: a service account in Google Cloud with the Google Play
   Android Developer API on, invited in the Play Console with permission to see
   financial data and manage orders and subscriptions. Its JSON key.
3. **The App Store**: an In-App Purchase key from App Store Connect (Users and
   Access, Integrations), its id and the issuer's.
4. The secrets, with `supabase --workdir supabase-engine secrets set NAME=…`:

| Secret | Is |
| --- | --- |
| `SESSION_SECRET` | What sessions are signed with: long and random. Another one signs everybody out. |
| `PLAN_WEEKLY_CREDITS` | What the plan gives each week, in hundredths of a cent. |
| `TRIAL_WEEKLY_CREDITS` | The same while on a free trial; as much as the plan unless set. |
| `ANTHROPIC_API_KEY`, `ELEVENLABS_API_KEY`, `ELEVENLABS_AGENT_ID` | The models'. |
| `GOOGLE_CLIENT_ID`, `GOOGLE_DESKTOP_CLIENT_ID` | Who Google's sign-in tokens must be for. |
| `APPLE_BUNDLE_ID` | Who Apple's must be for, and the App Store app. |
| `GOOGLE_PLAY_PACKAGE`, `GOOGLE_PLAY_SERVICE_ACCOUNT` | The app's package name, and the service account's JSON. |
| `APP_STORE_ISSUER_ID`, `APP_STORE_KEY_ID`, `APP_STORE_PRIVATE_KEY` | The In-App Purchase key, the last one as in its `.p8` file. |
| `ACCEPT_TEST_PURCHASES` | `true` lets purchases that cost testers nothing pay for real calls. Apple's reviewers buy that way. |

5. `just supabase deploy`, for the tables, and `just supabase
   deploy-agent-gateway`.
6. Have `plan_renews` and `plan_used_up_until` (`ui/messages`) say there is
   more on `renews`: from this gateway it is the next week, from the other one
   the plan's own renewal.
7. Build the app with
   `AGENT_GATEWAY_URL=https://<ref>.supabase.co/functions/v1/agent-gateway`.

Once that has served real people, `crates/agent-gateway`, its Droplet and its
page can go. `just dev` still runs that one, which with `--free` needs nobody
to sign in.

## Not known yet

The tests simulate Google, Apple, both stores, Claude and ElevenLabs, by their
documentation. None of this has met the real ones.
