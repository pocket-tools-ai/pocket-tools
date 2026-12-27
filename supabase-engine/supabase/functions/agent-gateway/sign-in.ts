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

const EVERYBODY = "everybody";
const SESSION_DURATION = "30 days";

const utf8 = new TextEncoder();

// Kept between requests: the keys are fetched again only for one not known yet.
const publishedKeys = new Map<string, ReturnType<typeof createRemoteJWKSet>>();

function keysAt(url: string) {
  let keys = publishedKeys.get(url);
  if (!keys) {
    keys = createRemoteJWKSet(new URL(url), { timeoutDuration: 15_000 });
    publishedKeys.set(url, keys);
  }
  return keys;
}

// Hashed: the person's number at the provider is kept nowhere.
async function accountOf(provider: string, sub: string): Promise<string> {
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
    ({ payload: signed } = await jwtVerify(token, keysAt(provider.keysUrl), {
      // Never a secret's: a token cannot pick a way of signing that needs no
      // published key.
      algorithms: ["RS256", "ES256"],
      audience: provider.appIds,
      issuer: provider.issuers,
      requiredClaims: ["sub", "exp"],
    }));
  } catch (why) {
    const unreachable = !(why instanceof errors.JOSEError) ||
      why instanceof errors.JWKSTimeout ||
      why.code === "ERR_JOSE_GENERIC";
    console.info("a sign-in was not taken:", String(why));
    throw new Refusal(
      unreachable ? "signers_unreachable" : "sign_in_not_taken",
    );
  }
  return await new SignJWT()
    .setProtectedHeader({ alg: "HS256" })
    .setSubject(await accountOf(provider.name, signed.sub!))
    .setExpirationTime(SESSION_DURATION)
    .sign(utf8.encode(settings.sessionSecret));
}

export async function signedInAccount(
  settings: Settings,
  request: Request,
): Promise<string> {
  if (settings.isFree) return EVERYBODY;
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
