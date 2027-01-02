export function query({ document }, ctx) {
	return ctx.allLogsForTopic(ctx.topic('document', document)).map(({ logId, length }) => ({ log: logId, length }));
}
