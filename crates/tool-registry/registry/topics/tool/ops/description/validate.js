// The topic of a tool is named by `<owner>.<nonce>`: only the owner, whose key
// it starts with, may describe the tool.
export function validate(op, ctx) {
	const [owner, nonce] = String(ctx.topicKey).split('.');
	return /^[0-9a-f]{64}$/.test(owner) && /^[0-9a-f]{32}$/.test(nonce) && op.author === owner;
}
