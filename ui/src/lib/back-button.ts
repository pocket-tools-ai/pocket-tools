import { exit, onBackButtonPress } from '@tauri-apps/api/app';
import { f7 } from 'framework7-svelte';

import {
	closeExplanation,
	isAnExplanationOnScreen,
} from './first-steps.svelte';

// Toasts and notifications go by themselves: back is not for them.
const OPEN_MODALS = [
	'.dialog',
	'.sheet-modal',
	'.popup',
	'.actions-modal',
	'.popover',
]
	.map(modal => `${modal}.modal-in`)
	.join(', ');

type ModalElement = HTMLElement & { f7Modal?: { close(): void } };

export function goBack() {
	const topmost = [...document.querySelectorAll<ModalElement>(OPEN_MODALS)].at(
		-1,
	);
	if (topmost) {
		// Work under way, which back must not stop.
		const working =
			topmost.classList.contains('dialog-preloader') ||
			topmost.dataset.busy !== undefined;
		if (!working) topmost.f7Modal?.close();
		return;
	}
	if (isAnExplanationOnScreen()) return closeExplanation();
	// A page that asks before it is left, as the editor does.
	const pagesOwnWayBack = document.querySelector<HTMLElement>(
		'.page-current [data-back]',
	);
	if (pagesOwnWayBack) return pagesOwnWayBack.click();
	// From another tab of the home page, back goes to the tools first.
	const otherHomeTab = document.querySelector(
		'.page-current.home .tab-active:not(#home-tools)',
	);
	if (otherHomeTab) return void f7.tab.show('#home-tools');
	// Framework7 keeps its history out of the webview's: Android on its own
	// would close the app from any page.
	const { router } = f7.views.main;
	if (router.history.length > 1) router.back();
	// Once listened to, back no longer leaves the app on its own.
	else void exit(0);
}

// Other platforms don't have the command to listen to it.
export function listenToBackButton(): () => void {
	if (!f7.device.android) return () => {};
	const listening = onBackButtonPress(goBack);
	listening.catch(error =>
		console.error('Could not listen to the back button', error),
	);
	return () => void listening.then(listener => listener.unregister());
}
