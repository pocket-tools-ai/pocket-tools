export function mutate({ album }, ctx) {
	const me = ctx.me();
	const { lastTold } = ctx.query('all-albums').find(one => one.album === album);
	// Told before, since nothing can be written after.
	ctx.createOperation(album, 'tell-membership', { member: me, isIn: false, ...(lastTold[me] && { after: lastTold[me] }) });
	ctx.removeMember(album, me);
}
