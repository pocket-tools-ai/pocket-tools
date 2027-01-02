export function query(_input, ctx) {
	return ctx.listTopics().filter(({ kind, topicType }) => kind === 'space' && topicType === 'conversations').map(({ id }) => id);
}
