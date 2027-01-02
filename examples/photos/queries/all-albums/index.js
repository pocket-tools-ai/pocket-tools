export function query(_input, ctx) {
	const me = ctx.me();
	const albums = ctx.listTopics().filter(({ kind, topicType }) => kind === 'space' && topicType === 'albums').map(({ id }) => albumIn(id, ctx));
	// Opening the tool, the app takes a moment to say who is in: nobody yet does
	// not mean out. And until its name arrives there is nothing to show: anyone
	// can invite to an album that does not exist.
	const isShown = ({ name, members, isOut }) => name && (members.length > 0 ? members.includes(me) : !isOut.has(me));
	return albums.filter(isShown).sort((a, b) => b.lastChange - a.lastChange).map(({ isOut, ...album }) => album);
}

function albumIn(topic, ctx) {
	const photos = new Map();
	const album = { album: topic, name: '', members: ctx.getMembers(topic).map(({ member }) => member), lastTold: {}, isOut: new Set(), lastChange: 0 };
	for (const { hash, author, type, payload, blobs, timestamp } of ctx.operationsInOrder(topic)) {
		album.lastChange = timestamp;
		if (type === 'name-album') Object.assign(album, { name: payload.name.trim(), lastNaming: hash });
		if (type === 'add-photo') photos.set(hash, { hash, author, taken: payload.taken, photo: blobs[0], thumbnail: blobs[1] });
		if (type === 'remove-photo') photos.delete(payload.photo);
		if (type === 'tell-membership') {
			album.lastTold[payload.member] = hash;
			if (payload.isIn) album.isOut.delete(payload.member);
			else album.isOut.add(payload.member);
		}
	}
	return { ...album, photos: [...photos.values()].reverse().sort((a, b) => (a.taken < b.taken) - (a.taken > b.taken)) };
}
