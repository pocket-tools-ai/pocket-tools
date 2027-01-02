// It names the edit it follows, and so stays after it whatever the clocks say.
export function mutate({ column, name }, ctx) {
	const after = ctx.query('columns').find(({ id }) => id === column)?.lastEdit;
	ctx.createOperation(ctx.topic('board'), 'edit-column', { column, name, ...(after && { after }) });
}
