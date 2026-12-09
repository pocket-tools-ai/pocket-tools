// Only the owner publishes versions; one that accepts a change request points
// at one that exists.
export function validate(op, ctx) {
	const [owner, nonce] = String(ctx.topicKey).split('.');
	const ownersKey = /^[0-9a-f]{64}$/.test(owner) && /^[0-9a-f]{32}$/.test(nonce);
	if (!ownersKey || op.author !== owner) return false;
	if (op.payload.accepts === undefined) return true;
	const accepted = ctx.get(op.payload.accepts);
	return accepted !== null && accepted.type === 'change-request';
}
