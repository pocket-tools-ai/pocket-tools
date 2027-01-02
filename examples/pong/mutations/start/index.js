export function mutate({ other }, ctx) {
	const { topic, matches } = ctx.query('matches-with', { other });
	const now = matches.at(-1);
	if (!now || now.over) ctx.createOperation(topic, 'start', now ? { after: now.last.hash } : {});
}
