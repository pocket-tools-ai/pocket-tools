// The only way into the relay's bucket of blobs: `POST
// /functions/v1/store-blob/<hash>` with the blob's verified streaming
// encoding as the body keeps it under that name once every chunk of it
// matches the hash (../_shared/verifier.ts). So whatever the bucket holds
// under a name is that blob, and nobody can take a name first with other
// bytes.

import { verifyBlob } from "../_shared/verifier.ts";

const BUCKET = "blobs";
const HASH = /^[0-9a-f]{64}$/;

// A blob of 16 MiB, as tool-store's MAX_BLOB_BYTES, encoded: its size, a
// pair of hashes for every 16 KiB, and the data.
const MAX_BLOB_BYTES = 16 * 1024 * 1024;
const LONGEST_ENCODING = MAX_BLOB_BYTES + 8 + (MAX_BLOB_BYTES / (16 * 1024)) * 64;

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
  const refusal = verifyBlob(name, encoded);
  if (refusal != null) {
    return Response.json({ refusal }, { status: 422 });
  }

  const key = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;
  const stored = await fetch(
    `${Deno.env.get("SUPABASE_URL")}/storage/v1/object/${BUCKET}/${name}`,
    {
      method: "POST",
      headers: {
        apikey: key,
        Authorization: `Bearer ${key}`,
        "Content-Type": "application/octet-stream",
      },
      body: encoded,
    },
  );
  if (stored.ok) {
    return new Response(null, { status: 204 });
  }
  const answer = await stored.text();
  // Storage answers a name taken with 400 and says 409 inside. Only this
  // function stores, so what is there is this blob already.
  let statusCode;
  try {
    ({ statusCode } = JSON.parse(answer));
  } catch {
    // Not Storage's own refusal.
  }
  if (statusCode === "409") {
    return new Response(null, { status: 204 });
  }
  return new Response(answer, { status: 502 });
});
