// The only way into the relay's `store_operations`: an operation is kept
// once p2panda's own checks (../_shared/verifier.ts) find it signed by its
// author over the body it comes with, and of the topic it is sent in, and it
// is kept where its header says, never where the device says, linked to the
// one before it. A refused operation refuses its log from there on; every
// other log is kept, and the answer says which logs were refused and why.
//
// Only a device signed in with its p2panda key stores. Each operation the
// relay did not hold before wakes every device that follows its topic in the
// tool's network the request names, but its author's and the uploader's
// (../_shared/push.ts), after the answer, so syncing waits on no push.

import { decodeBase64 } from "jsr:@std/encoding@1/base64";
import { decodeBase64Url } from "jsr:@std/encoding@1/base64url";
import { postWithServiceKey } from "../_shared/service.ts";
import { pushStored, type Stored } from "../_shared/push.ts";
import { verify } from "../_shared/verifier.ts";

// The Supabase edge runtime's: keeps the function alive until it settles.
declare const EdgeRuntime: { waitUntil(promise: Promise<unknown>): void };

type SentOperation = { header: string; body?: string | null };

type RefusedLog =
  & { topic: string; log: string }
  & (
    | { reason: "not-signed" | "not-its-body" | "not-of-topic"; seq: number }
    | { reason: "not-next"; seq: number; next: number }
    | { reason: "not-linked"; seq: number }
  );

const TOPIC = /^[0-9a-f]{64}$/;
const NETWORK = TOPIC;

// The Auth user of a device signed in with its key, if the token the gateway
// verified (`verify_jwt`) is one's: the anon key is a token the gateway lets
// through too, and `app_metadata`, unlike `user_metadata`, only Auth writes.
function signedInUser(request: Request): string | null {
  const token = request.headers.get("Authorization")?.replace(/^Bearer /, "");
  try {
    const claims = JSON.parse(
      new TextDecoder().decode(decodeBase64Url(token!.split(".")[1])),
    );
    const signedIn = claims.role === "authenticated" &&
      claims.app_metadata?.providers?.includes("web3") &&
      typeof claims.sub === "string";
    return signedIn ? claims.sub : null;
  } catch {
    return null;
  }
}

function badRequest(why: string): Response {
  return new Response(why, { status: 400 });
}

Deno.serve(async (request) => {
  const uploader = signedInUser(request);
  if (uploader === null) {
    return new Response("sign in with the device's key", { status: 401 });
  }
  let operations: Record<string, SentOperation[]>;
  let network: unknown;
  try {
    ({ operations, network } = await request.json());
  } catch {
    return badRequest("not JSON");
  }
  if (typeof network !== "string" || !NETWORK.test(network)) {
    return badRequest("no network");
  }
  const networkId: string = network;

  const placed = [];
  const refused: RefusedLog[] = [];
  for (const [topic, ofTopic] of Object.entries(operations ?? {})) {
    if (!TOPIC.test(topic) || !Array.isArray(ofTopic)) {
      return badRequest(`not a topic's operations: ${topic}`);
    }
    const refusedLogs = new Set<string>();
    for (const operation of ofTopic) {
      let verdict;
      try {
        verdict = verify(
          topic,
          decodeBase64(operation.header),
          operation.body == null ? null : decodeBase64(operation.body),
        );
      } catch {
        return badRequest(`not an operation in topic ${topic}`);
      }
      // An honest device sends none: there is no log to refuse it in.
      if ("unplaced" in verdict) {
        return badRequest(`${verdict.unplaced} in topic ${topic}`);
      }
      if ("refused" in verdict) {
        if (!refusedLogs.has(verdict.place.log)) {
          refusedLogs.add(verdict.place.log);
          refused.push({ topic, ...verdict.place, reason: verdict.refused });
        }
        continue;
      }
      const { verified } = verdict;
      if (refusedLogs.has(verified.log)) continue;
      // Only the signed bytes are taken from the device; whatever else it
      // says about where they go is not.
      const { header, body } = operation;
      placed.push({ topic, ...verified, header, body });
    }
  }

  const stored = await postWithServiceKey(
    "/rest/v1/rpc/store_operations",
    JSON.stringify({ operations: placed }),
    "application/json",
  );
  if (!stored.ok) {
    return new Response(await stored.text(), { status: 502 });
  }
  const { refused: refusedThere, stored: newlyStored }: {
    refused: RefusedLog[];
    stored: Stored[];
  } = await stored.json();
  EdgeRuntime.waitUntil(
    pushStored(networkId, uploader, newlyStored).catch((error) =>
      console.warn(`pushing what was stored failed: ${error}`)
    ),
  );
  return Response.json({ refused: [...refused, ...refusedThere] });
});
