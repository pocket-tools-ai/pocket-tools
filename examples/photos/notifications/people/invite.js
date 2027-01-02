// Until the person opens the tool they are not in the album, and nothing of
// what is in it reaches them.
export function notify(op, ctx) {
	if (op.payload.member !== ctx.me) return null;
	return { title: 'Àlbum nou', body: 'T’han afegit a un àlbum. Obre l’eina per veure’n les fotos.' };
}
