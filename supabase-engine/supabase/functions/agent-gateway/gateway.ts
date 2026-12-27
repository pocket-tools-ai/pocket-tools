import { relayCodingCall } from "./coding.ts";
import { database } from "./database.ts";
import { bringPlanUpToDate, handOverPurchase } from "./plan.ts";
import { Refusal } from "./refusal.ts";
import type { Settings } from "./settings.ts";
import { signedInAccount, signIn } from "./sign-in.ts";
import { beginTalk, settleTalksThatEnded } from "./voice.ts";

// A whole conversation with the files read in it comes in one body.
const MOST_BODY_BYTES = 4 * 1024 * 1024;

async function bodyOf(request: Request): Promise<Record<string, unknown>> {
  if (Number(request.headers.get("content-length")) > MOST_BODY_BYTES) {
    throw new Refusal("too_large");
  }
  const bytes = await request.arrayBuffer();
  if (bytes.byteLength > MOST_BODY_BYTES) throw new Refusal("too_large");
  try {
    const body = JSON.parse(new TextDecoder().decode(bytes));
    if (typeof body === "object" && body !== null) return body;
  } catch {
    // Refused below.
  }
  throw new Refusal("not_json");
}

async function answer(
  settings: Settings,
  request: Request,
  route: string,
): Promise<Response> {
  switch (route) {
    case "GET /health":
      return Response.json({ status: "ok" });
    case "POST /session": {
      const { provider, token } = await bodyOf(request);
      return Response.json({
        session: await signIn(settings, provider, token),
      });
    }
    case "POST /purchases": {
      const account = await signedInAccount(settings, request);
      const { platform, token } = await bodyOf(request);
      await handOverPurchase(settings, account, platform, token);
      return new Response(null, { status: 204 });
    }
    case "GET /credits": {
      const account = await signedInAccount(settings, request);
      await Promise.all([
        bringPlanUpToDate(settings, account),
        settleTalksThatEnded(settings, account, { askedAboutEverySeconds: 5 }),
      ]);
      return Response.json(await database.credits(settings, account));
    }
    case "POST /v1/messages": {
      const account = await signedInAccount(settings, request);
      const [asked] = await Promise.all([
        bodyOf(request),
        bringPlanUpToDate(settings, account),
        settleTalksThatEnded(settings, account, { askedAboutEverySeconds: 60 }),
      ]);
      return await relayCodingCall(settings, account, asked, request.signal);
    }
    case "POST /voice/talk": {
      const account = await signedInAccount(settings, request);
      await bringPlanUpToDate(settings, account);
      return Response.json(await beginTalk(settings, account));
    }
    default:
      throw new Refusal("not_found");
  }
}

export const agentGateway =
  (settings: Settings) => async (request: Request): Promise<Response> => {
    const path = new URL(request.url).pathname.replace(/^\/agent-gateway/, "");
    try {
      return await answer(settings, request, `${request.method} ${path}`);
    } catch (why) {
      if (why instanceof Refusal) return why.response();
      console.error("a request broke:", why);
      return new Refusal("broken").response();
    }
  };
