export function mutate({ document }, ctx) {
	ctx.createOperation(ctx.topic('documents'), 'remove-document', { document });
}
