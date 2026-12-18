// Whether a request comes from a device signed in with its p2panda key: the
// session Supabase Auth gave it for Sign in with Solana, checked by Auth
// itself. The functions keep `verify_jwt` off, since devices call them with
// the project's publishable key, so they check the session here.

export async function signedIn(request: Request): Promise<boolean> {
  const authorization = request.headers.get("Authorization");
  if (!authorization?.startsWith("Bearer ")) return false;
  const key = Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!;
  const user = await fetch(`${Deno.env.get("SUPABASE_URL")}/auth/v1/user`, {
    headers: { apikey: key, Authorization: authorization },
  });
  if (!user.ok) {
    await user.body?.cancel();
    return false;
  }
  const { identities } = await user.json();
  return Array.isArray(identities) &&
    identities.some((identity: { provider?: string }) =>
      identity.provider === "web3"
    );
}
