import { getLocale, locales, overwriteGetLocale } from './paraglide/runtime.js';

type Locale = (typeof locales)[number];

// The people this app is made for speak Catalan, whatever their phone is set to.
const FALLBACK_LOCALE: Locale = 'ca';

function preferredLocale(): Locale {
	const supported = navigator.languages
		.map(language => language.split('-')[0])
		.find((language): language is Locale =>
			(locales as readonly string[]).includes(language),
		);
	return supported ?? FALLBACK_LOCALE;
}

export function useDeviceLocale() {
	const locale = preferredLocale();
	overwriteGetLocale(() => locale);
	document.documentElement.lang = locale;
}

/** In English, as the coding model is told it: "Catalan". */
export function languageName(): string {
	const locale = getLocale();
	return (
		new Intl.DisplayNames(['en'], { type: 'language' }).of(locale) ?? locale
	);
}
