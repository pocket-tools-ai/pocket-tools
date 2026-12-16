// The only way into the relay's `store_operations`: an operation is kept
// once p2panda's own checks, built from crates/relay-verifier into
// verify.wasm (`just build-store-operations`), find it signed by its author
// over the body it comes with, and it is kept where its header says, never
// where the device says. One refused operation and none of the request is
// kept: an honest device sends none.

import { decodeBase64 } from "jsr:@std/encoding@1/base64";
import { encodeHex } from "jsr:@std/encoding@1/hex";

type SentOperation = { header: string; body?: string | null };

type Refusal =
  | { reason: "not-signed" | "no-log" | "not-its-body" }
  | { reason: "not-next"; log: string; seq: number; next: number };

type RefusedOperation = { topic: string; refusal: Refusal };

type Verifier = {
  memory: WebAssembly.Memory;
  allocate(length: number): number;
  free(pointer: number, length: number): void;
  verify(
    header: number,
    headerLength: number,
    hasBody: number,
    body: number,
    bodyLength: number,
    place: number,
  ): number;
};

// In the order of `Refusal` in crates/relay-verifier/src/lib.rs, from 1.
const VERIFIER_REFUSALS = ["not-signed", "no-log", "not-its-body"] as const;

// Raised by `store_operations` in supabase/migrations.
const GAP_SQLSTATE = "EBGAP";

const PLACE_LENGTH = 32 + 32 + 8;
const TOPIC = /^[0-9a-f]{64}$/;

const wasm = await WebAssembly.instantiate(
  await Deno.readFile(new URL("./verify.wasm", import.meta.url)),
);
const verifier = wasm.instance.exports as unknown as Verifier;
const place = verifier.allocate(PLACE_LENGTH);

type Placed = { log: string; seq: number };

function verified(operation: SentOperation): Placed | Refusal {
  const header = decodeBase64(operation.header);
  const body = operation.body == null
    ? new Uint8Array()
    : decodeBase64(operation.body);
  const headerAt = verifier.allocate(header.length);
  const bodyAt = verifier.allocate(body.length);
  // Taken after allocating: growing the memory replaces its buffer.
  let memory = new Uint8Array(verifier.memory.buffer);
  memory.set(header, headerAt);
  memory.set(body, bodyAt);
  const verdict = verifier.verify(
    headerAt,
    header.length,
    operation.body == null ? 0 : 1,
    bodyAt,
    body.length,
    place,
  );
  verifier.free(headerAt, header.length);
  verifier.free(bodyAt, body.length);
  if (verdict !== 0) {
    return { reason: VERIFIER_REFUSALS[verdict - 1] };
  }
  memory = new Uint8Array(verifier.memory.buffer);
  const author = encodeHex(memory.slice(place, place + 32));
  const logId = encodeHex(memory.slice(place + 32, place + 64));
  const seq = new DataView(verifier.memory.buffer).getBigUint64(
    place + 64,
    true,
  );
  return { log: `${author}.${logId}`, seq: Number(seq) };
}

function refused(refused: RefusedOperation[]): Response {
  return Response.json({ refused }, { status: 422 });
}

Deno.serve(async (request) => {
  let operations: Record<string, SentOperation[]>;
  try {
    ({ operations } = await request.json());
  } catch {
    return new Response("not JSON", { status: 400 });
  }

  const placed = [];
  const refusals: RefusedOperation[] = [];
  for (const [topic, ofTopic] of Object.entries(operations ?? {})) {
    if (!TOPIC.test(topic) || !Array.isArray(ofTopic)) {
      return new Response(`not a topic's operations: ${topic}`, {
        status: 400,
      });
    }
    for (const operation of ofTopic) {
      let verdict;
      try {
        verdict = verified(operation);
      } catch {
        return new Response(`not an operation in topic ${topic}`, {
          status: 400,
        });
      }
      if ("reason" in verdict) {
        refusals.push({ topic, refusal: verdict });
      } else {
        // Only the signed bytes are taken from the device; whatever else it
        // says about where they go is not.
        const { header, body } = operation;
        placed.push({ topic, ...verdict, header, body });
      }
    }
  }
  if (refusals.length > 0) {
    return refused(refusals);
  }

  const key = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;
  const stored = await fetch(
    `${Deno.env.get("SUPABASE_URL")}/rest/v1/rpc/store_operations`,
    {
      method: "POST",
      headers: {
        apikey: key,
        Authorization: `Bearer ${key}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ operations: placed }),
    },
  );
  if (stored.ok) {
    return new Response(null, { status: 204 });
  }
  const answer = await stored.text();
  let error;
  try {
    error = JSON.parse(answer);
  } catch {
    return new Response(answer, { status: 502 });
  }
  if (error?.code === GAP_SQLSTATE) {
    const { topic, log, seq, next } = JSON.parse(error.details);
    return refused([{
      topic,
      refusal: { reason: "not-next", log, seq, next },
    }]);
  }
  return new Response(answer, { status: 502 });
});
