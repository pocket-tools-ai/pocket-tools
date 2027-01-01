export function query(_input, ctx) {
	const space = ctx.listTopics().find(({ kind, topicType }) => kind === 'space' && topicType === 'identity');
	const log = space && ctx.allLogsForTopic(space.id).find(({ author, length }) => author === ctx.me() && length > 0);
	if (!log) return { name: '' };
	const [{ payload, blobs }] = ctx.getLog(space.id, log.logId, log.length - 1, log.length);
	const avatar = blobs.length > 0 ? readBlobIfHere(ctx, blobs[0]) : null;
	return { name: payload.name.trim(), ...(avatar && { avatar }) };
}

// The picture can't be read until the device is in the space again, which can
// take too long: the name is still to be told.
function readBlobIfHere(ctx, hash) {
	try {
		return ctx.readBlob(hash);
	} catch {
		return null;
	}
}
