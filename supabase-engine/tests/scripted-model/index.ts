// Claude and ElevenLabs as the agent gateway reaches them in the end-to-end
// tests, which run it in their own local Supabase (`just supabase _e2e-env`).
// Each test answers its own apps' coding calls: their system prompt names the
// test's script, and the test takes the calls made under it from here and says
// what Claude answers. Tests run side by side, and one may run while another
// worktree's does.

import { claudeEvents } from "../claude-events.ts";

/** What the test says Claude answers. */
type Reply = { text: string } | {
  toolCall: { name: string; input: object };
};

interface Call {
  id: string;
  asked: string;
  answer(reply: Reply | undefined): void;
}

// An e2e build of the app adds it to the editor's instructions.
const SCRIPT_NAMED = /Script: ([\w-]+)/;
const LONGEST_WAIT_FOR_A_CALL_MS = 20_000;
// Nothing is charged, so the credits everybody shares stay what the gateway
// gives each week, whatever runs beside.
const NO_USAGE = { input_tokens: 0, output_tokens: 0 };

class Script {
  private untaken: Call[] = [];
  private takers: ((call: Call) => void)[] = [];

  add(call: Call) {
    const taker = this.takers.shift();
    if (taker) taker(call);
    else this.untaken.push(call);
  }

  /** Undefined if none comes before the test asks again. */
  next(signal: AbortSignal): Promise<Call | undefined> {
    const untaken = this.untaken.shift();
    if (untaken) return Promise.resolve(untaken);
    return new Promise((resolve) => {
      const take = (call: Call) => {
        clearTimeout(timer);
        resolve(call);
      };
      const giveUp = () => {
        this.takers = this.takers.filter((taker) => taker !== take);
        clearTimeout(timer);
        resolve(undefined);
      };
      const timer = setTimeout(giveUp, LONGEST_WAIT_FOR_A_CALL_MS);
      signal.addEventListener("abort", giveUp);
      this.takers.push(take);
    });
  }
}

const scripts = new Map<string, Script>();
const callsAwaitingAnswer = new Map<string, Call>();

function scriptNamed(name: string): Script {
  let script = scripts.get(name);
  if (!script) {
    script = new Script();
    scripts.set(name, script);
  }
  return script;
}

const claudeRefuses = (message: string) =>
  Response.json({
    type: "error",
    error: { type: "invalid_request_error", message },
  }, { status: 400 });

async function codingCall(request: Request): Promise<Response> {
  const asked = await request.text();
  const script = SCRIPT_NAMED.exec(asked)?.[1];
  if (!script) return claudeRefuses("the system prompt names no script");
  const reply = await new Promise<Reply | undefined>((answer) => {
    const call = { id: crypto.randomUUID(), asked, answer };
    callsAwaitingAnswer.set(call.id, call);
    request.signal.addEventListener("abort", () => {
      callsAwaitingAnswer.delete(call.id);
      answer(undefined);
    });
    scriptNamed(script).add(call);
  });
  if (!reply) return new Response(null, { status: 499 });
  const events = "text" in reply
    ? claudeEvents({ words: [reply.text], usage: NO_USAGE, outputTokens: 0 })
    : claudeEvents({
      toolCall: reply.toolCall,
      usage: NO_USAGE,
      outputTokens: 0,
    });
  return new Response(events.join(""), {
    headers: { "content-type": "text/event-stream" },
  });
}

async function nextCall(request: Request, script: string): Promise<Response> {
  const call = await scriptNamed(script).next(request.signal);
  if (!call) return new Response(null, { status: 204 });
  return Response.json({ id: call.id, asked: call.asked });
}

async function answerCall(request: Request, id: string): Promise<Response> {
  const call = callsAwaitingAnswer.get(id);
  if (!call) return new Response("no such call", { status: 404 });
  callsAwaitingAnswer.delete(id);
  call.answer(await request.json() as Reply);
  return new Response(null, { status: 204 });
}

function signedTalkUrl(): Response {
  const talk = crypto.randomUUID();
  return Response.json({
    signed_url: `wss://scripted-model/talk?conversation_id=${talk}`,
  });
}

const talkThatCostNothing = () =>
  Response.json({ status: "done", metadata: { cost_fiat: 0 } });

Deno.serve((request) => {
  const { pathname } = new URL(request.url);
  const route = `${request.method} ${pathname}`;
  if (route === "GET /health") return new Response("ok");
  if (route === "POST /v1/messages") return codingCall(request);
  if (route === "GET /v1/convai/conversation/get-signed-url") {
    return signedTalkUrl();
  }
  if (route.startsWith("GET /v1/convai/conversations/")) {
    return talkThatCostNothing();
  }
  const takingCalls = route.match(/^GET \/scripts\/([\w-]+)\/calls$/);
  if (takingCalls) return nextCall(request, takingCalls[1]);
  const answering = route.match(/^POST \/calls\/([\w-]+)$/);
  if (answering) return answerCall(request, answering[1]);
  return new Response("not found", { status: 404 });
});
