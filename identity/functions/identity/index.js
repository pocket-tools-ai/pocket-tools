export function call(_input, ctx) {
	const space = ctx.listTopics().find(({ kind, topicType }) => kind === 'space' && topicType === 'identity');
	const log = space && ctx.allLogsForTopic(space.id).find(({ author, length }) => author === ctx.me() && length > 0);
	if (!log) return { name: '' };
	const [{ payload, blobs }] = ctx.getLog(space.id, log.logId, log.length - 1, log.length);
	return { name: payload.name.trim(), ...(blobs.length > 0 && { avatar: ctx.readBlob(blobs[0]) }) };
}
