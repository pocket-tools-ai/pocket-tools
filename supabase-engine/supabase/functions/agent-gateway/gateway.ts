import { relayCodingCall } from "./coding.ts";
import { database } from "./database.ts";
import { refreshPlan, verifyAndSavePurchase } from "./plan.ts";
import { Refusal } from "./refusal.ts";
import type { Settings } from "./settings.ts";
import { authenticateAccount, signIn } from "./sign-in.ts";
import { chargeFinishedTalks, startTalk } from "./voice.ts";

// A whole conversation with the files read in it comes in one body.
const MAX_BODY_BYTES = 4 * 1024 * 1024;

async function readJsonBody(
  request: Request,
): Promise<Record<string, unknown>> {
  if (Number(request.headers.get("content-length")) > MAX_BODY_BYTES) {
    throw new Refusal("too_large");
  }
  const bytes = await request.arrayBuffer();
  if (bytes.byteLength > MAX_BODY_BYTES) throw new Refusal("too_large");
  try {
    const body = JSON.parse(new TextDecoder().decode(bytes));
    if (typeof body === "object" && body !== null) return body;
  } catch {
    // Refused below.
  }
  throw new Refusal("not_json");
}

async function handleRoute(
  settings: Settings,
  request: Request,
  route: string,
): Promise<Response> {
  if (settings.isFree && ["POST /session", "POST /purchases"].includes(route)) {
    throw new Refusal("charges_nobody");
  }
  switch (route) {
    case "GET /health":
      return Response.json({ status: "ok" });
    case "POST /session": {
      const { provider, token } = await readJsonBody(request);
      return Response.json({
        session: await signIn(settings, provider, token),
      });
    }
    case "POST /purchases": {
      const account = await authenticateAccount(settings, request);
      const { platform, token } = await readJsonBody(request);
      await verifyAndSavePurchase(settings, account, platform, token);
      return new Response(null, { status: 204 });
    }
    case "GET /credits": {
      const account = await authenticateAccount(settings, request);
      await Promise.all([
        refreshPlan(settings, account),
        chargeFinishedTalks(settings, account, { secondsBetweenChecks: 5 }),
      ]);
      return Response.json(await database.creditsThisWeek(settings, account));
    }
    case "POST /v1/messages": {
      const account = await authenticateAccount(settings, request);
      const [asked] = await Promise.all([
        readJsonBody(request),
        refreshPlan(settings, account),
        chargeFinishedTalks(settings, account, { secondsBetweenChecks: 60 }),
      ]);
      return await relayCodingCall(settings, account, asked, request.signal);
    }
    case "POST /voice/talk": {
      const account = await authenticateAccount(settings, request);
      await refreshPlan(settings, account);
      return Response.json(await startTalk(settings, account));
    }
    default:
      throw new Refusal("not_found");
  }
}

export const agentGateway =
  (settings: Settings) => async (request: Request): Promise<Response> => {
    const path = new URL(request.url).pathname.replace(/^\/agent-gateway/, "");
    try {
      return await handleRoute(settings, request, `${request.method} ${path}`);
    } catch (error) {
      if (error instanceof Refusal) return error.response();
      console.error("a request broke:", error);
      return new Refusal("broken").response();
    }
  };
