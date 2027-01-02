export function query(_input, ctx) {
	const profiles = {};
	// The latest one of each person counts.
	for (const { author, payload, blobs } of ctx.operationsInOrder(ctx.topic('profiles'))) {
		profiles[author] = { name: payload.name.trim(), ...(blobs[0] && { avatar: blobs[0] }) };
	}
	return { me: ctx.me(), profiles };
}
