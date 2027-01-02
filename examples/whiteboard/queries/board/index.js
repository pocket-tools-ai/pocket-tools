export function query({ board }, ctx) {
	const mine = ctx.allLogsForTopic(ctx.topic('boards')).find(({ author }) => author === ctx.me());
	return { board: ctx.query('all-boards').find(({ hash }) => hash === board) ?? null, countOfMine: mine?.length ?? 0 };
}
