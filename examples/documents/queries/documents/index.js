const plainText = text => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim();

export function query({ text = '' }, ctx) {
	const wanted = plainText(text);
	const documents = ctx.query('all-documents').map(({ hash, title }) => ({ id: hash, title, text: textOf(hash, ctx) }));
	return { documents: documents.filter(document => plainText(`${document.title}\n${document.text}`).includes(wanted)) };
}

// Loro, which merges what each one wrote, is only in the page: the text is that of
// the `sum-up` made with the most edits in it, read from the end of each log.
const PAGE = 50;

function textOf(document, ctx) {
	const topic = ctx.topic('document', document);
	const sumUps = ctx.allLogsForTopic(topic).flatMap(log => latestSumUp(topic, log, ctx));
	return sumUps.reduce((most, one) => (one.edits > most.edits ? one : most), { text: '', edits: 0 }).text;
}

function latestSumUp(topic, { logId, length }, ctx) {
	for (let end = length; end > 0; end -= PAGE) {
		const found = ctx.getLog(topic, logId, Math.max(0, end - PAGE), end).findLast(({ type }) => type === 'sum-up');
		if (found) return [found.payload];
	}
	return [];
}
