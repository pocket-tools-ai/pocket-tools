import Framework7Svelte from 'framework7-svelte';
import 'framework7/css/bundle';
import Framework7 from 'framework7/lite-bundle';
import { mount } from 'svelte';

import App from './App.svelte';
import './app.css';
import { startBackend } from './lib/backend';
import { useDeviceLocale } from './lib/locale';

Framework7.use(Framework7Svelte);
useDeviceLocale();

await startBackend();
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
