// A tool's notifications are the app's to show (see the app's
// `notifications.rs`); tapping one opens the tool, at the route it named.
import { onAction } from '@tauri-apps/plugin-notification';

import { showTool } from './show-tool';

/** Opens the tool of each notification tapped from now on, and returns a
 * function that stops it. */
export function openToolsFromNotifications() {
	const listening = onAction(({ notification }) => {
		const { toolId, route } = notification?.extra ?? {};
		if (typeof toolId !== 'string') return;
		showTool(toolId, typeof route === 'string' ? route : undefined).catch(
			error => console.error(`Could not open ${toolId}`, error),
		);
	});
	return () => {
		listening.then(listener => listener.unregister()).catch(() => {});
	};
}
