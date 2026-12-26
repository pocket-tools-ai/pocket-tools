import { shareText } from '@choochmeque/tauri-plugin-sharekit-api';

export async function openShareSheet(text: string): Promise<void> {
	try {
		await shareText(text);
	} catch (error) {
		// What the plugin rejects with when the sheet is dismissed.
		const message = error instanceof Error ? error.message : String(error);
		if (message.trim() !== 'Share cancelled') throw error;
	}
}
