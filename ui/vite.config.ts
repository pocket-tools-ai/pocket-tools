import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

// Set by Tauri's mobile `--host` dev: the LAN address a phone uses to reach
// the dev server and its HMR websocket.
const host = process.env.TAURI_DEV_HOST;
const uiPort = parseInt(process.env.UI_PORT || '1420', 10);

// Set by `just e2e`: the build the end-to-end tests drive.
const e2e = process.env.E2E_BUILD === '1';
// Set by `just screenshots` to see one platform's look on any computer.
const theme = process.env.UI_THEME || 'auto';

export default defineConfig({
	define: {
		'import.meta.env.E2E_BUILD': JSON.stringify(e2e),
		'import.meta.env.UI_THEME': JSON.stringify(theme),
	},
	plugins: [
		svelte(),
		paraglideVitePlugin({
			project: './project.inlang',
			outdir: './src/lib/paraglide',
			strategy: ['baseLocale'],
		}),
	],
	clearScreen: false,
	server: {
		port: uiPort,
		strictPort: true,
		host: host || false,
		hmr: host ? { protocol: 'ws', host, port: uiPort } : undefined,
		watch: { ignored: ['**/src-tauri/**'] },
		fs: { allow: ['..'] },
	},
});
