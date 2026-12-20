// p2panda's checks and iroh-blobs' encoding, built from
// supabase-engine/crates/relay-verifier into verify.wasm (`just supabase
// build-store-operations`), as the Edge Functions call them. The C ABI is in
// supabase-engine/crates/relay-verifier/src/wasm.rs.

import { decodeHex, encodeHex } from "jsr:@std/encoding@1/hex";

type Exports = {
  memory: WebAssembly.Memory;
  allocate(length: number): number;
  free(pointer: number, length: number): void;
  verify(
    topic: number,
    header: number,
    headerLength: number,
    hasBody: number,
    body: number,
    bodyLength: number,
    out: number,
  ): number;
  verify_blob(hash: number, encoded: number, encodedLength: number): number;
};

const wasm = await WebAssembly.instantiate(
  await Deno.readFile(new URL("./verify.wasm", import.meta.url)),
);
const exports = wasm.instance.exports as unknown as Exports;

const VERIFIED_LENGTH = 32 + 32 + 8 + 32 + 1 + 32;
const out = exports.allocate(VERIFIED_LENGTH);

export type Place = { log: string; seq: number };

export type Verified = Place & { hash: string; backlink: string | null };

export type Verdict =
  | { verified: Verified }
  // Nothing says which log it would go to.
  | { unplaced: "not-a-header" | "no-log" }
  | { refused: "not-signed" | "not-its-body" | "not-of-topic"; place: Place };

// In the order of the codes `verify` gives, from 3.
const REFUSALS = ["not-signed", "not-its-body", "not-of-topic"] as const;

// Copies each into memory `allocate` gave, and frees it after `use`.
function withCopies<T>(
  copies: Uint8Array[],
  use: (pointers: number[]) => T,
): T {
  const pointers = copies.map((bytes) => exports.allocate(bytes.length));
  // Taken after allocating: growing the memory replaces its buffer.
  const memory = new Uint8Array(exports.memory.buffer);
  copies.forEach((bytes, i) => memory.set(bytes, pointers[i]));
  try {
    return use(pointers);
  } finally {
    copies.forEach((bytes, i) => exports.free(pointers[i], bytes.length));
  }
}

function readPlace(memory: Uint8Array): Place {
  const author = encodeHex(memory.slice(out, out + 32));
  const logId = encodeHex(memory.slice(out + 32, out + 64));
  const seq = new DataView(memory.buffer).getBigUint64(out + 64, true);
  return { log: `${author}.${logId}`, seq: Number(seq) };
}

export function verify(
  topic: string,
  header: Uint8Array,
  body: Uint8Array | null,
): Verdict {
  const code = withCopies(
    [decodeHex(topic), header, body ?? new Uint8Array()],
    ([topicAt, headerAt, bodyAt]) =>
      exports.verify(
        topicAt,
        headerAt,
        header.length,
        body == null ? 0 : 1,
        bodyAt,
        body?.length ?? 0,
        out,
      ),
  );
  if (code === 1) return { unplaced: "not-a-header" };
  if (code === 2) return { unplaced: "no-log" };
  const memory = new Uint8Array(exports.memory.buffer);
  const place = readPlace(memory);
  if (code !== 0) return { refused: REFUSALS[code - 3], place };
  const hash = encodeHex(memory.slice(out + 72, out + 104));
  const backlink = memory[out + 104] === 1
    ? encodeHex(memory.slice(out + 105, out + 137))
    : null;
  return { verified: { ...place, hash, backlink } };
}

export type BlobRefusal = "no-size" | "not-its-hash" | "longer-than-its-size";

// In the order of the codes `verify_blob` gives, from 1.
const BLOB_REFUSALS = [
  "no-size",
  "not-its-hash",
  "longer-than-its-size",
] as const;

export function verifyBlob(
  hash: string,
  encoded: Uint8Array,
): BlobRefusal | null {
  const code = withCopies(
    [decodeHex(hash), encoded],
    ([hashAt, encodedAt]) =>
      exports.verify_blob(hashAt, encodedAt, encoded.length),
  );
  return code === 0 ? null : BLOB_REFUSALS[code - 1];
}
