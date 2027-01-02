export function mutate({ names }, ctx) {
	ctx.mutateTool('add-tasks', { titles: names });
}
