import type { Action } from 'svelte/action';

/** Framework7 fires `taphold` on a long press when `touch.tapHold` is on. */
export const tapHold: Action<HTMLElement, (event: Event) => void> = (
	element,
	onTapHold,
) => {
	element.addEventListener('taphold', onTapHold);
	return {
		destroy: () => element.removeEventListener('taphold', onTapHold),
	};
};
