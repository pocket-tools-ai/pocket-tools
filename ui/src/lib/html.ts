/** Framework7 puts dialog text in as HTML, and names and messages can come
 * from a stranger's tool. */
export function escapeHtml(text: string): string {
	return text.replace(
		/[&<>"']/g,
		character =>
			({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[
				character
			]!,
	);
}
