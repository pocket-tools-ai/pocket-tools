/* global document, window, location, history, navigator, WebSocket, URLSearchParams, setTimeout */
// The page around a tool shown without the app. It does what the app does
// for a tool in its frame: passes on the tool's calls, here over a socket to
// the tool's node on the viewer, and tells the tool what it hears. A call
// only the app can make opens a dialog that offers the app, and once that
// is closed, the tool hears the call failed.

const said = {
	ca: {
		opening: 'Obrint l’eina…',
		failed: 'Aquesta eina no es pot mostrar',
		reconnecting: 'S’ha perdut la connexió. Tornant-hi…',
		strip: 'Aquí només pots mirar.',
		getApp: 'Obtén l’app',
		dialogTitle: 'Això es fa amb l’app',
		dialogText:
			'Aquí només pots mirar aquesta eina. Amb l’app Eines de Butxaca hi pots escriure, jugar i fer-la teva.',
		notNow: 'Ara no',
	},
	en: {
		opening: 'Opening the tool…',
		failed: 'This tool can’t be shown',
		reconnecting: 'The connection was lost. Reconnecting…',
		strip: 'Here you can only look.',
		getApp: 'Get the app',
		dialogTitle: 'This needs the app',
		dialogText:
			'Here you can only look at this tool. With the Eines de Butxaca app you can write in it, play, and make it your own.',
		notNow: 'Not now',
	},
};
const words = navigator.language?.toLowerCase().startsWith('ca')
	? said.ca
	: said.en;
document.documentElement.lang = words === said.ca ? 'ca' : 'en';

const appSite = document.querySelector('meta[name="app-site"]').content;
const frame = document.querySelector('iframe');
const status = document.querySelector('.status');
const dialog = document.querySelector('dialog');

document.querySelector('.strip-text').textContent = words.strip;
for (const link of document.querySelectorAll('.get-app')) {
	link.textContent = words.getApp;
	link.href = appSite;
}
document.querySelector('.dialog-title').textContent = words.dialogTitle;
document.querySelector('.dialog-text').textContent = words.dialogText;
document.querySelector('.not-now').textContent = words.notNow;
document
	.querySelector('.not-now')
	.addEventListener('click', () => dialog.close());

// The link is `/<bundle>`, and then, after a `#`, where inside the tool it
// points. Typed out by hand, a link may come in capitals.
const bundle = location.pathname.split('/')[1].toLowerCase();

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
// The viewer said the tool can't be shown: trying again shows nothing more.
let failed = false;

function tellFrame(message) {
	// A sandboxed frame has no origin of its own to name as the target.
	frame.contentWindow?.postMessage(message, '*');
}

function showTool() {
	// A frame loaded again starts its calls' ids again: what the last one
	// waited for is nobody's now.
	unanswered.clear();
	waitingForDialog.length = 0;
	const params = new URLSearchParams();
	const route = currentRoute();
	if (route) params.set('route', route);
	frame.src = `/__tool/${toolFolder}/index.html?${params}`;
	frame.hidden = false;
	showStatus('');
}

function needsApp({ id, error }) {
	waitingForDialog.push({ id, error });
	if (!dialog.open) dialog.showModal();
}

dialog.addEventListener('close', () => {
	for (const { id, error } of waitingForDialog.splice(0)) {
		tellFrame({ kind: 'result', id, error });
	}
});

function heard(message) {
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
			failed = true;
			return;
		case 'result':
			unanswered.delete(message.id);
			if (message.needsApp) needsApp(message);
			else tellFrame(message);
			return;
		case 'newOperations':
		case 'ephemeral':
			tellFrame(message);
			return;
	}
}

let reconnectIn = 1000;

function connect() {
	const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
	socket = new WebSocket(`${scheme}://${location.host}/__socket/${bundle}`);
	socket.addEventListener('open', () => (reconnectIn = 1000));
	socket.addEventListener('message', event => heard(JSON.parse(event.data)));
	socket.addEventListener('close', () => {
		if (failed) return;
		// Its calls will never be answered on this socket.
		for (const id of unanswered) {
			tellFrame({ kind: 'result', id, error: words.reconnecting });
		}
		unanswered.clear();
		showStatus(words.reconnecting);
		setTimeout(connect, reconnectIn);
		reconnectIn = Math.min(reconnectIn * 2, 30_000);
	});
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
	if (message.kind === 'route' && typeof message.route === 'string') {
		const route = message.route.startsWith('/')
			? message.route
			: `/${message.route}`;
		// The address follows the tool, so sharing it shares where one is.
		const after = route === '/' ? '' : `#${route}`;
		history.replaceState(null, '', `/${bundle}${after}`);
	}
});

// Someone changed the address by hand: the tool opens where it now says.
// The tool's own moves replace the address, which tells no one.
window.addEventListener('hashchange', () => {
	if (toolFolder !== undefined && !failed) showTool();
});

showStatus(words.opening);
connect();
