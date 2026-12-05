import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import path from 'node:path';
import { defineConfig, loadEnv } from 'vite';

// Set by Tauri's mobile `--host` dev: the LAN address a phone uses to reach
// the dev server and its HMR websocket.
const host = process.env.TAURI_DEV_HOST;
const uiPort = parseInt(process.env.UI_PORT || '1420', 10);

// Set by `just e2e`: the build the end-to-end tests drive.
const e2e = process.env.E2E_BUILD === '1';

// Your own key from the repository's .env.local, baked into local builds
// only. A build made with it must never be handed out. End-to-end runs must
// never spend money on the model.
const geminiApiKey = e2e
	? ''
	: (loadEnv('', path.resolve(import.meta.dirname, '..'), '').GEMINI_API_KEY ?? '');

export default defineConfig({
	define: {
		'import.meta.env.GEMINI_API_KEY': JSON.stringify(geminiApiKey),
		'import.meta.env.E2E_BUILD': JSON.stringify(e2e),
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
