import {
  BasicConstraintsExtension,
  X509Certificate,
} from "npm:@peculiar/x509@1.14.2";
import {
  compactVerify,
  decodeJwt,
  decodeProtectedHeader,
  importPKCS8,
  SignJWT,
} from "npm:jose@6.1.3";
import type { Subscription } from "./database.ts";
import { PLAN_PRODUCT } from "./plan-product.ts";
import type { AppStoreSettings } from "./settings.ts";

const TIMEOUT_MS = 15_000;
// What marks the certificates Apple signs App Store receipts with.
const APPLE_SIGNING_CERTIFICATE_OID = "1.2.840.113635.100.6.11.1";
const APPLE_INTERMEDIATE_CERTIFICATE_OID = "1.2.840.113635.100.6.2.1";

// Apple sends these with a 404, though the purchase may well exist.
const RETRYABLE_ERROR_CODES = [4040002, 4040004, 4040006];

const ACTIVE = 1;
const IN_GRACE_PERIOD = 4;

type Transaction = {
  originalTransactionId: string;
  originalPurchaseDate: number;
  expiresDate?: number;
  bundleId: string;
  productId: string;
  environment: string;
  offerDiscountType?: string;
  signedDate: number;
};

type Renewal = { autoRenewStatus?: number; gracePeriodExpiresDate?: number };

type Statuses = {
  data?: {
    lastTransactions?: {
      originalTransactionId: string;
      status: number;
      signedTransactionInfo: string;
      signedRenewalInfo: string;
    }[];
  }[];
};

export type AppStorePurchase = { id: string; isTest: boolean };

/** Undefined unless Apple signed it for this app's plan: the numbers of
 * transactions can be guessed, so the phone's word alone is not enough. */
export async function verifyAppStoreTransaction(
  store: AppStoreSettings,
  signedTransaction: string,
): Promise<AppStorePurchase | undefined> {
  try {
    const chain = decodeProtectedHeader(signedTransaction).x5c;
    if (chain?.length !== 3) {
      throw new Error("not signed by three certificates");
    }
    const [signing, intermediate] = chain.map((one) =>
      new X509Certificate(one)
    );
    const root = new X509Certificate(store.rootCertificate);
    const date = new Date(decodeJwt<Transaction>(signedTransaction).signedDate);
    const isTrusted = await intermediate.verify({ publicKey: root, date }) &&
      await signing.verify({ publicKey: intermediate, date }) &&
      intermediate.getExtension(BasicConstraintsExtension)?.ca === true &&
      intermediate.getExtension(APPLE_INTERMEDIATE_CERTIFICATE_OID) !== null &&
      signing.getExtension(APPLE_SIGNING_CERTIFICATE_OID) !== null;
    if (!isTrusted) throw new Error("not signed by Apple");
    const key = await signing.publicKey.export(
      { name: "ECDSA", namedCurve: "P-256" },
      ["verify"],
    );
    const { payload } = await compactVerify(signedTransaction, key, {
      algorithms: ["ES256"],
    });
    const transaction: Transaction = JSON.parse(
      new TextDecoder().decode(payload),
    );
    if (
      transaction.bundleId !== store.bundleId ||
      transaction.productId !== PLAN_PRODUCT ||
      !["Production", "Sandbox"].includes(transaction.environment)
    ) throw new Error("not for this app's plan");
    return {
      id: transaction.originalTransactionId,
      isTest: transaction.environment === "Sandbox",
    };
  } catch (error) {
    console.info("a transaction was not taken:", String(error));
    return undefined;
  }
}

async function appStoreRequestToken(store: AppStoreSettings): Promise<string> {
  return await new SignJWT({ bid: store.bundleId })
    .setProtectedHeader({ alg: "ES256", kid: store.keyId, typ: "JWT" })
    .setIssuer(store.issuerId)
    .setAudience("appstoreconnect-v1")
    .setIssuedAt()
    .setExpirationTime("10 minutes")
    .sign(await importPKCS8(store.privateKey, "ES256"));
}

/** Undefined if the App Store knows of no such plan. */
export async function fetchAppStoreSubscription(
  store: AppStoreSettings,
  purchase: AppStorePurchase,
): Promise<Subscription | undefined> {
  const url = purchase.isTest ? store.sandboxApiUrl : store.apiUrl;
  const answer = await fetch(
    `${url}/inApps/v1/subscriptions/${encodeURIComponent(purchase.id)}`,
    {
      headers: { authorization: `Bearer ${await appStoreRequestToken(store)}` },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    },
  );
  if (!answer.ok) {
    const responseText = await answer.text();
    const isRetryable = RETRYABLE_ERROR_CODES.some((code) =>
      responseText.includes(String(code))
    );
    if (![400, 404].includes(answer.status) || isRetryable) {
      throw new Error(`the App Store: ${answer.status} ${responseText}`);
    }
    console.info("the App Store knows no such purchase:", responseText);
    return undefined;
  }
  const { data = [] }: Statuses = await answer.json();
  const last = data
    .flatMap((group) => group.lastTransactions ?? [])
    .find((last) => last.originalTransactionId === purchase.id);
  if (!last) return undefined;
  // Apple itself just answered them: their signatures would add nothing.
  const transaction = decodeJwt<Transaction>(last.signedTransactionInfo);
  const renewal = decodeJwt<Renewal>(last.signedRenewalInfo);
  if (transaction.productId !== PLAN_PRODUCT) return undefined;

  const hasAccess = [ACTIVE, IN_GRACE_PERIOD].includes(last.status);
  const expires = last.status === IN_GRACE_PERIOD
    ? renewal.gracePeriodExpiresDate ?? transaction.expiresDate
    : transaction.expiresDate;
  if (expires === undefined) return undefined;
  return {
    isTest: purchase.isTest,
    startedAt: new Date(transaction.originalPurchaseDate),
    expiresAt: new Date(hasAccess ? expires : Math.min(expires, Date.now())),
    renews: hasAccess && renewal.autoRenewStatus === 1,
    onTrial: transaction.offerDiscountType === "FREE_TRIAL",
  };
}
