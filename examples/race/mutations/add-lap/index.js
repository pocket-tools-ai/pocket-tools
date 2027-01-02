export function mutate(lap, ctx) {
	ctx.createOperation(ctx.topic('laps'), 'add-lap', lap);
}
