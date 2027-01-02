export function mutate({ album, person }, ctx) {
	const { members, lastTold } = ctx.query('all-albums').find(one => one.album === album);
	// Someone else may have added them meanwhile.
	if (members.includes(person)) return;
	ctx.createOperation(ctx.topic('people'), 'invite', { album, member: person });
	// Who was never out is in without saying so.
	if (lastTold[person]) ctx.createOperation(album, 'tell-membership', { member: person, isIn: true, after: lastTold[person] });
	// Everyone may add people, so an album never depends on who started it.
	const added = ctx.addMember(album, ctx.query('bundles')[person], 'manage');
	// Anyone can publish anyone's bundle as theirs.
	if (added !== person) throw new Error('the bundle is someone else’s');
}
