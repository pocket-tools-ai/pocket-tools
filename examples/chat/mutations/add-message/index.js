export function mutate({ conversation, text }, ctx) {
	const { isIn, shown } = ctx.query('newest-of', { conversation, count: 30 });
	if (!isIn) return { added: 0 };
	// Naming the last one seen keeps it after that, whatever the clocks say.
	ctx.createOperation(conversation, 'send', { text: text.trim(), ...(shown.length > 0 && { after: shown.at(-1).hash }) });
	return { added: 1 };
}
