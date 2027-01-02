export function query({ document, log, from, to }, ctx) {
	const saved = ctx.getLog(ctx.topic('document', document), log, from, to);
	return saved.map(({ type, payload, blobs }) => ({ ...(type === 'change' && { update: payload.update }), ...(blobs[0] && { snapshot: blobs[0] }) }));
}
