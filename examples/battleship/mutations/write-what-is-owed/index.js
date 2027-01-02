export function mutate({ other }, ctx) {
	const { topic } = ctx.query('matches-with', { other });
	for (const { type, payload } of ctx.query('owed-to', { other })) ctx.createOperation(topic, type, payload);
}
