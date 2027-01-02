export function mutate(payment, ctx) {
	ctx.createOperation(ctx.topic('expenses'), 'add-payment', payment);
}
