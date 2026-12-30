import { shareFile, shareText } from '@choochmeque/tauri-plugin-sharekit-api';

export const openShareSheet = (text: string) =>
	unlessDismissed(() => shareText(text));

export const openFileShareSheet = (fileUrl: string, title: string) =>
	unlessDismissed(() =>
		// A kind of its own that no other app knows: any may take it as a file.
		shareFile(fileUrl, { mimeType: 'application/octet-stream', title }),
	);

async function unlessDismissed(share: () => Promise<void>): Promise<void> {
	try {
		await share();
	} catch (error) {
		// What the plugin rejects with when the sheet is dismissed.
		const message = error instanceof Error ? error.message : String(error);
		if (message.trim() !== 'Share cancelled') throw error;
	}
}
