export function mutate(_input, ctx) {
	const bundle = ctx.myKeyBundle();
	if (ctx.query('bundles')[ctx.me()] !== bundle) ctx.createOperation(ctx.topic('people'), 'introduce', { bundle });
}
