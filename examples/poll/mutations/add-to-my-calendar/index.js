export function mutate({ title, day }, ctx) {
	ctx.mutateTool('add-event', { title, day });
}
