import { postWithServiceKey } from "../_shared/service.ts";
import type { Settings } from "./settings.ts";

export type Store = "app-store" | "google-play";

/** What a store says of a purchase now. */
export type Subscription = {
  isTest: boolean;
  startedAt: Date;
  /** Past once it gives no access, for whatever reason. */
  expiresAt: Date;
  renews: boolean;
  onTrial: boolean;
};

export type HeldPurchase = {
  store: Store;
  purchase_id: string;
  is_test: boolean;
  expires_at: string;
  checked_at: string;
};

export type Credits = { left: number; renews: number | null };

async function call<T>(name: string, given: object): Promise<T> {
  const answer = await postWithServiceKey(
    `/rest/v1/rpc/${name}`,
    JSON.stringify(given),
    "application/json",
    AbortSignal.timeout(15_000),
  );
  const said = await answer.text();
  if (!answer.ok) throw new Error(`${name}: ${answer.status} ${said}`);
  return (said ? JSON.parse(said) : null) as T;
}

const weekOf = (settings: Settings) => ({
  weekly_credits: settings.weeklyCredits,
  trial_weekly_credits: settings.trialWeeklyCredits,
});

export const database = {
  /** False if the purchase is another account's. */
  keepPurchase: (
    account: string,
    store: Store,
    purchaseId: string,
    subscription: Subscription,
  ) =>
    call<boolean>("keep_plan_purchase", {
      store,
      purchase_id: purchaseId,
      account,
      is_test: subscription.isTest,
      started_at: subscription.startedAt,
      expires_at: subscription.expiresAt,
      renews: subscription.renews,
      on_trial: subscription.onTrial,
    }),

  latestPurchase: (account: string) =>
    call<HeldPurchase | null>("latest_plan_purchase", { account }),

  credits: (settings: Settings, account: string) =>
    call<Credits>("plan_credits", { account, ...weekOf(settings) }),

  chargeCodingCall: (
    settings: Settings,
    account: string,
    most: {
      readingCredits: number;
      creditsPerToken: number;
      mostTokens: number;
      fewestTokens: number;
    },
  ) =>
    call<
      { charge: string; tokens: number } | { refused: "unpaid" | "too-few" }
    >("charge_coding_call", {
      account,
      ...weekOf(settings),
      reading_credits: most.readingCredits,
      credits_per_token: most.creditsPerToken,
      most_tokens: most.mostTokens,
      fewest_tokens: most.fewestTokens,
    }),

  beginTalk: (
    settings: Settings,
    account: string,
    talkId: string,
    mostUnsettled: number,
  ) =>
    call<"unpaid" | "too-many" | null>("begin_talk", {
      account,
      ...weekOf(settings),
      talk_id: talkId,
      most_unsettled: mostUnsettled,
    }),

  talksToAskAbout: (account: string, everySeconds: number) =>
    call<{ id: string; talk_id: string; made_at: string }[]>(
      "talks_to_ask_about",
      { account, every_seconds: everySeconds },
    ),

  settle: (charge: string, credits: number) =>
    call<null>("settle_model_charge", { id: charge, credits }),
};
