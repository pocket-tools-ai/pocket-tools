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

const isDueForACheck = (held: HeldPurchase) => {
  const isRunning = Date.parse(held.expires_at) > Date.now();
  const every = isRunning
    ? RUNNING_PLAN_CHECKED_EVERY_MS
    : EXPIRED_PLAN_CHECKED_EVERY_MS;
  return Date.parse(held.checked_at) + every <= Date.now();
};

/** Asks the store again about a plan that may have renewed, or been refunded. */
export async function bringPlanUpToDate(settings: Settings, account: string) {
  const held = await database.latestPurchase(account);
  if (!held || !isDueForACheck(held)) return;
  const { store, purchase_id: id, is_test: isTest } = held;
  try {
    const now = await subscriptionAtItsStore(settings, store, id, isTest);
    await database.keepPurchase(
      account,
      store,
      id,
      now ?? {
        isTest,
        startedAt: new Date(),
        expiresAt: new Date(),
        renews: false,
        onTrial: false,
      },
    );
  } catch (why) {
    console.warn("a plan could not be checked again:", String(why));
    // One already paid for is not lost to its store being down.
    if (Date.parse(held.expires_at) <= Date.now()) {
      throw new Refusal("plan_not_looked_up");
    }
  }
}
