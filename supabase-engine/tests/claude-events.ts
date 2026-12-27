const serverSentEvent = (type: string, data: object) =>
  `event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`;

/** What Claude streams, in the order it streams it. */
export function claudeEvents(
  {
    usage = {},
    words = ["Fet."],
    writes,
    toolCall,
    stopReason = toolCall ? "tool_use" : "end_turn",
    outputTokens = 100,
  }: {
    usage?: object;
    words?: string[];
    /** The pieces of a file it writes, in place of its words. */
    writes?: string[];
    /** In place of its words. */
    toolCall?: { name: string; input: object };
    stopReason?: string;
    outputTokens?: number;
  } = {},
): string[] {
  const [block, deltas] = toolCall
    ? [
      {
        type: "tool_use",
        id: "toolu_scripted",
        name: toolCall.name,
        input: {},
      },
      [{
        type: "input_json_delta",
        partial_json: JSON.stringify(toolCall.input),
      }],
    ]
    : [
      { type: "text", text: "" },
      (writes ?? words).map((piece) =>
        writes
          ? { type: "input_json_delta", partial_json: piece }
          : { type: "text_delta", text: piece }
      ),
    ];
  return [
    serverSentEvent("message_start", {
      message: {
        id: "msg_scripted",
        type: "message",
        role: "assistant",
        content: [],
        stop_reason: null,
        usage: { input_tokens: 1000, output_tokens: 1, ...usage },
      },
    }),
    serverSentEvent("content_block_start", { index: 0, content_block: block }),
    ...deltas.map((delta) =>
      serverSentEvent("content_block_delta", { index: 0, delta })
    ),
    serverSentEvent("content_block_stop", { index: 0 }),
    serverSentEvent("message_delta", {
      delta: { stop_reason: stopReason },
      usage: { output_tokens: outputTokens, ...usage },
    }),
    serverSentEvent("message_stop", {}),
  ];
}
