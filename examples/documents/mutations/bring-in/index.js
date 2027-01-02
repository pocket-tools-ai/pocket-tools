export function mutate({ title, updates, text, edits, beginning }, ctx) {
	const documents = ctx.topic('documents');
	const { hash: document } = ctx.createOperation(documents, 'add-document', {});
	if (title) ctx.createOperation(documents, 'rename-document', { document, title });
	if (updates.length === 0) return;
	const topic = ctx.topic('document', document);
	for (const update of updates) ctx.createOperation(topic, 'change', { update });
	ctx.createOperation(topic, 'sum-up', { text, edits });
	ctx.createOperation(documents, 'describe-document', { document, beginning });
}
