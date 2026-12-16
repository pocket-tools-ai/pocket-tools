import Framework7Svelte from 'framework7-svelte';
import 'framework7/css/bundle';
import Framework7 from 'framework7/lite-bundle';
import { setConfig } from 'signalium/config';
import { mount } from 'svelte';

import App from './App.svelte';
import './app.css';
import { useDeviceLocale } from './lib/locale';
import { queryClient, readAgainAsTheAppChanges } from './lib/queries/client';
import { toolQueries } from './lib/queries/tools';
import { toolOfThisWindow } from './lib/tool-window';

Framework7.use(Framework7Svelte);
useDeviceLocale();
// What is on screen follows its state within the task that changed it, such
// as a tap: signalium on its own waits for the next task, by when a text
// box may no longer be focused on the tap's behalf.
setConfig({ scheduleFlush: flush => queueMicrotask(flush) });

// A tool's own window shows the tool alone, and none of the app's data.
// The launcher shows once the installed tools are known, never as empty
// while they load.
if (!toolOfThisWindow) {
	await readAgainAsTheAppChanges();
	await queryClient.query(toolQueries.installed()).catch(error => {
		console.error('Could not list the installed tools', error);
	});
}
// For trying the other platform's look from the inspector's console.
if (import.meta.env.DEV) {
	const { setTheme } = await import('./lib/theme');
	Object.assign(window, { setTheme });
}
if (import.meta.env.E2E_BUILD) {
	const { exposeToolApiToTests } = await import('./lib/e2e');
	exposeToolApiToTests();
}

mount(App, { target: document.getElementById('app')! });
