// It names the naming it follows, and so stays after it whatever the clocks say.
export function mutate({ album, name }, ctx) {
	const { lastNaming } = ctx.query('all-albums').find(one => one.album === album);
	ctx.createOperation(album, 'name-album', { name, after: lastNaming });
}
