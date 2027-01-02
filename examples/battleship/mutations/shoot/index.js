export function mutate({ other, cell }, ctx) {
	const { topic, matches } = ctx.query('matches-with', { other });
	const now = matches.at(-1);
	const canShoot = now && !now.isOver && now.isJoined && now.next === ctx.me() && now.last.type !== 'shoot';
	if (canShoot) ctx.createOperation(topic, 'shoot', { after: now.last.hash, cell });
}
