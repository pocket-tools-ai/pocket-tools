import type { Action } from 'svelte/action';
import { registerAboveKeyboard } from 'tauri-plugin-virtual-keyboard';

/**
 * Laid out against --keyboard-safe-bottom alone, a node jumps to its spot
 * once the keyboard is up; this makes it glide there in step with it.
 */
export const aboveKeyboard: Action<HTMLElement> = node => ({
	destroy: registerAboveKeyboard(node),
});
