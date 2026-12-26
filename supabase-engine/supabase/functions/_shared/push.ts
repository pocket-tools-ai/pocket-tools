// Wakes every other device that follows a topic, through Firebase Cloud
// Messaging, for each operation the relay just stored there. A push names the
// operation and nothing of what it says: the device syncs, reads it, and asks
// the tool what to show, or drops it.

import { encodeBase64Url } from "jsr:@std/encoding@1/base64url";
import { postWithServiceKey } from "./service.ts";

export type Stored = { topic: string; log: string; seq: number; hash: string };

type ServiceAccount = {
  project_id: string;
  client_email: string;
  private_key: string;
  token_uri?: string;
};

// What `FCM_SERVICE_ACCOUNT` holds: a Firebase service account key, as JSON.
// Without it nothing is pushed.
function serviceAccount(): ServiceAccount | null {
  const json = Deno.env.get("FCM_SERVICE_ACCOUNT");
  return json ? JSON.parse(json) : null;
}

type AccessToken = { token: string; until: number };

// The token held, and the one being fetched: shared by every send, so a
// batch of sends fetches one.
let held: AccessToken | null = null;
let fetching: Promise<AccessToken> | null = null;

async function signingKey(pem: string): Promise<CryptoKey> {
  const body = pem
    .replace(/-----(BEGIN|END) PRIVATE KEY-----/g, "")
    .replace(/\s+/g, "");
  const der = Uint8Array.from(atob(body), (c) => c.charCodeAt(0));
  return await crypto.subtle.importKey(
    "pkcs8",
    der,
    { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" },
    false,
    ["sign"],
  );
}

// An OAuth access token for FCM, from a JWT the service account signs; kept
// until a minute before it runs out. Decided before anything is awaited, so
// sends started together wait on the same fetch.
async function token(account: ServiceAccount): Promise<string> {
  const now = Math.floor(Date.now() / 1000);
  if (held && held.until > now + 60) return held.token;
  fetching ??= fetchToken(account)
    .then((fetched) => (held = fetched))
    .finally(() => (fetching = null));
  return (await fetching).token;
}

async function fetchToken(
  account: ServiceAccount,
): Promise<AccessToken> {
  const now = Math.floor(Date.now() / 1000);
  const tokenUri = account.token_uri ?? "https://oauth2.googleapis.com/token";
  const encode = (value: object) =>
    encodeBase64Url(new TextEncoder().encode(JSON.stringify(value)));
  const unsigned = `${encode({ alg: "RS256", typ: "JWT" })}.${
    encode({
      iss: account.client_email,
      scope: "https://www.googleapis.com/auth/firebase.messaging",
      aud: tokenUri,
      iat: now,
      exp: now + 3600,
    })
  }`;
  const signature = await crypto.subtle.sign(
    "RSASSA-PKCS1-v1_5",
    await signingKey(account.private_key),
    new TextEncoder().encode(unsigned),
  );
  const answer = await fetch(tokenUri, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({
      grant_type: "urn:ietf:params:oauth:grant-type:jwt-bearer",
      assertion: `${unsigned}.${encodeBase64Url(new Uint8Array(signature))}`,
    }),
  });
  if (!answer.ok) throw new Error(`no FCM token: ${await answer.text()}`);
  const { access_token, expires_in } = await answer.json();
  return { token: access_token, until: now + expires_in };
}

// The push one device gets for one operation. Data only, as strings: the
// notification plugin reads a push's data as a notification, keeping only
// what a notification has, so the operation goes in its `title` (the tool's
// network and the topic, `network.topic`) and its `body` (the operation's
// hash). The app's push handler reads them back and shows what the tool
// makes of the operation instead. iOS shows nothing on its own:
// `mutable-content` hands it to the app's Notification Service Extension,
// which replaces the placeholder alert, or drops it with the filtering
// entitlement.
export function message(fcmToken: string, network: string, stored: Stored) {
  return {
    token: fcmToken,
    data: { title: `${network}.${stored.topic}`, body: stored.hash },
    android: { priority: "HIGH" },
    apns: {
      headers: { "apns-push-type": "alert", "apns-priority": "10" },
      payload: {
        aps: {
          alert: { title: "eines de butxaca", body: "…" },
          "mutable-content": 1,
        },
      },
    },
  };
}

// One device to wake for one operation stored.
type Target = Stored & { public_key: string; fcm_token: string };

async function rpc(name: string, args: object): Promise<Response> {
  const answer = await postWithServiceKey(
    `/rest/v1/rpc/${name}`,
    JSON.stringify(args),
    "application/json",
  );
  if (!answer.ok) throw new Error(`${name}: ${await answer.text()}`);
  return answer;
}

// At most this many sends at once, so a busy topic does not exhaust the
// function's connections.
const AT_ONCE = 50;

// `uploader` is the Auth user that stored them, whose own devices already
// hold them.
export async function pushStored(
  network: string,
  uploader: string,
  stored: Stored[],
) {
  const account = serviceAccount();
  if (!account || stored.length === 0) return;
  // Every other subscriber of each operation's topic, in one query.
  const targets: Target[] =
    await (await rpc("push_targets", { network, uploader, stored }))
      .json();
  const send = async (target: Target) => {
    const answer = await fetch(
      `https://fcm.googleapis.com/v1/projects/${account.project_id}/messages:send`,
      {
        method: "POST",
        headers: {
          Authorization: `Bearer ${await token(account)}`,
          "Content-Type": "application/json",
        },
        body: JSON.stringify({
          message: message(target.fcm_token, network, target),
        }),
      },
    );
    if (answer.ok) {
      await answer.body?.cancel();
      return;
    }
    const failed = await answer.text();
    // A token FCM no longer knows is the device's no more.
    if (answer.status === 404 || failed.includes("UNREGISTERED")) {
      await (await rpc("forget_push_token", {
        key: target.public_key,
        token: target.fcm_token,
      })).body?.cancel();
    } else {
      console.warn(`push to ${target.public_key} failed: ${failed}`);
    }
  };
  for (let i = 0; i < targets.length; i += AT_ONCE) {
    await Promise.allSettled(targets.slice(i, i + AT_ONCE).map(send));
  }
}
