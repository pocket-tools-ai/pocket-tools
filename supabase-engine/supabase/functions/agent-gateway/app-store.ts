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
import type { AppStore } from "./settings.ts";

const TIMEOUT_MS = 15_000;
// What marks the certificates Apple signs App Store receipts with.
const SIGNING_CERTIFICATE_MARK = "1.2.840.113635.100.6.11.1";
const INTERMEDIATE_CERTIFICATE_MARK = "1.2.840.113635.100.6.2.1";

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
export async function purchaseInTransaction(
  store: AppStore,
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
      intermediate.getExtension(INTERMEDIATE_CERTIFICATE_MARK) !== null &&
      signing.getExtension(SIGNING_CERTIFICATE_MARK) !== null;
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
  } catch (why) {
    console.info("a transaction was not taken:", String(why));
    return undefined;
  }
}

async function requestToken(store: AppStore): Promise<string> {
  return await new SignJWT({ bid: store.bundleId })
    .setProtectedHeader({ alg: "ES256", kid: store.keyId, typ: "JWT" })
    .setIssuer(store.issuerId)
    .setAudience("appstoreconnect-v1")
    .setIssuedAt()
    .setExpirationTime("10 minutes")
    .sign(await importPKCS8(store.privateKey, "ES256"));
}

/** Undefined if the App Store knows of no such plan. */
export async function subscriptionAtAppStore(
  store: AppStore,
  purchase: AppStorePurchase,
): Promise<Subscription | undefined> {
  const url = purchase.isTest ? store.sandboxApiUrl : store.apiUrl;
  const answer = await fetch(
    `${url}/inApps/v1/subscriptions/${encodeURIComponent(purchase.id)}`,
    {
      headers: { authorization: `Bearer ${await requestToken(store)}` },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    },
  );
  if ([400, 404].includes(answer.status)) {
    console.info("the App Store knows no such purchase:", await answer.text());
    return undefined;
  }
  if (!answer.ok) {
    throw new Error(`the App Store: ${answer.status} ${await answer.text()}`);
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
