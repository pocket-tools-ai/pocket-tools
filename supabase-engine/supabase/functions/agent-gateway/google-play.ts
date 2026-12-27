import { importPKCS8, SignJWT } from "npm:jose@6.1.3";
import type { Subscription } from "./database.ts";
import { PLAN_PRODUCT } from "./plan-product.ts";
import type { GooglePlaySettings } from "./settings.ts";

const TIMEOUT_MS = 15_000;
const STATES_WITH_ACCESS = [
  "SUBSCRIPTION_STATE_ACTIVE",
  "SUBSCRIPTION_STATE_IN_GRACE_PERIOD",
  // Until it expires.
  "SUBSCRIPTION_STATE_CANCELED",
];

type SubscriptionPurchase = {
  /** The one it takes the place of, when they subscribed again in time. */
  linkedPurchaseToken?: string;
  subscriptionState: string;
  startTime?: string;
  acknowledgementState?: string;
  testPurchase?: object;
  lineItems?: {
    productId: string;
    expiryTime?: string;
    autoRenewingPlan?: { autoRenewEnabled?: boolean };
    offerPhase?: { freeTrial?: object };
  }[];
};

let accessToken: { token: string; until: number } | undefined;

async function googleAccessToken(play: GooglePlaySettings): Promise<string> {
  if (accessToken && accessToken.until > Date.now()) return accessToken.token;
  const key = await importPKCS8(play.serviceAccount.private_key, "RS256");
  const assertion = await new SignJWT({
    scope: "https://www.googleapis.com/auth/androidpublisher",
  })
    .setProtectedHeader({ alg: "RS256", typ: "JWT" })
    .setIssuer(play.serviceAccount.client_email)
    .setAudience("https://oauth2.googleapis.com/token")
    .setIssuedAt()
    .setExpirationTime("1 hour")
    .sign(key);
  const answer = await fetch(play.tokenUrl, {
    method: "POST",
    body: new URLSearchParams({
      grant_type: "urn:ietf:params:oauth:grant-type:jwt-bearer",
      assertion,
    }),
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (!answer.ok) {
    throw new Error(`Google gave no token: ${await answer.text()}`);
  }
  const { access_token, expires_in } = await answer.json();
  accessToken = {
    token: access_token,
    until: Date.now() + (expires_in - 60) * 1000,
  };
  return access_token;
}

/** Undefined if Google Play knows of no such plan. */
export async function fetchGooglePlaySubscription(
  play: GooglePlaySettings,
  purchaseToken: string,
): Promise<Subscription | undefined> {
  const headers = { authorization: `Bearer ${await googleAccessToken(play)}` };
  const purchases =
    `${play.apiUrl}/androidpublisher/v3/applications/${play.package}/purchases`;
  const token = encodeURIComponent(purchaseToken);
  const answer = await fetch(`${purchases}/subscriptionsv2/tokens/${token}`, {
    headers,
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if ([400, 404, 410].includes(answer.status)) {
    console.info("Google Play knows no such purchase:", await answer.text());
    return undefined;
  }
  if (!answer.ok) {
    throw new Error(`Google Play: ${answer.status} ${await answer.text()}`);
  }
  const purchase: SubscriptionPurchase = await answer.json();
  const plan = purchase.lineItems?.find((item) =>
    item.productId === PLAN_PRODUCT
  );
  // One still waiting for its payment has not started.
  if (!plan?.expiryTime || !purchase.startTime) return undefined;

  const hasAccess = STATES_WITH_ACCESS.includes(purchase.subscriptionState);
  // Google gives back what nobody acknowledged within three days, and the
  // phone may never have got to it.
  if (
    hasAccess &&
    purchase.acknowledgementState === "ACKNOWLEDGEMENT_STATE_PENDING"
  ) {
    const acknowledged = await fetch(
      `${purchases}/subscriptions/${PLAN_PRODUCT}/tokens/${token}:acknowledge`,
      { method: "POST", headers, signal: AbortSignal.timeout(TIMEOUT_MS) },
    );
    const responseText = await acknowledged.text();
    if (!acknowledged.ok) {
      console.warn("a purchase was not acknowledged:", responseText);
    }
  }
  const expires = new Date(plan.expiryTime);
  return {
    isTest: purchase.testPurchase !== undefined,
    replacedPurchaseId: purchase.linkedPurchaseToken,
    startedAt: new Date(purchase.startTime),
    expiresAt: hasAccess ? expires : new Date(Math.min(+expires, Date.now())),
    renews: hasAccess && plan.autoRenewingPlan?.autoRenewEnabled === true,
    onTrial: plan.offerPhase?.freeTrial !== undefined,
  };
}
