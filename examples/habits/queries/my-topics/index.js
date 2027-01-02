export function query(_input, ctx) {
	const mine = ctx.listTopics().filter(({ kind, topicType }) => kind === 'space' && topicType === 'habits');
	return mine.map(({ id }) => id).sort();
}
