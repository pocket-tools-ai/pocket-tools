import { type CodingUsage, NO_USAGE } from "./prices.ts";

export const ESTIMATED_BYTES_PER_TOKEN = 4;

const DELTA = 'data: {"type":"content_block_delta"';
const STARTS_OF_WRITTEN_DELTAS = [
  '"delta":{"type":"text_delta","text":"',
  '"delta":{"type":"input_json_delta","partial_json":"',
  '"delta":{"type":"thinking_delta","thinking":"',
];
const ESCAPED_CHARACTER = /\\./g;

type Event = {
  type: string;
  message?: { usage?: ReportedUsage; input_transformations?: unknown[] };
  usage?: ReportedUsage;
  input_transformations?: unknown[];
  delta?: { stop_reason?: string };
  content_block?: { type: string; name?: string };
};

type ReportedUsage = Partial<Record<keyof CodingUsage, number | null>> & {
  cache_creation?: { ephemeral_1h_input_tokens?: number } | null;
  server_tool_use?: { web_search_requests?: number } | null;
};

/** What a coding call used, read from its events as they go by. An Edge
 * Function may compute for only 2 seconds in all, so the many small events the
 * words come in are measured, not parsed. */
export class StreamedUsage {
  ended = false;
  stopReason?: string;
  toolsCalled: string[] = [];
  droppedThinking: unknown[] = [];
  private usage?: CodingUsage;
  private writtenLength = 0;
  private unendedLine = "";
  private decoder = new TextDecoder();

  read(bytes: Uint8Array) {
    const lines = (this.unendedLine +
      this.decoder.decode(bytes, { stream: true })).split("\n");
    this.unendedLine = lines.pop()!;
    for (const line of lines) {
      if (line.startsWith(DELTA)) this.measureDelta(line);
      else if (line.startsWith("data:")) this.readEvent(line.slice(5));
    }
  }

  /** Undefined if it never said even what it read. */
  usageSoFar(): CodingUsage | undefined {
    if (!this.usage || this.ended) return this.usage;
    // Cut off before it said all it wrote: estimated from what came.
    const written = Math.ceil(this.writtenLength / ESTIMATED_BYTES_PER_TOKEN);
    return {
      ...this.usage,
      output_tokens: Math.max(this.usage.output_tokens, written),
    };
  }

  private measureDelta(line: string) {
    const delta = line.indexOf('"delta":');
    const start = STARTS_OF_WRITTEN_DELTAS.find((start) =>
      line.startsWith(start, delta)
    );
    if (delta < 0 || !start) return;
    const written = line.slice(delta + start.length, line.lastIndexOf('"'));
    const escapes = written.match(ESCAPED_CHARACTER)?.length ?? 0;
    this.writtenLength += written.length - escapes;
  }

  private readEvent(data: string) {
    let event: Event;
    try {
      event = JSON.parse(data);
    } catch {
      return;
    }
    switch (event.type) {
      case "message_start":
        this.usage = { ...NO_USAGE };
        this.updateUsage(event.message?.usage);
        this.noteDroppedThinking(event.message?.input_transformations);
        break;
      // Its counts are the call's so far, not what was added.
      case "message_delta":
        this.updateUsage(event.usage);
        this.stopReason = event.delta?.stop_reason ?? this.stopReason;
        this.noteDroppedThinking(event.input_transformations);
        break;
      case "content_block_start":
        if (event.content_block?.name) {
          this.toolsCalled.push(event.content_block.name);
        }
        break;
      case "message_stop":
        this.ended = true;
    }
  }

  private updateUsage(reported?: ReportedUsage) {
    if (!this.usage || !reported) return;
    for (
      const kind of [
        "input_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
        "output_tokens",
      ] as const
    ) this.usage[kind] = reported[kind] ?? this.usage[kind];
    this.usage.one_hour_cache_creation_input_tokens =
      reported.cache_creation?.ephemeral_1h_input_tokens ??
        this.usage.one_hour_cache_creation_input_tokens;
    this.usage.web_searches = reported.server_tool_use?.web_search_requests ??
      this.usage.web_searches;
  }

  // Both kinds of event may say it: the first that does counts.
  private noteDroppedThinking(transformations?: unknown[]) {
    if (!this.droppedThinking.length && transformations) {
      this.droppedThinking = transformations;
    }
  }
}
