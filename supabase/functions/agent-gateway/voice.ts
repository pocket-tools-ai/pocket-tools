// The phone talks to the voice agent at ElevenLabs itself, on a URL signed for
// that one talk. ElevenLabs says what a talk cost once it is over: it is asked
// the next time the account does anything, so nothing has to run meanwhile.

import { database } from "./database.ts";
import { creditsForDollars } from "./prices.ts";
import { Refusal } from "./refusal.ts";
import type { Settings } from "./settings.ts";

const SIGNED_URL_LIFETIME_MS = 15 * 60 * 1000;
const ENDED_TALK_GIVEN_UP_ON_AFTER_MS = 60 * 60 * 1000;
const GOING_TALK_GIVEN_UP_ON_AFTER_MS = 24 * 60 * 60 * 1000;
const UNREADABLE_TALK_GIVEN_UP_ON_AFTER_MS = 7 * 24 * 60 * 60 * 1000;
const MAX_UNPAID_TALKS = 5;
// While it is free everybody shares one account.
const MAX_UNPAID_TALKS_OF_EVERYBODY = 50;
const TIMEOUT_MS = 15_000;

type ElevenLabs = NonNullable<Settings["elevenLabs"]>;

/** Undefined while it may still go on. */
async function fetchTalkCostInDollars(
  { apiUrl, apiKey }: ElevenLabs,
  talkId: string,
  beganAt: number,
): Promise<number | undefined> {
  const answer = await fetch(
    `${apiUrl}/v1/convai/conversations/${encodeURIComponent(talkId)}`,
    {
      headers: { "xi-api-key": apiKey },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    },
  );
  const age = Date.now() - beganAt;
  if (answer.status === 404) {
    await answer.body?.cancel();
    // Nobody ever talked on its URL.
    return age > SIGNED_URL_LIFETIME_MS ? 0 : undefined;
  }
  if (!answer.ok) {
    const failure = `${answer.status} ${await answer.text()}`;
    if (age <= UNREADABLE_TALK_GIVEN_UP_ON_AFTER_MS) throw new Error(failure);
    console.warn("a talk goes unpaid, never saying its cost:", talkId, failure);
    return 0;
  }
  const { status, metadata } = await answer.json();
  if (["done", "failed"].includes(status) && metadata?.cost_fiat != null) {
    return metadata.cost_fiat;
  }
  const givenUpOnAfter = ["initiated", "in-progress"].includes(status)
    ? GOING_TALK_GIVEN_UP_ON_AFTER_MS
    : ENDED_TALK_GIVEN_UP_ON_AFTER_MS;
  if (age > givenUpOnAfter) {
    console.warn("a talk goes unpaid, never saying its cost:", talkId, status);
    return 0;
  }
}

export async function chargeFinishedTalks(
  settings: Settings,
  account: string,
  { secondsBetweenChecks }: { secondsBetweenChecks: number },
) {
  const { elevenLabs } = settings;
  if (!elevenLabs) return;
  const talks = await database.talksDueForCostCheck(
    account,
    secondsBetweenChecks,
  );
  await Promise.all(talks.map(async (talk) => {
    try {
      const beganAt = Date.parse(talk.made_at);
      const dollars = await fetchTalkCostInDollars(
        elevenLabs,
        talk.talk_id,
        beganAt,
      );
      if (dollars === undefined) return;
      await database.setFinalCost(talk.id, creditsForDollars(dollars));
    } catch (error) {
      console.info("ElevenLabs did not say how a talk goes:", String(error));
    }
  }));
}

/** What TanStack AI calls a realtime token, which the phone hands its
 * ElevenLabs adapter as it is. */
export async function startTalk(settings: Settings, account: string) {
  const { elevenLabs } = settings;
  if (!elevenLabs) throw new Refusal("voice_not_set_up");
  const { apiUrl, apiKey, agentId } = elevenLabs;
  await chargeFinishedTalks(settings, account, {
    secondsBetweenChecks: settings.isFree ? 5 : 0,
  });

  const reserved = await database.reserveTalk(
    settings,
    account,
    settings.isFree ? MAX_UNPAID_TALKS_OF_EVERYBODY : MAX_UNPAID_TALKS,
  );
  if ("refused" in reserved) {
    throw new Refusal(
      reserved.refused === "unpaid" ? "unpaid" : "talks_not_paid_yet",
    );
  }

  let token: string;
  let talkId: string | null;
  try {
    const asking = new URLSearchParams({
      agent_id: agentId,
      include_conversation_id: "true",
    });
    const answer = await fetch(
      `${apiUrl}/v1/convai/conversation/get-signed-url?${asking}`,
      {
        headers: { "xi-api-key": apiKey },
        signal: AbortSignal.timeout(TIMEOUT_MS),
      },
    );
    if (!answer.ok) throw new Error(`${answer.status} ${await answer.text()}`);
    token = (await answer.json()).signed_url;
    talkId = new URL(token).searchParams.get("conversation_id");
    if (!talkId) throw new Error("its URL names no talk");
  } catch (error) {
    console.warn("ElevenLabs signed no URL for a talk:", String(error));
    await database.setFinalCost(reserved.charge, 0);
    throw new Refusal("voice_model_unreachable");
  }
  await database.setTalkId(reserved.charge, talkId);
  return {
    provider: "elevenlabs",
    token,
    expiresAt: Date.now() + SIGNED_URL_LIFETIME_MS,
    config: { providerOptions: { agentId } },
  };
}
