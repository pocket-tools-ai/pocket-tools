// Which platform's look the interface takes: Framework7 picks it when it
// starts, so choosing another one starts the interface again.

export type Theme = 'auto' | 'ios' | 'md';

const KEPT = 'ui-theme';

/** The look chosen on this device, or the platform's own. */
export function chosenTheme(): Theme {
	try {
		const kept = localStorage.getItem(KEPT);
		if (kept === 'ios' || kept === 'md') return kept;
	} catch {
		// Nothing could be kept: the platform's own, then.
	}
	return 'auto';
}

/** Keeps the look for this device, and starts the interface again in it. */
export function setTheme(theme: Theme) {
	try {
		if (theme === 'auto') localStorage.removeItem(KEPT);
		else localStorage.setItem(KEPT, theme);
	} catch {
		return;
	}
	location.reload();
}
