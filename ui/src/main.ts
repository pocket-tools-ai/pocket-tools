import { getCurrentWindow } from '@tauri-apps/api/window';
import Framework7Svelte from 'framework7-svelte';
import 'framework7/css/bundle';
import Framework7 from 'framework7/lite-bundle';
import { mount } from 'svelte';
import 'tauri-plugin-virtual-keyboard';

import App from './App.svelte';
import './app.css';
import { commands } from './lib/bindings';
import { useDeviceLocale } from './lib/locale';
import { m } from './lib/paraglide/messages.js';
import { getLocale } from './lib/paraglide/runtime.js';
import { queryClient, refetchOnAppChanges } from './lib/queries/client';
import { identityQueries } from './lib/queries/identity';
import { toolQueries } from './lib/queries/tools';
import { toolOfThisWindow } from './lib/tool-window';
import { isWebviewTooOld } from './lib/webview-too-old';

Framework7.use(Framework7Svelte);
useDeviceLocale();
if (!toolOfThisWindow) {
	commands
		.useNotificationLanguage(getLocale())
		.catch(error =>
			console.error('Could not set what notifications say', error),
		);
	// Before the tools are listed, by their names in it.
	await commands
		.setPreferredLanguages([...navigator.languages])
		.catch(error => console.error('Could not set the language', error));
	document.title = m.app_name();
	// A phone's window has no title to set.
	getCurrentWindow()
		.setTitle(document.title)
		.catch(() => {});
}

if (isWebviewTooOld()) {
	document.body.textContent = m.webview_too_old();
	throw new Error('the webview is too old to keep tools from the app');
}

await refetchOnAppChanges();
// So that the launcher never shows as empty while the tools load.
if (!toolOfThisWindow) {
	await Promise.all([
		queryClient.query(toolQueries.installed()).catch(error => {
			console.error('Could not list the installed tools', error);
		}),
		queryClient.query(identityQueries.name()).catch(error => {
			console.error('Could not read who the person is', error);
		}),
	]);
}
// For trying the other platform's look from the inspector's console.
if (import.meta.env.DEV) {
	const { setTheme } = await import('./lib/theme');
	Object.assign(window, { setTheme });
}
if (import.meta.env.E2E_BUILD) {
	const { exposeAppToTests } = await import('./lib/e2e');
	exposeAppToTests();
}

mount(App, { target: document.getElementById('app')! });
