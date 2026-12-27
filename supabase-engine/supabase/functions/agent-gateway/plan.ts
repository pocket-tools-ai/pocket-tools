import {
  fetchAppStoreSubscription,
  verifyAppStoreTransaction,
} from "./app-store.ts";
import {
  database,
  type SavedPurchase,
  type Store,
  type Subscription,
} from "./database.ts";
import { fetchGooglePlaySubscription } from "./google-play.ts";
import { Refusal } from "./refusal.ts";
import type { Settings } from "./settings.ts";

// The stores tell us nothing by themselves: a refund shows within this long.
const RUNNING_PLAN_CHECKED_EVERY_MS = 24 * 60 * 60 * 1000;
// Whoever paid would otherwise wait for the store at every call.
const RUNNING_PLAN_CHECKED_AFTER_FAILURE_MS = 10 * 60 * 1000;
const EXPIRED_PLAN_CHECKED_EVERY_MS = 60 * 1000;
const FREE_PLAN_RUNS_FOR_MS = 30 * 24 * 60 * 60 * 1000;
// The app hands its plan over each time the editor opens.
const MAX_STORE_LOOKUPS_PER_HOUR = 60;

type Purchase = { store: Store; id: string; isTest: boolean };

function fetchSubscription(
  settings: Settings,
  { store, id, isTest }: Purchase,
): Promise<Subscription | undefined> {
  if (store === "app-store" && settings.appStore) {
    return fetchAppStoreSubscription(settings.appStore, { id, isTest });
  }
  if (store === "google-play" && settings.googlePlay) {
    return fetchGooglePlaySubscription(settings.googlePlay, id);
  }
  throw new Refusal("no_plans_from_that_store");
}

async function identifyPurchase(
  settings: Settings,
  platform: unknown,
  token: string,
): Promise<Purchase> {
  if (platform === "android") {
    return { store: "google-play", id: token, isTest: false };
  }
  if (platform === "ios" && settings.appStore) {
    const purchase = await verifyAppStoreTransaction(settings.appStore, token);
    if (!purchase) throw new Refusal("purchase_not_taken");
    return { store: "app-store", ...purchase };
  }
  throw new Refusal("no_plans_from_that_store");
}

export async function verifyAndSavePurchase(
  settings: Settings,
  account: string,
  platform: unknown,
  token: unknown,
) {
  if (typeof token !== "string" || !token) throw new Refusal("not_json");
  const purchase = await identifyPurchase(settings, platform, token);
  if (!await database.countStoreLookup(account, MAX_STORE_LOOKUPS_PER_HOUR)) {
    throw new Refusal("too_many_purchases");
  }
  let subscription: Subscription | undefined;
  try {
    subscription = await fetchSubscription(settings, purchase);
  } catch (error) {
    if (error instanceof Refusal) throw error;
    console.warn("a store did not say what a purchase is:", String(error));
    throw new Refusal("store_unreachable");
  }
  if (!subscription) throw new Refusal("purchase_not_taken");
  if (subscription.isTest && !settings.acceptsTestPurchases) {
    console.info("a tester's purchase was not taken");
    throw new Refusal("purchase_not_taken");
  }
  const { store, id } = purchase;
  if (!await database.savePurchase(account, store, id, subscription)) {
    throw new Refusal("purchase_of_another_account");
  }
}

// The credits are counted as a paid plan's are, so what everybody spends
// together has a weekly limit.
async function extendFreePlan(account: string) {
  await database.savePurchase(account, "google-play", "free", {
    isTest: false,
    startedAt: new Date(),
    expiresAt: new Date(Date.now() + FREE_PLAN_RUNS_FOR_MS),
    renews: true,
    onTrial: false,
  });
}

const isRunning = (saved: SavedPurchase) =>
  Date.parse(saved.expires_at) > Date.now();

const isDueForStoreCheck = (saved: SavedPurchase) => {
  const checkedEvery = isRunning(saved)
    ? RUNNING_PLAN_CHECKED_EVERY_MS
    : EXPIRED_PLAN_CHECKED_EVERY_MS;
  return Date.parse(saved.checked_at) + checkedEvery <= Date.now();
};

const subscriptionEndedNow = (isTest: boolean): Subscription => ({
  isTest,
  startedAt: new Date(),
  expiresAt: new Date(),
  renews: false,
  onTrial: false,
});

/** Resolves with whether it is running now. */
async function refreshPurchase(
  settings: Settings,
  account: string,
  saved: SavedPurchase,
): Promise<boolean> {
  const { store, purchase_id: id, is_test: isTest } = saved;
  const save = (subscription: Subscription) =>
    database.savePurchase(account, store, id, subscription);

  if (isTest && !settings.acceptsTestPurchases) {
    if (isRunning(saved)) await save(subscriptionEndedNow(isTest));
    return false;
  }
  if (!isDueForStoreCheck(saved)) return isRunning(saved);
  try {
    const subscription =
      await fetchSubscription(settings, { store, id, isTest }) ??
        subscriptionEndedNow(isTest);
    await save(subscription);
    return subscription.expiresAt.getTime() > Date.now();
  } catch (error) {
    console.warn("a plan could not be checked again:", String(error));
    // One already paid for is not lost to its store being down.
    if (isRunning(saved)) {
      await database.setPlanCheckedAt(
        store,
        id,
        new Date(
          Date.now() - RUNNING_PLAN_CHECKED_EVERY_MS +
            RUNNING_PLAN_CHECKED_AFTER_FAILURE_MS,
        ),
      );
      return true;
    }
    throw new Refusal("plan_not_looked_up");
  }
}

/** Asks the stores again about plans that may have renewed, or been
 * refunded. */
export async function refreshPlan(settings: Settings, account: string) {
  if (settings.isFree) return await extendFreePlan(account);
  const saved = await database.recentPurchases(account);
  const refresh = (purchase: SavedPurchase) =>
    refreshPurchase(settings, account, purchase);

  const stillRunning = await Promise.all(saved.filter(isRunning).map(refresh));
  if (stillRunning.includes(true)) return;
  const expired = saved.filter((purchase) => !isRunning(purchase));
  const renewed = await Promise.allSettled(expired.map(refresh));
  if (renewed.some((one) => one.status === "fulfilled" && one.value)) return;
  const failed = renewed.find((one) => one.status === "rejected");
  if (failed) throw failed.reason;
}
