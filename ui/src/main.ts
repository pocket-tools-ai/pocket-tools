import Framework7Svelte from 'framework7-svelte';
import 'framework7/css/bundle';
import Framework7 from 'framework7/lite-bundle';
import { mount } from 'svelte';

import App from './App.svelte';
import './app.css';
import { useDeviceLocale } from './lib/locale';
import { m } from './lib/paraglide/messages.js';
import { queryClient, readAgainAsTheAppChanges } from './lib/queries/client';
import { identityNameQuery } from './lib/queries/identity';
import { toolQueries } from './lib/queries/tools';
import { toolOfThisWindow } from './lib/tool-window';
import { isWebviewTooOld } from './lib/webview-too-old';

Framework7.use(Framework7Svelte);
useDeviceLocale();

if (isWebviewTooOld()) {
	document.body.textContent = m.webview_too_old();
	throw new Error('the webview is too old to keep tools from the app');
}

// A tool's own window shows the tool alone, and none of the app's data.
// The launcher shows once the installed tools are known, never as empty
// while they load.
if (!toolOfThisWindow) {
	await readAgainAsTheAppChanges();
	await Promise.all([
		queryClient.query(toolQueries.installed()).catch(error => {
			console.error('Could not list the installed tools', error);
		}),
		queryClient.query(identityNameQuery()).catch(error => {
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
	const { exposeToolApiToTests } = await import('./lib/e2e');
	exposeToolApiToTests();
}

mount(App, { target: document.getElementById('app')! });
