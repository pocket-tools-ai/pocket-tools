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
  replacedPurchaseId?: string;
};

export type SavedPurchase = {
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
  const responseText = await answer.text();
  if (!answer.ok) throw new Error(`${name}: ${answer.status} ${responseText}`);
  return (responseText ? JSON.parse(responseText) : null) as T;
}

const weeklyCreditsOf = (settings: Settings) => ({
  weekly_credits: settings.weeklyCredits,
  trial_weekly_credits: settings.trialWeeklyCredits,
});

export const database = {
  /** False if the purchase is another account's. */
  savePurchase: (
    account: string,
    store: Store,
    purchaseId: string,
    subscription: Subscription,
  ) =>
    call<boolean>("save_plan_purchase", {
      store,
      purchase_id: purchaseId,
      account,
      is_test: subscription.isTest,
      started_at: subscription.startedAt,
      expires_at: subscription.expiresAt,
      renews: subscription.renews,
      on_trial: subscription.onTrial,
      replaced_id: subscription.replacedPurchaseId ?? null,
    }),

  /** False once the account had the stores asked too often. */
  countStoreLookup: (account: string, mostAnHour: number) =>
    call<boolean>("count_store_lookup", { account, most_an_hour: mostAnHour }),

  recentPurchases: (account: string) =>
    call<SavedPurchase[]>("recent_plan_purchases", { account }),

  setPlanCheckedAt: (store: Store, purchaseId: string, checkedAt: Date) =>
    call<null>("set_plan_checked_at", {
      store,
      purchase_id: purchaseId,
      checked_at: checkedAt,
    }),

  creditsThisWeek: (settings: Settings, account: string) =>
    call<Credits>("plan_credits", { account, ...weeklyCreditsOf(settings) }),

  chargeMostACallMayCost: (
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
      ...weeklyCreditsOf(settings),
      reading_credits: most.readingCredits,
      credits_per_token: most.creditsPerToken,
      most_tokens: most.mostTokens,
      fewest_tokens: most.fewestTokens,
    }),

  reserveTalk: (settings: Settings, account: string, mostUnsettled: number) =>
    call<{ charge: string } | { refused: "unpaid" | "too-many" }>(
      "reserve_talk",
      { account, ...weeklyCreditsOf(settings), most_unsettled: mostUnsettled },
    ),

  setTalkId: (charge: string, talkId: string) =>
    call<null>("set_talk_id", { id: charge, talk_id: talkId }),

  talksDueForCostCheck: (account: string, everySeconds: number) =>
    call<{ id: string; talk_id: string; made_at: string }[]>(
      "talks_due_for_cost_check",
      { account, every_seconds: everySeconds },
    ),

  setFinalCost: (charge: string, credits: number) =>
    call<null>("set_final_cost", { id: charge, credits }),
};
