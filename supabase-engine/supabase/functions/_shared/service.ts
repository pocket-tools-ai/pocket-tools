// Calls the project's own APIs with the service role key Supabase gives
// every Edge Function, which only these functions hold: it is what lets
// them store where devices cannot.
export function postWithServiceKey(
  path: string,
  body: BodyInit,
  contentType: string,
  signal?: AbortSignal,
): Promise<Response> {
  const key = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;
  return fetch(`${Deno.env.get("SUPABASE_URL")}${path}`, {
    method: "POST",
    headers: {
      apikey: key,
      Authorization: `Bearer ${key}`,
      "Content-Type": contentType,
    },
    body,
    signal,
  });
}
