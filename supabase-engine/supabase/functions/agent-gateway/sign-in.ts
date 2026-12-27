import {
  createRemoteJWKSet,
  errors,
  type JWTPayload,
  jwtVerify,
  SignJWT,
} from "npm:jose@6.1.3";
import { encodeHex } from "jsr:@std/encoding@1/hex";
import { Refusal } from "./refusal.ts";
import type { Settings } from "./settings.ts";

const SHARED_FREE_ACCOUNT = "everybody";
const SESSION_DURATION = "30 days";

const utf8 = new TextEncoder();

// Kept between requests: the keys are fetched again only for one not known yet.
const publishedKeys = new Map<string, ReturnType<typeof createRemoteJWKSet>>();

function publishedKeysFrom(url: string) {
  let keys = publishedKeys.get(url);
  if (!keys) {
    keys = createRemoteJWKSet(new URL(url), { timeoutDuration: 15_000 });
    publishedKeys.set(url, keys);
  }
  return keys;
}

// Hashed: the person's number at the provider is kept nowhere.
async function accountIdFor(provider: string, sub: string): Promise<string> {
  const named = utf8.encode(`${provider}:${sub}`);
  return encodeHex(await crypto.subtle.digest("SHA-256", named));
}

export async function signIn(
  settings: Settings,
  name: unknown,
  token: unknown,
): Promise<string> {
  const provider = settings.signInProviders.find((known) =>
    known.name === name
  );
  if (!provider || typeof token !== "string") {
    throw new Refusal("sign_in_not_taken");
  }
  let signed: JWTPayload;
  try {
    ({ payload: signed } = await jwtVerify(
      token,
      publishedKeysFrom(provider.keysUrl),
      {
        // Never a secret's: a token cannot pick a way of signing that needs no
        // published key.
        algorithms: ["RS256", "ES256"],
        audience: provider.appIds,
        issuer: provider.issuers,
        requiredClaims: ["sub", "exp"],
      },
    ));
  } catch (error) {
    const unreachable = !(error instanceof errors.JOSEError) ||
      error instanceof errors.JWKSTimeout ||
      error.code === "ERR_JOSE_GENERIC";
    console.info("a sign-in was not taken:", String(error));
    throw new Refusal(
      unreachable ? "signers_unreachable" : "sign_in_not_taken",
    );
  }
  return await new SignJWT()
    .setProtectedHeader({ alg: "HS256" })
    .setSubject(await accountIdFor(provider.name, signed.sub!))
    .setExpirationTime(SESSION_DURATION)
    .sign(utf8.encode(settings.sessionSecret));
}

export async function authenticateAccount(
  settings: Settings,
  request: Request,
): Promise<string> {
  if (settings.isFree) return SHARED_FREE_ACCOUNT;
  const session = request.headers.get("authorization")?.match(/^Bearer (.+)$/)
    ?.[1];
  if (!session) throw new Refusal("signed_out");
  try {
    const secret = utf8.encode(settings.sessionSecret);
    const { payload } = await jwtVerify(session, secret, {
      algorithms: ["HS256"],
      requiredClaims: ["sub", "exp"],
    });
    return payload.sub!;
  } catch {
    throw new Refusal("signed_out");
  }
}
