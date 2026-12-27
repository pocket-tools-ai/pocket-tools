import { purchaseInTransaction, subscriptionAtAppStore } from "./app-store.ts";
import {
  database,
  type HeldPurchase,
  type Store,
  type Subscription,
} from "./database.ts";
import { subscriptionAtGooglePlay } from "./google-play.ts";
import { Refusal } from "./refusal.ts";
import type { Settings } from "./settings.ts";

// The stores tell us nothing by themselves: a refund shows within this long.
const RUNNING_PLAN_CHECKED_EVERY_MS = 24 * 60 * 60 * 1000;
const EXPIRED_PLAN_CHECKED_EVERY_MS = 60 * 1000;
const FREE_PLAN_RUNS_FOR_MS = 30 * 24 * 60 * 60 * 1000;
// The app hands its plan over each time the editor opens.
const MOST_HANDED_OVER_AN_HOUR = 60;

function subscriptionAtItsStore(
  settings: Settings,
  store: Store,
  id: string,
  isTest: boolean,
): Promise<Subscription | undefined> {
  if (store === "app-store" && settings.appStore) {
    return subscriptionAtAppStore(settings.appStore, { id, isTest });
  }
  if (store === "google-play" && settings.googlePlay) {
    return subscriptionAtGooglePlay(settings.googlePlay, id);
  }
  throw new Refusal("no_plans_from_that_store");
}

export async function handOverPurchase(
  settings: Settings,
  account: string,
  platform: unknown,
  token: unknown,
) {
  if (typeof token !== "string" || !token) throw new Refusal("not_json");
  let store: Store;
  let id = token;
  let isTest = false;
  if (platform === "android") store = "google-play";
  else if (platform === "ios" && settings.appStore) {
    store = "app-store";
    const purchase = await purchaseInTransaction(settings.appStore, token);
    if (!purchase) throw new Refusal("purchase_not_taken");
    ({ id, isTest } = purchase);
  } else throw new Refusal("no_plans_from_that_store");

  if (!await database.mayAskStore(account, MOST_HANDED_OVER_AN_HOUR)) {
    throw new Refusal("too_many_purchases");
  }
  let subscription: Subscription | undefined;
  try {
    subscription = await subscriptionAtItsStore(settings, store, id, isTest);
  } catch (why) {
    if (why instanceof Refusal) throw why;
    console.warn("a store did not say what a purchase is:", String(why));
    throw new Refusal("store_unreachable");
  }
  if (!subscription) throw new Refusal("purchase_not_taken");
  if (subscription.isTest && !settings.acceptsTestPurchases) {
    console.info("a tester's purchase was not taken");
    throw new Refusal("purchase_not_taken");
  }
  if (!await database.keepPurchase(account, store, id, subscription)) {
    throw new Refusal("purchase_of_another_account");
  }
}

// The credits are counted as a paid plan's are, so what everybody spends
// together has a weekly limit.
async function keepFreePlan(account: string) {
  await database.keepPurchase(account, "google-play", "free", {
    isTest: false,
    startedAt: new Date(),
    expiresAt: new Date(Date.now() + FREE_PLAN_RUNS_FOR_MS),
    renews: true,
    onTrial: false,
  });
}

const isDueForACheck = (held: HeldPurchase) => {
  const isRunning = Date.parse(held.expires_at) > Date.now();
  const every = isRunning
    ? RUNNING_PLAN_CHECKED_EVERY_MS
    : EXPIRED_PLAN_CHECKED_EVERY_MS;
  return Date.parse(held.checked_at) + every <= Date.now();
};

const ended = (isTest: boolean): Subscription => ({
  isTest,
  startedAt: new Date(),
  expiresAt: new Date(),
  renews: false,
  onTrial: false,
});

/** Asks the store again about a plan that may have renewed, or been refunded. */
export async function bringPlanUpToDate(settings: Settings, account: string) {
  if (settings.isFree) return await keepFreePlan(account);
  const held = await database.latestPurchase(account);
  if (!held) return;
  const { store, purchase_id: id, is_test: isTest } = held;
  const isRunning = Date.parse(held.expires_at) > Date.now();
  if (isTest && !settings.acceptsTestPurchases) {
    if (isRunning) {
      await database.keepPurchase(account, store, id, ended(isTest));
    }
    return;
  }
  if (!isDueForACheck(held)) return;
  try {
    const now = await subscriptionAtItsStore(settings, store, id, isTest);
    await database.keepPurchase(
      account,
      store,
      id,
      now ?? ended(isTest),
    );
  } catch (why) {
    console.warn("a plan could not be checked again:", String(why));
    // One already paid for is not lost to its store being down.
    if (!isRunning) {
      throw new Refusal("plan_not_looked_up");
    }
  }
}
