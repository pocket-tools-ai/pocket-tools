// Wakes every other device that follows a topic, through Firebase Cloud
// Messaging, for each operation the relay just stored there. A push names the
// operation and nothing of what it says: the device syncs, reads it, and asks
// the tool what to show, or drops it.

import { encodeBase64Url } from "jsr:@std/encoding@1/base64url";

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

let accessToken: { token: string; until: number } | null = null;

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
// until a minute before it runs out.
async function token(account: ServiceAccount): Promise<string> {
  const now = Math.floor(Date.now() / 1000);
  if (accessToken && accessToken.until > now + 60) return accessToken.token;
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
  accessToken = { token: access_token, until: now + expires_in };
  return access_token;
}

// The push one device gets for one operation. Data only, as strings; iOS
// shows nothing on its own: `mutable-content` hands it to the app's
// Notification Service Extension, which replaces the placeholder alert, or
// drops it with the filtering entitlement.
export function message(fcmToken: string, network: string, stored: Stored) {
  const [author, log] = stored.log.split(".");
  return {
    token: fcmToken,
    data: {
      network,
      topic: stored.topic,
      author,
      log,
      seq: String(stored.seq),
      hash: stored.hash,
    },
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

type Target = { public_key: string; fcm_token: string };

async function asService(path: string, body: object): Promise<Response> {
  const key = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;
  return await fetch(`${Deno.env.get("SUPABASE_URL")}${path}`, {
    method: "POST",
    headers: {
      apikey: key,
      Authorization: `Bearer ${key}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify(body),
  });
}

// Every subscriber of the operation's topic in `network` but its author.
async function targets(network: string, stored: Stored): Promise<Target[]> {
  const [author] = stored.log.split(".");
  const answer = await asService("/rest/v1/rpc/push_targets", {
    network,
    topic: stored.topic,
    author,
  });
  if (!answer.ok) throw new Error(`no push targets: ${await answer.text()}`);
  return await answer.json();
}

// A token FCM no longer knows is the device's no more.
async function forget(target: Target) {
  const key = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;
  const url = new URL(`${Deno.env.get("SUPABASE_URL")}/rest/v1/push_tokens`);
  url.searchParams.set("public_key", `eq.${target.public_key}`);
  url.searchParams.set("fcm_token", `eq.${target.fcm_token}`);
  await fetch(url, {
    method: "DELETE",
    headers: { apikey: key, Authorization: `Bearer ${key}` },
  });
}

// At most this many sends at once, so a busy topic does not exhaust the
// function's connections.
const AT_ONCE = 50;

export async function pushStored(network: string, stored: Stored[]) {
  const account = serviceAccount();
  if (!account || stored.length === 0) return;
  const sends: (() => Promise<void>)[] = [];
  for (const operation of stored) {
    for (const target of await targets(network, operation)) {
      sends.push(async () => {
        const answer = await fetch(
          `https://fcm.googleapis.com/v1/projects/${account.project_id}/messages:send`,
          {
            method: "POST",
            headers: {
              Authorization: `Bearer ${await token(account)}`,
              "Content-Type": "application/json",
            },
            body: JSON.stringify({
              message: message(target.fcm_token, network, operation),
            }),
          },
        );
        if (answer.ok) {
          await answer.body?.cancel();
          return;
        }
        const failed = await answer.text();
        if (answer.status === 404 || failed.includes("UNREGISTERED")) {
          await forget(target);
        } else {
          console.warn(`push to ${target.public_key} failed: ${failed}`);
        }
      });
    }
  }
  for (let i = 0; i < sends.length; i += AT_ONCE) {
    await Promise.allSettled(sends.slice(i, i + AT_ONCE).map((send) => send()));
  }
}
