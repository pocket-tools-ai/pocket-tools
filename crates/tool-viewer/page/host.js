/* global document, window, location, history, navigator, WebSocket, URLSearchParams, setTimeout */
import Framework7 from './framework7.min.js';

// The page around a tool shown without the app. It does what the app does
// for a tool in its frame: passes on the tool's calls, here over a socket to
// the tool's node on the viewer, and tells the tool what it hears. A call
// only the app can make opens a dialog that offers the app, and once that
// is closed, the tool hears the call failed.

const textsByLanguage = {
	ca: {
		appName: 'Eines de Butxaca',
		opening: 'Obrint l’eina…',
		failed: 'Aquesta eina no es pot mostrar',
		linkLeadsNowhere:
			'Aquest enllaç ja no funciona. Demana’n un de nou a qui te’l va enviar.',
		reconnecting: 'S’ha perdut la connexió. Tornant-hi…',
		getApp: 'Descarrega l’app',
		installApp: 'Instal·la l’app',
		addTool: 'Ja tinc l’app: afegeix l’eina',
		dialogTitle: 'Això és una eina d’Eines de Butxaca',
		dialogText: 'Aquí només la pots mirar. Per fer-la servir:',
		steps: [
			'Descarrega’t l’aplicació Eines de Butxaca.',
			'Torna a aquesta pàgina i afegeix l’eina a l’aplicació.',
		],
		stepsFromPlayStore: [
			'Instal·la l’aplicació Eines de Butxaca des de la Play Store.',
			'Obre-la. Aquesta eina ja t’hi esperarà.',
		],
		notNow: 'Ara no',
		linkCopied: 'S’ha copiat l’enllaç',
	},
	en: {
		appName: 'Pocket Tools',
		opening: 'Opening the tool…',
		failed: 'This tool can’t be shown',
		linkLeadsNowhere:
			'This link doesn’t work any more. Ask whoever sent it to you for a new one.',
		reconnecting: 'The connection was lost. Reconnecting…',
		getApp: 'Download the app',
		installApp: 'Install the app',
		addTool: 'I have the app: add the tool',
		dialogTitle: 'This is a tool from Pocket Tools',
		dialogText: 'Here you can only look at it. To use it:',
		steps: [
			'Download the Pocket Tools app.',
			'Come back to this page and add the tool to the app.',
		],
		stepsFromPlayStore: [
			'Install the Pocket Tools app from the Play Store.',
			'Open it. This tool will be waiting for you there.',
		],
		notNow: 'Not now',
		linkCopied: 'Link copied',
	},
};
const words = navigator.language?.toLowerCase().startsWith('ca')
	? textsByLanguage.ca
	: textsByLanguage.en;
document.documentElement.lang = words === textsByLanguage.ca ? 'ca' : 'en';
document.title = words.appName;

// The link is `/<invite code>`, in base64url, and then, after a `#`, where
// inside the tool it points.
const inviteCode = location.pathname.split('/')[1];

/** Where in the tool the person is: what follows the `#` in the address. */
function currentRoute() {
	const route = location.hash.slice(1);
	return route === '' || route === '/' ? null : route;
}

const PLAY_STORE_APP = 'ai.pockettools.pockettools';
const downloadPage = document.querySelector(
	'meta[name="download-page"]',
).content;
const frame = document.querySelector('iframe');
const status = document.querySelector('.status');
// As the app is set up, so its dialog looks the same: iOS on Apple's
// devices and Material elsewhere, light or dark as the system is.
const app = new Framework7({
	el: '#app',
	theme: 'auto',
	darkMode: 'auto',
	colors: { primary: '#1f2869' },
});
// There the store tells the app, once installed, what tool it was for.
const isPlayStoreHere = app.device.android;
const stepsToUseIt = isPlayStoreHere ? words.stepsFromPlayStore : words.steps;
const steps = `<ol class="steps">${stepsToUseIt.map(step => `<li>${step}</li>`).join('')}</ol>`;
// From the tap that tries the app's link until the dialog closes.
let isTryingToOpenTheApp = false;
const dialog = app.dialog.create({
	title: words.dialogTitle,
	text: words.dialogText + steps,
	cssClass: 'needs-app',
	verticalButtons: true,
	// It stays open while the app is downloaded: whoever comes back finds the
	// second step where they left it.
	buttons: [
		{
			text: isPlayStoreHere ? words.installApp : words.getApp,
			strong: true,
			close: false,
		},
		{ text: words.addTool, close: false, onClick: addThisToolInTheApp },
		{ text: words.notNow },
	],
	on: {
		closed: () => {
			isTryingToOpenTheApp = false;
			failWaitingCalls();
		},
	},
});
dialog.$el.attr('data-testid', 'needs-app-dialog');
const [getAppButton, addTool, notNow] = dialog.$el.find('.dialog-button');
addTool.dataset.testid = 'needs-app-add-tool';
notNow.dataset.testid = 'needs-app-close';
getAppButton.replaceWith(linkToGetApp(`${getAppButton.className} get-app`));

// A link, not a button: opened where the browser opens links.
function linkToGetApp(className) {
	const link = document.createElement('a');
	// Framework7 keeps a link without `external` from opening.
	link.className = `external ${className}`;
	link.rel = 'noopener';
	if (isPlayStoreHere) {
		link.textContent = words.installApp;
		link.href = playStoreLink();
		// Where the person is in the tool may have changed since.
		link.addEventListener('click', () => (link.href = playStoreLink()));
	} else {
		link.textContent = words.getApp;
		link.href = downloadPage;
		link.target = '_blank';
	}
	return link;
}

// The app reads its referrer the first time it opens.
function playStoreLink() {
	const params = new URLSearchParams({
		id: PLAY_STORE_APP,
		referrer: String(thisToolForTheApp()),
	});
	return `https://play.google.com/store/apps/details?${params}`;
}

function showStatus(text) {
	status.textContent = text;
}

// Calls the frame made that the viewer has not answered yet, by their id.
const unanswered = new Set();
// Calls that needed the app, failed once the dialog closes.
const waitingForDialog = [];
let socket;
let toolFolder;
// The viewer said there is no tool to show: trying again shows nothing more.
let isNothingToShow = false;

function tellFrame(message) {
	// A sandboxed frame has no origin of its own to name as the target.
	frame.contentWindow?.postMessage(message, '*');
}

function showTool() {
	// A frame loaded again starts its calls' ids again: what the last one
	// waited for is nobody's now.
	unanswered.clear();
	waitingForDialog.length = 0;
	const params = new URLSearchParams({ readOnly: '1' });
	const route = currentRoute();
	if (route) params.set('route', route);
	frame.src = `/__tool/${toolFolder}/index.html?${params}`;
	frame.hidden = false;
	showStatus('');
}

/** For good: nothing of the tool stays on screen. */
function stopShowingTool(why) {
	isNothingToShow = true;
	frame.hidden = true;
	frame.removeAttribute('src');
	document.title = words.appName;
	if (dialog.opened) dialog.close();
	showStatus(why);
}

/** What invites to this tool in the app, in its own link and in the store's. */
function thisToolForTheApp() {
	const params = new URLSearchParams({ invite: inviteCode });
	const route = currentRoute();
	if (route) params.set('route', route);
	return params;
}

// Nothing tells a page whether the app is installed: where it is not, the
// link does nothing (Safari says it can't open it), and what is on screen
// still says where to get it.
function addThisToolInTheApp() {
	isTryingToOpenTheApp = true;
	location.href = `einesdebutxaca://install?${thisToolForTheApp()}`;
}

// The page went out of sight after trying the link: most likely the app
// opened over it, and whoever comes back needs no dialog. Where the app opens
// beside the browser the page stays in sight, and so does the dialog.
document.addEventListener('visibilitychange', () => {
	if (document.visibilityState === 'hidden' && isTryingToOpenTheApp) {
		const animate = false;
		dialog.close(animate);
	}
});

function offerAppAndFailCallOnceClosed({ id, error }) {
	waitingForDialog.push({ id, error });
	if (!dialog.opened) dialog.open();
}

function failWaitingCalls() {
	for (const { id, error } of waitingForDialog.splice(0)) {
		tellFrame({ kind: 'result', id, error });
	}
}

function handleViewerMessage(message) {
	switch (message.kind) {
		case 'ready':
			document.title = message.name;
			toolFolder = message.tool;
			// Also after a reconnection: what the frame heard stopped with the
			// old socket, so the tool starts again, where the person was.
			showTool();
			return;
		case 'failed':
			stopShowingTool(`${words.failed}: ${message.reason}`);
			return;
		case 'linkLeadsNowhere':
			stopShowingTool(words.linkLeadsNowhere);
			return;
		case 'result':
			unanswered.delete(message.id);
			if (message.needsApp) offerAppAndFailCallOnceClosed(message);
			else tellFrame(message);
			return;
		case 'newOperations':
		case 'ephemeral':
			tellFrame(message);
			return;
	}
}

let reconnectIn = 1000;
// What the viewer closes the socket with once the tool has a newer version.
const NEWER_VERSION = 4000;
// And once the tool's link was reset.
const LINK_LEADS_NOWHERE = 4001;

function connect() {
	const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
	socket = new WebSocket(`${scheme}://${location.host}/__socket/${inviteCode}`);
	socket.addEventListener('open', () => (reconnectIn = 1000));
	socket.addEventListener('message', event =>
		handleViewerMessage(JSON.parse(event.data)),
	);
	socket.addEventListener('close', ({ code }) => {
		if (code === LINK_LEADS_NOWHERE) stopShowingTool(words.linkLeadsNowhere);
		if (isNothingToShow) return;
		// Its calls will never be answered on this socket.
		for (const id of unanswered) {
			tellFrame({ kind: 'result', id, error: words.reconnecting });
		}
		unanswered.clear();
		if (code === NEWER_VERSION) {
			connect();
			return;
		}
		showStatus(words.reconnecting);
		setTimeout(connect, reconnectIn);
		reconnectIn = Math.min(reconnectIn * 2, 30_000);
	});
}

function addressOf(route) {
	const path = route.startsWith('/') ? route : `/${route}`;
	return path === '/' ? '' : `#${path}`;
}

// A phone's browser has a share sheet; a computer's mostly doesn't, so the
// link is copied there.
async function share({ route, title }) {
	const url =
		typeof route === 'string'
			? `${location.origin}/${inviteCode}${addressOf(route)}`
			: location.href;
	if (navigator.share) {
		try {
			await navigator.share({
				url,
				...(typeof title === 'string' ? { title } : {}),
			});
		} catch (error) {
			if (error?.name !== 'AbortError') throw error;
		}
		return;
	}
	await navigator.clipboard.writeText(url);
	app.toast.show({ text: words.linkCopied, closeTimeout: 2000 });
}

function openOutsideLink(url) {
	const { protocol } = new URL(url);
	if (protocol !== 'https:' && protocol !== 'http:')
		throw new Error('only links to the web open outside the tool');
	if (!navigator.userActivation?.isActive)
		throw new Error('a link opens only when the person taps it');
	window.open(url, '_blank', 'noopener');
}

// What the page itself answers, without the viewer.
function answer(id, work) {
	new Promise(resolve => resolve(work())).then(
		() => tellFrame({ kind: 'result', id }),
		error =>
			tellFrame({
				kind: 'result',
				id,
				error: String(error?.message ?? error),
			}),
	);
}

window.addEventListener('message', event => {
	if (event.source !== frame.contentWindow || event.data?.toolApi !== true)
		return;
	const message = event.data;
	if (message.kind === 'call') {
		if (socket?.readyState !== WebSocket.OPEN) {
			tellFrame({ kind: 'result', id: message.id, error: words.reconnecting });
			return;
		}
		unanswered.add(message.id);
		socket.send(
			JSON.stringify({
				id: message.id,
				method: message.method,
				args: message.args,
			}),
		);
	}
	if (message.kind === 'share') answer(message.id, () => share(message));
	if (message.kind === 'outsideLink')
		answer(message.id, () => openOutsideLink(message.url));
	// The tool asks to offer the app, as a button that would write does.
	if (message.kind === 'offerApp' && !dialog.opened) dialog.open();
	if (message.kind === 'route' && typeof message.route === 'string') {
		// The address follows the tool, so sharing it shares where one is.
		history.replaceState(null, '', `/${inviteCode}${addressOf(message.route)}`);
	}
});

// Someone changed the address by hand: the tool opens where it now says.
// The tool's own moves replace the address, which tells no one.
window.addEventListener('hashchange', () => {
	if (toolFolder !== undefined && !isNothingToShow) showTool();
});

showStatus(words.opening);
connect();
