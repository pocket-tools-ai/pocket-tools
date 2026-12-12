import { shareText } from '@choochmeque/tauri-plugin-sharekit-api';

/** Opens the phone's share sheet with the text. Closing the sheet without
 * sharing is not a failure. */
export async function openShareSheet(text: string): Promise<void> {
	try {
		await shareText(text);
	} catch (error) {
		// The plugin's rejection on every platform when the sheet is dismissed.
		const message = error instanceof Error ? error.message : String(error);
		if (message.trim() !== 'Share cancelled') throw error;
	}
}
