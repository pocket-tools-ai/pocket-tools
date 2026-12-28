import { invoke } from '@tauri-apps/api/core';

export interface ForegroundNotification {
	title: string;
	/** What Android's settings call this kind of notification. */
	channelName: string;
	/** The name of a drawable of the app. */
	icon: string;
}

/** Call it while the app is on screen: Android refuses it otherwise. Started
 * again, it only changes the notification. */
export const start = (notification: ForegroundNotification) =>
	invoke<void>('plugin:foreground-service|start', { notification });

export const stop = () => invoke<void>('plugin:foreground-service|stop');
