export function query({ document }, ctx) {
	return ctx.topic('document', document);
}
