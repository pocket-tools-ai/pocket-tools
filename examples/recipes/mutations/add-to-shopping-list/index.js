export function mutate({ ingredients }, ctx) {
	ctx.mutateTool('add-tasks', { titles: ingredients });
}
