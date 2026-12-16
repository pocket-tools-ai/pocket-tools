import { exit, onBackButtonPress } from '@tauri-apps/api/app';
import { f7 } from 'framework7-svelte';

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
		// A preloader is work under way, which back does not stop; so is a
		// modal marked busy, as the plan's sheet is while someone signs in
		// or buys.
		const working =
			topmost.classList.contains('dialog-preloader') ||
			topmost.dataset.busy !== undefined;
		if (!working) topmost.f7Modal?.close();
		return;
	}
	// A page whose way back asks first, as the editor's does, marks it.
	const pagesOwnWayBack = document.querySelector<HTMLElement>(
		'.page-current [data-back]',
	);
	if (pagesOwnWayBack) return pagesOwnWayBack.click();
	// Framework7 keeps its pages' history to itself, not in the webview's:
	// Android on its own would close the app from any page.
	const { router } = f7.views.main;
	if (router.history.length > 1) router.back();
	// Once listened to, back no longer leaves the app on its own.
	else void exit(0);
}

// Other platforms have no back button, nor the command to listen to one.
export function listenToBackButton(): () => void {
	if (!f7.device.android) return () => {};
	const listening = onBackButtonPress(goBack);
	listening.catch(error =>
		console.error('Could not listen to the back button', error),
	);
	return () => void listening.then(listener => listener.unregister());
}
