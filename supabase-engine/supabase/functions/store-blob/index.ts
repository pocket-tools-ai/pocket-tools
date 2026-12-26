// The only way into the relay's bucket of blobs: `POST
// /functions/v1/store-blob/<hash>` with the blob's verified streaming
// encoding as the body keeps it under that name once every chunk of it
// matches the hash (../_shared/verifier.ts). So whatever the bucket holds
// under a name is that blob, and nobody can take a name first with other
// bytes.

import { postWithServiceKey } from "../_shared/service.ts";
import { verifyBlob } from "../_shared/verifier.ts";

const BUCKET = "blobs";
const HASH = /^[0-9a-f]{64}$/;

// A blob of 50 MiB, as tool-store's MAX_BLOB_BYTES, encoded: its size, a
// pair of hashes for every 16 KiB, and the data.
const MAX_BLOB_BYTES = 50 * 1024 * 1024;
const LONGEST_ENCODING = MAX_BLOB_BYTES + 8 +
  (MAX_BLOB_BYTES / (16 * 1024)) * 64;

// Storage answers within milliseconds, or not at all: see
// `uploadBlobToBucket`.
const STORAGE_PATIENCE_MS = 10_000;

// Whether the bucket keeps the blob already. Its first byte is all that
// comes; a HEAD of a missing one would be a bare 400.
async function isBlobInBucket(name: string): Promise<boolean> {
  try {
    const answer = await fetch(
      `${Deno.env.get("SUPABASE_URL")}/storage/v1/object/public/${BUCKET}/${name}`,
      { headers: { Range: "bytes=0-0" } },
    );
    await answer.body?.cancel();
    return answer.ok;
  } catch {
    return false;
  }
}

// Storage refuses a name it keeps before reading the rest of a large body,
// and the gateway then hangs the next request it sends Storage over that
// connection until its own timeout, a minute later. Asking first leaves
// only two first uploads of one blob at once to meet it; then the hung one
// gives up, and the blob is either kept by now or stored over another
// connection.
async function uploadBlobToBucket(
  name: string,
  encoded: Uint8Array,
): Promise<Response> {
  for (let attempt = 1; ; attempt++) {
    try {
      const answer = await postWithServiceKey(
        `/storage/v1/object/${BUCKET}/${name}`,
        encoded,
        "application/octet-stream",
        AbortSignal.timeout(STORAGE_PATIENCE_MS),
      );
      if (answer.ok) return new Response(null, { status: 204 });
      const refusal = await answer.text();
      // Storage answers a name taken with 400 and says 409 inside. Only
      // this function stores, so what is there is this blob already.
      let statusCode;
      try {
        ({ statusCode } = JSON.parse(refusal));
      } catch {
        // Not Storage's own refusal.
      }
      if (statusCode === "409") return new Response(null, { status: 204 });
      if (attempt === 2) return new Response(refusal, { status: 502 });
    } catch (error) {
      if (attempt === 2) {
        return new Response(`Storage did not answer: ${error}`, {
          status: 504,
        });
      }
    }
    if (await isBlobInBucket(name)) return new Response(null, { status: 204 });
  }
}

Deno.serve(async (request) => {
  const name = new URL(request.url).pathname.split("/").pop() ?? "";
  if (request.method !== "POST" || !HASH.test(name)) {
    return new Response("POST a blob's encoding to store-blob/<its hash>", {
      status: 400,
    });
  }
  const length = Number(request.headers.get("content-length"));
  if (!(length <= LONGEST_ENCODING)) {
    return new Response("longer than any blob's encoding", { status: 413 });
  }
  const encoded = new Uint8Array(await request.arrayBuffer());
  if (encoded.length > LONGEST_ENCODING) {
    return new Response("longer than any blob's encoding", { status: 413 });
  }
  if (await isBlobInBucket(name)) {
    return new Response(null, { status: 204 });
  }
  const refusal = verifyBlob(name, encoded);
  if (refusal != null) {
    return Response.json({ refusal }, { status: 422 });
  }
  return uploadBlobToBucket(name, encoded);
});
