import type { Backend } from './backend';
import { TauriBackend } from './tauri-backend';

export let backend: Backend;

export async function startBackend() {
	backend = await TauriBackend.start();
}
