// Whatever is done to a document puts it last here, and so first in the list.
export function query(_input, ctx) {
	const documents = new Map();
	for (const { hash, author, type, payload } of ctx.operationsInOrder(ctx.topic('documents'))) {
		if (type === 'add-document') documents.set(hash, { hash, author, title: '', beginning: '' });
		const document = documents.get(payload.document);
		if (!document) continue;
		documents.delete(document.hash);
		if (type === 'remove-document') continue;
		if (type === 'rename-document') document.title = payload.title.trim();
		if (type === 'describe-document') document.beginning = payload.beginning;
		documents.set(document.hash, document);
	}
	// A device only keeps up with the topics it has opened: so each document can be
	// read without a connection, and by other tools, though it was never opened here.
	if (ctx.me()) for (const document of documents.keys()) ctx.topic('document', document);
	return [...documents.values()].reverse();
}
