export function mutate({ name: written }, ctx) {
	const known = written === undefined ? whoTheAppSays(ctx) : { name: written };
	const name = shortened(known.name);
	if (!name) return false;
	const profiles = ctx.topic('profiles');
	const avatar = known.avatar && ctx.storeBlob(known.avatar, { topic: profiles, mime: 'image/jpeg' });
	const { me, profiles: published } = ctx.query('people');
	// The same picture gives the same hash.
	if (published[me]?.name === name && published[me].avatar === avatar) return true;
	ctx.createOperation(profiles, 'set-profile', { name }, { blobs: avatar ? [avatar] : [] });
	return true;
}

function whoTheAppSays(ctx) {
	try {
		return ctx.queryTool('identity');
	} catch (error) {
		if (error.message !== 'no other tool answers this') throw error;
		return { name: '' };
	}
}

// Cut in the middle of an emoji, it could not be written.
const shortened = name => name.trim().slice(0, 40).replace(/[\ud800-\udbff]$/, '').trim();
