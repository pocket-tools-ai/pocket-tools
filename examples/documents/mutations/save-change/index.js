export function mutate({ document, update }, ctx) {
	ctx.createOperation(ctx.topic('document', document), 'change', { update });
}
