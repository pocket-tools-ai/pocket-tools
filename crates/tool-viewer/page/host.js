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
		reconnecting: 'S’ha perdut la connexió. Tornant-hi…',
		getApp: 'Obtén l’app',
		startsEmpty:
			'Comença buida, i serà teva. Per fer-la servir, descarrega’t Eines de Butxaca i torna a obrir aquest enllaç.',
		dialogTitle: 'Descarrega’t l’app',
		dialogText:
			'Aquesta eina es mostra en mode de només lectura.<br><br>Descarrega’t Eines de Butxaca per poder-hi interactuar.',
		notNow: 'Ara no',
		linkCopied: 'S’ha copiat l’enllaç',
	},
	en: {
		appName: 'pocket-tools',
		opening: 'Opening the tool…',
		failed: 'This tool can’t be shown',
		reconnecting: 'The connection was lost. Reconnecting…',
		getApp: 'Get the app',
		startsEmpty:
			'It starts empty, and it’s yours. To use it, download pocket-tools and open this link again.',
		dialogTitle: 'Download the app',
		dialogText:
			'This tool is shown read-only.<br><br>Download pocket-tools to interact with it.',
		notNow: 'Not now',
		linkCopied: 'Link copied',
	},
};
const words = navigator.language?.toLowerCase().startsWith('ca')
	? textsByLanguage.ca
	: textsByLanguage.en;
document.documentElement.lang = words === textsByLanguage.ca ? 'ca' : 'en';
document.title = words.appName;

const downloadPage = document.querySelector(
	'meta[name="download-page"]',
).content;
const frame = document.querySelector('iframe');
const status = document.querySelector('.status');
const emptyTool = document.querySelector('.empty-tool');
// As the app is set up, so its dialog looks the same: iOS on Apple's
// devices and Material elsewhere, light or dark as the system is.
const app = new Framework7({
	el: '#app',
	theme: 'auto',
	darkMode: 'auto',
	colors: { primary: '#1f2869' },
});
// From the tap that tries the app's link until the dialog closes.
let isTryingToOpenTheApp = false;
const dialog = app.dialog.create({
	title: words.dialogTitle,
	text: words.dialogText,
	buttons: [{ text: words.notNow }, { text: words.getApp, strong: true }],
	on: {
		closed: () => {
			isTryingToOpenTheApp = false;
			failWaitingCalls();
		},
	},
});
dialog.$el.attr('data-testid', 'needs-app-dialog');
const [notNow, getAppButton] = dialog.$el.find('.dialog-button');
notNow.dataset.testid = 'needs-app-close';
const getApp = linkToGetApp(`${getAppButton.className} get-app`);
getApp.addEventListener('click', () => dialog.close());
getAppButton.replaceWith(getApp);

// A link, not a button: opened where the browser opens links.
function linkToGetApp(className) {
	const link = document.createElement('a');
	// Framework7 keeps a link without `external` from opening.
	link.className = `external ${className}`;
	link.textContent = words.getApp;
	link.href = downloadPage;
	link.target = '_blank';
	link.rel = 'noopener';
	return link;
}

// The link is `/<bundle>`, its hash in base64url, and then, after a `#`,
// where inside the tool it points.
const bundle = location.pathname.split('/')[1];

/** Where in the tool the person is: what follows the `#` in the address. */
function currentRoute() {
	const route = location.hash.slice(1);
	return route === '' || route === '/' ? null : route;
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

function showEmptyTool({ name, icon }) {
	showStatus('');
	const image = document.createElement('img');
	image.src = `data:image/svg+xml,${encodeURIComponent(icon)}`;
	image.alt = '';
	const title = document.createElement('h1');
	title.textContent = name;
	const explanation = document.createElement('p');
	explanation.textContent = words.startsEmpty;
	emptyTool.append(
		image,
		title,
		explanation,
		linkToGetApp('button button-fill button-large button-round'),
	);
	emptyTool.hidden = false;
}

function linkToThisToolInTheApp() {
	const params = new URLSearchParams({ tool: bundle });
	const route = currentRoute();
	if (route) params.set('route', route);
	return `einesdebutxaca://install?${params}`;
}

// Nothing tells a page whether the app is installed: where it is not, the
// link does nothing (Safari says it can't open it) and the dialog, open
// behind it, says where to get it.
function openInTheAppIfInstalled() {
	// Only a tap may leave the browser, not a tool's code by itself.
	const wasTapped = navigator.userActivation?.isActive ?? true;
	if (!wasTapped) return;
	isTryingToOpenTheApp = true;
	location.href = linkToThisToolInTheApp();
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
			showStatus(`${words.failed}: ${message.reason}`);
			frame.hidden = true;
			isNothingToShow = true;
			return;
		case 'startsEmpty':
			document.title = message.name;
			isNothingToShow = true;
			showEmptyTool(message);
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

function connect() {
	const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
	socket = new WebSocket(`${scheme}://${location.host}/__socket/${bundle}`);
	socket.addEventListener('open', () => (reconnectIn = 1000));
	socket.addEventListener('message', event =>
		handleViewerMessage(JSON.parse(event.data)),
	);
	socket.addEventListener('close', ({ code }) => {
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
			? `${location.origin}/${bundle}${addressOf(route)}`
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
	if (message.kind === 'share') {
		share(message).then(
			() => tellFrame({ kind: 'result', id: message.id }),
			error =>
				tellFrame({
					kind: 'result',
					id: message.id,
					error: String(error?.message ?? error),
				}),
		);
	}
	// The tool asks to offer the app, as its bar to download it does.
	if (message.kind === 'offerApp' && !dialog.opened) {
		dialog.open();
		openInTheAppIfInstalled();
	}
	if (message.kind === 'route' && typeof message.route === 'string') {
		// The address follows the tool, so sharing it shares where one is.
		history.replaceState(null, '', `/${bundle}${addressOf(message.route)}`);
	}
});

// Someone changed the address by hand: the tool opens where it now says.
// The tool's own moves replace the address, which tells no one.
window.addEventListener('hashchange', () => {
	if (toolFolder !== undefined && !isNothingToShow) showTool();
});

showStatus(words.opening);
connect();
