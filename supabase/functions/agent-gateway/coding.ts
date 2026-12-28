import { concat } from "jsr:@std/bytes@1/concat";
import { database } from "./database.ts";
import {
  CODING_MODEL,
  CREDITS_PER_OUTPUT_TOKEN,
  creditsForUsage,
  NO_USAGE,
} from "./prices.ts";
import { Refusal } from "./refusal.ts";
import type { Settings } from "./settings.ts";
import { ESTIMATED_BYTES_PER_TOKEN, StreamedUsage } from "./streamed-usage.ts";

// The Supabase edge runtime's: keeps the function alive until it settles.
declare const EdgeRuntime:
  | { waitUntil(promise: Promise<unknown>): void }
  | undefined;

// The rest of a call is the gateway's to say, or nobody's.
const FIELDS_FROM_PHONE = ["system", "messages", "tools", "tool_choice"];
const ANTHROPIC_VERSION = "2023-06-01";
// Lets a call say what to do with a thinking block whose conversation changed
// since.
const THINKING_BINDING_BETA = "thinking-binding-controls-2026-08-01";
// A new tool is often one answer of over 20,000, and the phone loses all that
// was in one cut off. About 150 seconds of writing: Supabase ends a function
// after 400 at most, whatever it is doing, and one may already be some way in.
export const MAX_OUTPUT_TOKENS = 32_000;
const MIN_OUTPUT_TOKENS = 1_000;
// The default thinks long before every tool call, and a request makes dozens.
const EFFORT = "medium";
// Supabase answers for a function that has not after 150 seconds.
const FIRST_ANSWER_TIMEOUT_MS = 140_000;
// The provider pings while it thinks: this much silence means it broke off.
const SILENT_STREAM_TIMEOUT_MS = 120_000;
const BATCH_MS = 1_000;
const FINAL_COST_ATTEMPTS = 3;

// Each search costs on top of the tokens, and its results are read as input.
const MAX_WEB_SEARCHES = 3;
const MAX_PAGES_READ = 3;
const MAX_TOKENS_PER_PAGE = 10_000;
const ESTIMATED_TOKENS_PER_SEARCH = 8_000;

type Json = Record<string, unknown>;

const isObject = (value: unknown): value is Json =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Of the tools the provider runs itself, which it bills for, only web search
 * and fetch are let through. In their basic versions: the newer ones bring code
 * execution, which the model reached for unasked and which cannot see the tool
 * being edited. */
function restrictedTool(tool: unknown): Json {
  if (!isObject(tool)) throw new Refusal("tools_the_provider_runs");
  const { type, name, cache_control } = tool;
  if ((type === undefined || type === "custom") && tool.input_schema) {
    return tool;
  }
  const cached = cache_control ? { cache_control } : {};
  if (name === "web_search" && String(type).startsWith("web_search_")) {
    return {
      type: "web_search_20250305",
      name,
      max_uses: MAX_WEB_SEARCHES,
      ...cached,
    };
  }
  if (name === "web_fetch" && String(type).startsWith("web_fetch_")) {
    return {
      type: "web_fetch_20250910",
      name,
      max_uses: MAX_PAGES_READ,
      max_content_tokens: MAX_TOKENS_PER_PAGE,
      ...cached,
    };
  }
  throw new Refusal("tools_the_provider_runs");
}

const TEXT_BLOCKS = [
  "text",
  "thinking",
  "redacted_thinking",
  "tool_use",
  "tool_result",
  "server_tool_use",
  "web_search_tool_result",
  "web_fetch_tool_result",
];

const PDF_LEFT_OUT = {
  type: "text",
  media_type: "text/plain",
  data: "(A PDF, read when it was fetched and left out since.)",
};

/** What a call reads is guessed from its size, which says nothing of what an
 * image or a PDF costs, above all one given by its address. */
function textOnlyBlock(block: unknown): unknown {
  if (!isObject(block) || !TEXT_BLOCKS.includes(String(block.type))) {
    throw new Refusal("only_text");
  }
  const { type, content } = block;
  if (type === "tool_result" && Array.isArray(content)) {
    if (!content.every((part) => isObject(part) && part.type === "text")) {
      throw new Refusal("only_text");
    }
  }
  if (type !== "web_fetch_tool_result") return block;
  const page = isObject(content) ? content.content : undefined;
  if (!isObject(content) || !isObject(page)) return block;
  const source = isObject(page.source) ? page.source : {};
  if (source.type === "text") return block;
  if (source.type !== "base64") throw new Refusal("only_text");
  return {
    ...block,
    content: { ...content, content: { ...page, source: PDF_LEFT_OUT } },
  };
}

function textOnlyMessages(messages: unknown): unknown[] {
  if (!Array.isArray(messages)) throw new Refusal("not_json");
  return messages.map((message) =>
    isObject(message) && Array.isArray(message.content)
      ? { ...message, content: message.content.map(textOnlyBlock) }
      : message
  );
}

function modelRequestFrom(asked: Json): Json {
  const call: Json = {
    model: CODING_MODEL,
    stream: true,
    // A thinking block whose conversation the phone has since shortened is
    // dropped, instead of the whole call being refused.
    thinking: {
      type: "adaptive",
      block_binding: { prefix_mismatch_behavior: "drop_block" },
    },
    output_config: { effort: EFFORT },
    cache_control: { type: "ephemeral" },
  };
  for (const field of FIELDS_FROM_PHONE) {
    if (asked[field] !== undefined) call[field] = asked[field];
  }
  call.messages = textOnlyMessages(asked.messages);
  if (call.tools !== undefined) {
    if (!Array.isArray(call.tools)) {
      throw new Refusal("tools_the_provider_runs");
    }
    call.tools = call.tools.map(restrictedTool);
  }
  return call;
}

const estimatedTokensOf = (call: Json) =>
  new TextEncoder().encode(JSON.stringify(call)).length /
  ESTIMATED_BYTES_PER_TOKEN;

/** Priced as written to the cache, the dearest way to read. */
const creditsToRead = (tokens: number, searches = 0) =>
  creditsForUsage({
    ...NO_USAGE,
    cache_creation_input_tokens: tokens,
    web_searches: searches,
  });

/** With all the searches and pages it may ask for. */
function maxInputCredits(call: Json): number {
  const offers = (name: string) =>
    Array.isArray(call.tools) &&
    call.tools.some((tool) => tool.name === name && !tool.input_schema);
  const searches = offers("web_search") ? MAX_WEB_SEARCHES : 0;
  const pages = offers("web_fetch") ? MAX_PAGES_READ : 0;
  const tokens = estimatedTokensOf(call) +
    searches * ESTIMATED_TOKENS_PER_SEARCH + pages * MAX_TOKENS_PER_PAGE;
  return creditsToRead(tokens, searches);
}

async function setFinalCostWithRetries(charge: string, credits: number) {
  for (let attempt = 1;; attempt++) {
    try {
      return await database.setFinalCost(charge, credits);
    } catch (error) {
      if (attempt === FINAL_COST_ATTEMPTS) {
        // It stays charged the most it could cost.
        return console.warn("a call was not settled:", String(error));
      }
      await new Promise((resolve) => setTimeout(resolve, 250 * attempt));
    }
  }
}

class CodingCallInProgress {
  static readonly all = new Set<CodingCallInProgress>();
  readonly streamed = new StreamedUsage();
  private readonly beganAt = performance.now();
  private isFinished = false;

  constructor(private readonly charge: string) {
    CodingCallInProgress.all.add(this);
  }

  /** One that said nothing of what it read stays charged the most it could. */
  async chargeUsageSoFar() {
    const used = this.streamed.usageSoFar();
    if (used) await setFinalCostWithRetries(this.charge, creditsForUsage(used));
  }

  async finish() {
    if (this.isFinished) return;
    this.isFinished = true;
    CodingCallInProgress.all.delete(this);
    await this.chargeUsageSoFar();
    const { ended, stopReason, toolsCalled, droppedThinking } = this.streamed;
    if (droppedThinking.length) {
      console.warn("earlier thinking was left out:", droppedThinking);
    }
    console.info(
      "a coding call ended:",
      JSON.stringify({
        took_ms: Math.round(performance.now() - this.beganAt),
        ended,
        stop_reason: stopReason,
        called: toolsCalled,
        ...this.streamed.usageSoFar(),
      }),
    );
  }
}

// Supabase warns some seconds before it ends a function: what was used until
// then is charged, in case nothing after it is.
addEventListener("beforeunload", () => {
  for (const call of CodingCallInProgress.all) {
    const settling = call.chargeUsageSoFar();
    if (typeof EdgeRuntime !== "undefined") EdgeRuntime.waitUntil(settling);
  }
});

/** Events that come close together go out as one, and share one timer: each
 * write and each timer costs computing, of which a function has 2 seconds.
 *
 * A phone that hangs up hangs up on the provider too, which stops writing. */
function relayEvents(
  events: ReadableStream<Uint8Array>,
  call: CodingCallInProgress,
  connection: AbortController,
): ReadableStream<Uint8Array> {
  const reader = events.getReader();
  let phoneHungUp = false;
  let unsent: Uint8Array[] = [];
  let sending = Promise.resolve();
  let timer: ReturnType<typeof setTimeout> | undefined;

  const hangUp = () => {
    clearTimeout(timer);
    connection.abort();
    reader.cancel().catch(() => {});
  };
  const hangUpIfSilent = () => {
    timer = setTimeout(() => {
      console.warn("a coding call went silent");
      hangUp();
    }, SILENT_STREAM_TIMEOUT_MS);
  };

  async function relay(phone: ReadableStreamDefaultController<Uint8Array>) {
    const send = async () => {
      const bytes = concat(unsent);
      unsent = [];
      call.streamed.read(bytes);
      // Before the end goes out: whoever reads an answer to its end then asks
      // what is left.
      if (call.streamed.ended) await call.finish();
      if (bytes.length && !phoneHungUp) phone.enqueue(bytes);
    };
    hangUpIfSilent();
    try {
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        unsent.push(value);
        if (unsent.length > 1) continue;
        clearTimeout(timer);
        timer = setTimeout(() => {
          hangUpIfSilent();
          sending = send();
        }, BATCH_MS);
      }
    } catch (error) {
      if (!phoneHungUp) console.warn("a coding call broke off:", String(error));
    }
    clearTimeout(timer);
    await sending;
    await send();
    await call.finish();
    // One that broke off goes without its last event, which tells the phone it
    // was cut off.
    if (!phoneHungUp) phone.close();
    hangUp();
  }

  return new ReadableStream({
    start(phone) {
      relay(phone).catch((error) => {
        hangUp();
        if (!phoneHungUp) phone.error(error);
      });
    },
    async cancel() {
      phoneHungUp = true;
      call.streamed.read(concat(unsent));
      unsent = [];
      hangUp();
      const ending = call.finish();
      if (typeof EdgeRuntime !== "undefined") EdgeRuntime.waitUntil(ending);
      await ending;
    },
  });
}

// Deno says it in words only. Nothing was sent, so nothing can be billed.
const neverConnected = (error: unknown) =>
  error instanceof TypeError && error.message.includes("(Connect)");

export async function relayCodingCall(
  settings: Settings,
  account: string,
  asked: unknown,
  phone: AbortSignal,
): Promise<Response> {
  if (!settings.anthropic) throw new Refusal("coding_model_not_set_up");
  if (!isObject(asked)) throw new Refusal("not_json");
  const call = modelRequestFrom(asked);
  const askedTokens = Number(asked.max_tokens) || MAX_OUTPUT_TOKENS;
  const charged = await database.chargeMostACallMayCost(settings, account, {
    readingCredits: maxInputCredits(call),
    creditsPerToken: CREDITS_PER_OUTPUT_TOKEN,
    mostTokens: Math.min(Math.floor(askedTokens), MAX_OUTPUT_TOKENS),
    fewestTokens: Math.min(MIN_OUTPUT_TOKENS, Math.floor(askedTokens)),
  });
  if ("refused" in charged) {
    throw new Refusal(
      charged.refused === "unpaid" ? "unpaid" : "too_few_credits",
    );
  }

  if (phone.aborted) {
    await setFinalCostWithRetries(charged.charge, 0);
    throw new Refusal("coding_model_unreachable");
  }

  const hangUp = new AbortController();
  const timer = setTimeout(() => hangUp.abort(), FIRST_ANSWER_TIMEOUT_MS);
  const hangUpToo = () => hangUp.abort();
  phone.addEventListener("abort", hangUpToo);
  let answer: Response;
  try {
    answer = await fetch(`${settings.anthropic.apiUrl}/v1/messages`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-api-key": settings.anthropic.apiKey,
        "anthropic-version": ANTHROPIC_VERSION,
        "anthropic-beta": THINKING_BINDING_BETA,
      },
      body: JSON.stringify({ ...call, max_tokens: charged.tokens }),
      signal: hangUp.signal,
    });
  } catch (error) {
    if (neverConnected(error)) {
      await setFinalCostWithRetries(charged.charge, 0);
    } else if (phone.aborted) {
      // It may have read it all by then, and bill for it.
      await setFinalCostWithRetries(
        charged.charge,
        creditsToRead(estimatedTokensOf(call)),
      );
    }
    // Otherwise it may have read, written and billed without the answer coming
    // back, so it stays charged the most it could cost.
    console.warn("the coding model did not answer:", String(error));
    throw new Refusal("coding_model_unreachable");
  } finally {
    clearTimeout(timer);
    phone.removeEventListener("abort", hangUpToo);
  }
  if (!answer.ok || !answer.body) {
    // The provider bills for no call it refuses.
    await setFinalCostWithRetries(charged.charge, 0);
    const responseText = await answer.text();
    console.warn(
      `the coding model refused a call: ${answer.status} ${responseText}`,
    );
    // From here these would tell the phone it is signed out, or has no plan.
    if ([401, 402, 403].includes(answer.status)) {
      throw new Refusal("coding_model_refuses_the_gateway");
    }
    return new Response(responseText, {
      status: answer.status,
      headers: { "content-type": "application/json" },
    });
  }
  return new Response(
    relayEvents(answer.body, new CodingCallInProgress(charged.charge), hangUp),
    {
      headers: {
        "content-type": "text/event-stream",
        "cache-control": "no-cache",
      },
    },
  );
}
