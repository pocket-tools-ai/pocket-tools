/* global Framework7 */
import { mutate, offerApp, readOnly, showingRoute } from '../__api.js';

/** The look chosen in the app, which it puts in the tool's address: `ios` or `md`, Android's. */
export const theme = new URLSearchParams(location.search).get('theme') ?? (Framework7.device.ios ? 'ios' : 'md');

// ---- Writing ----

export const toast = text => Framework7.instance.toast.show({ text, closeTimeout: 2500 });

export function sayItWasNotSaved(error) {
	console.warn(error);
	// Only looking, the app was offered instead.
	if (!readOnly) toast('No s’ha pogut desar');
}

/**
 * Runs a mutation of the tool, and says it when it fails. Resolves with
 * whether it was written. The screen changes when its query does, not here.
 */
export async function write(mutation, input) {
	try {
		await mutate(mutation, input);
		return true;
	} catch (error) {
		sayItWasNotSaved(error);
		return false;
	}
}

// ---- Leaving ----

/** Goes back from the page or popup of `context` once something slow has ended, unless the person has gone elsewhere meanwhile. */
export function leaveIfStillHere({ $f7route, $f7router }) {
	if ($f7router.currentRoute.url === $f7route.url) $f7router.back();
}

// ---- Dialogs ----

/** For what people typed, before it goes in a dialog or a toast: those take markup, unlike `$h`. */
export const escaped = text => text.replace(/[&<>"]/g, character => `&#${character.charCodeAt()};`);

/** `action` says what it does, in red: it cannot be undone. */
export const confirmDestructive = ({ title, text, action, onConfirm }) =>
	Framework7.instance.dialog
		.create({ title, text, buttons: [{ text: 'Cancel·la' }, { text: action, color: 'red', onClick: onConfirm }] })
		.open();

/** Before leaving a form in which something was typed. An iPhone asks this from the bottom of the screen, and Android in a dialog. */
export function confirmDiscard(onDiscard) {
	const discard = { text: 'Descarta', color: 'red', onClick: onDiscard };
	const goOn = { text: 'Continua editant' };
	if (theme === 'md') {
		Framework7.instance.dialog.create({ title: 'Descartar el que has escrit?', buttons: [goOn, discard] }).open();
	} else {
		Framework7.instance.actions.create({ buttons: [[discard], [goOn]] }).open();
	}
}

// ---- Screens ----

/** A screen with nothing to show: why, or what to do, in the middle under an icon. */
export const emptyScreen = ($h, { id, iosIcon, mdIcon, text }) => $h`
	<div class="empty display-flex flex-direction-column align-items-center justify-content-center text-align-center" id=${id} key=${id}>
		${theme === 'ios' ? $h`<i class="icon f7-icons">${iosIcon}</i>` : $h`<i class="icon material-icons">${mdIcon}</i>`}
		${text}
	</div>`;

// ---- Bars ----

// Material's top app bar is the page's own ground until the page scrolls
// under it; iOS's bar is always there.
export const navbarClass = theme === 'md' ? 'navbar navbar-transparent' : 'navbar';
/** The first page of an iOS app has a large title that shrinks as it scrolls. */
export const firstNavbarClass = theme === 'md' ? 'navbar navbar-transparent' : 'navbar navbar-large';
/** For a page about one thing, whose `detail-title` moves into the bar once it has scrolled away. */
export const detailNavbarClass = 'navbar navbar-transparent detail-navbar';
/** The one that saves, on the right of a form's bar. */
export const saveClass = isReady =>
	`${theme === 'md' ? 'button button-fill button-round margin-right' : 'link'} ${isReady ? '' : 'disabled'}`;

// ---- Starting ----

// Framework7 measures how far a page scrolls only as it opens, when it may still
// be empty, and then iOS's large title never shrinks: without it, it does.
document.addEventListener('scroll', ({ target }) => delete target.f7ScrollableDistance, true);

// Framework7 follows the scroll of pages, but not of one in a popup, and then
// Material's bar has no ground over what passes under it.
function followScrollInPopups(app) {
	app.on('popupOpen', ({ el }) => {
		for (const bar of el.querySelectorAll('.navbar-transparent'))
			app.navbar.initNavbarOnScroll(bar.closest('.page'), bar, false, false, true);
	});
}

// Opened from its link on the web, where only looking is possible, the button
// that adds is there all the same: tapping it offers the app. Before anything
// else hears the tap, or Framework7 would open the page it leads to.
function offerAppInsteadOfAdding() {
	window.addEventListener(
		'click',
		event => {
			if (!event.target.closest('#add-button, #new-match')) return;
			event.preventDefault();
			event.stopImmediatePropagation();
			offerApp();
		},
		true,
	);
}

// The path alone: the first page's address carries what the app put in it.
// The router drops a move asked for while it still puts the first page in.
function openAndTellRoutes(app) {
	const route = new URLSearchParams(location.search).get('route');
	if (route) app.once('pageInit', () => setTimeout(() => app.views.main.router.navigate(route)));
	app.views.main.router.on('routeChanged', newRoute => showingRoute(newRoute.path));
}

/**
 * Starts Framework7, with what else it takes in `options`, and puts the first
 * screen in place of the loading one. A notification or a link opens at the
 * route it names, unless `routesMeanTheSameToAll` is false: where a page is of
 * what the person has with someone, it would be another thing to whoever opens it.
 */
export function startApp({ routesMeanTheSameToAll = true, ...options }) {
	const app = new Framework7({
		el: '#app',
		theme,
		darkMode: 'auto',
		// Framework7's own buttons, which only its prompts show here.
		dialog: { buttonOk: 'Desa', buttonCancel: 'Cancel·la' },
		...options,
	});
	app.once('pageInit', () => document.getElementById('loading')?.remove());
	if (theme === 'md') followScrollInPopups(app);
	if (readOnly) offerAppInsteadOfAdding();
	if (routesMeanTheSameToAll) openAndTellRoutes(app);
	return app;
}
