// Framework7 picks the look as it starts, so changing it reloads the page.

export type Theme = 'auto' | 'ios' | 'md';

const STORAGE_KEY = 'ui-theme';

export function chosenTheme(): Theme {
	try {
		const kept = localStorage.getItem(STORAGE_KEY);
		if (kept === 'ios' || kept === 'md') return kept;
	} catch {
		// Nothing could be kept: the platform's own, then.
	}
	return 'auto';
}

export function setTheme(theme: Theme) {
	try {
		if (theme === 'auto') localStorage.removeItem(STORAGE_KEY);
		else localStorage.setItem(STORAGE_KEY, theme);
	} catch {
		return;
	}
	location.reload();
}
