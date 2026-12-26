/** An Android webview so old that it can't say which frame calls the app: a
 * tool's calls would pass for the app's own. */
export function isWebviewTooOld(
	{ ipc }: { ipc?: object } = window as { ipc?: object },
	{ userAgent }: { userAgent: string } = navigator,
): boolean {
	return (
		userAgent.includes('Android') &&
		ipc !== undefined &&
		!('addEventListener' in ipc)
	);
}
