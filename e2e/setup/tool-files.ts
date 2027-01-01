import { execFileSync } from 'node:child_process';
import {
	cpSync,
	mkdirSync,
	readFileSync,
	renameSync,
	rmSync,
	writeFileSync,
} from 'node:fs';
import path from 'node:path';

const SHOPPING_LIST = path.join(
	import.meta.dirname,
	'..',
	'fixtures',
	'shopping-list',
);
const SHARED_LIST = path.join(
	import.meta.dirname,
	'..',
	'fixtures',
	'shared-list',
);

function write(tool: string, file: string, content: string) {
	mkdirSync(path.dirname(path.join(tool, file)), { recursive: true });
	writeFileSync(path.join(tool, file), content);
}

function replace(tool: string, file: string, old: string, replacement: string) {
	const content = readFileSync(path.join(tool, file), 'utf8');
	write(tool, file, content.replace(old, replacement));
}

// Where each of a tool's files is, as crates/tool/src/bundle/layout.rs has it.
export const ui = (file: string) => `ui/${file}`;
const rules = (file: string) => `rules/topics/${file}`;
const notification = (file: string) => `notifications/${file}`;

function rename(tool: string, name: string) {
	replace(tool, 'manifest.json', 'Compra', name);
	replace(tool, ui('index.html'), 'Compra', name);
}

const VIEWABLE_PAGE = `<!doctype html>
<html>
	<head>
		<meta charset="utf-8" />
		<title>Compra</title>
		<script type="module" src="app.js"></script>
	</head>
	<body>
		<main id="list">
			<ul id="items"></ul>
			<button id="add" type="button">Afegeix pa</button>
			<p id="error"></p>
			<a id="recipe" href="http://localhost:9/recepta">Recepta</a>
		</main>
		<main id="detail" hidden>
			<button id="back" type="button">Enrere</button>
			<h1 id="item-title"></h1>
		</main>
	</body>
</html>
`;

const VIEWABLE_SCRIPT = `import { mutate, query, showingRoute } from './__api.js';

let route = new URLSearchParams(location.search).get('route') ?? '/';
let texts = [];

function draw() {
	const item = route.match(/^\\/item\\/([^/]+)\\/$/);
	document.getElementById('list').hidden = Boolean(item);
	document.getElementById('detail').hidden = !item;
	if (item) document.getElementById('item-title').textContent = decodeURIComponent(item[1]);
	document.getElementById('items').replaceChildren(
		...texts.map(text => {
			const row = document.createElement('li');
			const open = document.createElement('button');
			open.type = 'button';
			open.className = 'item';
			open.textContent = text;
			open.addEventListener('click', () => go(\`/item/\${encodeURIComponent(text)}/\`));
			row.append(open);
			return row;
		}),
	);
}

function go(to) {
	route = to;
	showingRoute(to);
	draw();
}

query('texts').subscribe(read => {
	texts = read;
	draw();
});
document.getElementById('back').addEventListener('click', () => go('/'));
document.getElementById('add').addEventListener('click', () => {
	mutate('add-item', { text: 'pa' })
		.then(() => (document.getElementById('error').textContent = ''))
		.catch(error => (document.getElementById('error').textContent = error.message));
});
draw();
`;

const definition = (
	name: string,
	title: string,
	annotations: Record<string, boolean>,
) =>
	JSON.stringify({
		name,
		title,
		description: title,
		inputSchema: { type: 'object' },
		outputSchema: { type: 'object' },
		annotations,
	});
const LISTED_ITEMS = definition('listed-items', 'Què hi ha a la llista', {
	readOnlyHint: true,
});
const NEW_ITEM = definition('new-item', 'Afegir a la llista', {
	destructiveHint: false,
});

/** Of a query or a mutation of its own page. */
const internal = (name: string) =>
	JSON.stringify({
		name,
		inputSchema: { type: 'object' },
		outputSchema: {},
	});

function writeCode(
	tool: string,
	folder: string,
	definition: string,
	script: string,
) {
	write(tool, `${folder}/definition.json`, definition);
	write(tool, `${folder}/index.js`, script);
}

function writeInternal(tool: string, folder: string, script: string) {
	writeCode(tool, folder, internal(path.basename(folder)), script);
}

/** For the person's other tools too. */
function writeExported(
	tool: string,
	folder: string,
	definition: string,
	script: string,
) {
	writeCode(tool, folder, definition, script);
	const manifest = JSON.parse(
		readFileSync(path.join(tool, 'manifest.json'), 'utf8'),
	);
	const field = folder.startsWith('queries/')
		? 'exportedQueries'
		: 'exportedMutations';
	manifest[field] = [...(manifest[field] ?? []), path.basename(folder)];
	write(tool, 'manifest.json', JSON.stringify(manifest));
}

/** For `setup/tool-api.ts` to read and write in any tool. */
function writeForTests(tool: string) {
	const calls = (kind: string) =>
		`export function ${kind}({ method, args }, ctx) {\n\treturn ctx[method](...args) ?? null;\n}\n`;
	writeInternal(tool, 'queries/for-tests', calls('query'));
	writeInternal(tool, 'mutations/for-tests', calls('mutate'));
}

const TEXTS_SCRIPT = `export function query(input, ctx) {
	return ctx
		.operationsInOrder(ctx.topic('items'))
		.filter(op => op.type === 'add-item')
		.map(op => op.payload.text);
}
`;

const ADD_TEXT_SCRIPT = `export function mutate({ text }, ctx) {
	ctx.createOperation(ctx.topic('items'), 'add-item', { text });
	return null;
}
`;

const LIST_ITEMS_SCRIPT = `export function query(input, ctx) {
	return { items: ctx.operationsInOrder(ctx.topic('items')).map(op => op.payload.text) };
}
`;

const ADD_ITEM_SCRIPT = `export function mutate({ text }, ctx) {
	ctx.createOperation(ctx.topic('items'), 'add-item', { text });
	return {};
}
`;

const ASKING_PAGE = `<!doctype html>
<meta charset="utf-8" />
<title>Receptes</title>
<button id="add" type="button">Afegeix pa a la llista</button>
<button id="read" type="button">Què hi ha a la llista?</button>
<p id="answered"></p>
<script type="module" src="app.js"></script>
`;

const READ_LISTS_SCRIPT = `export function query(input, ctx) {
	return ctx.queryTools('listed-items', {}).flatMap(({ output }) => output.items);
}
`;

const ADD_TO_LIST_SCRIPT = `export function mutate(input, ctx) {
	return ctx.mutateTool('new-item', input);
}
`;

const ASKING_SCRIPT = `import { get, mutate, query } from './__api.js';

function show(asking) {
	asking
		.catch(error => error.message)
		.then(said => (document.getElementById('answered').textContent = said));
}
document.getElementById('add').addEventListener('click', () => {
	show(mutate('add-to-list', { text: 'pa' }).then(() => 'Fet'));
});
document.getElementById('read').addEventListener('click', () => {
	show(get(query('read-lists')).then(items => items.join(', ')));
});
`;

const EXPORT_ITEMS = definition(
	'export-items',
	'Portar la llista a una còpia',
	{
		readOnlyHint: true,
	},
);

const IMPORTING_PAGE = `<!doctype html>
<meta charset="utf-8" />
<title>Compra</title>
<button id="add" type="button">Afegeix pa</button>
<button id="import" type="button" hidden>Importa</button>
<p id="items"></p>
<script type="module" src="app.js"></script>
`;

const IMPORT_SCRIPT = `export function mutate({ original }, ctx) {
	const { items } = ctx.queryTool('export-items', {}, { tool: original });
	for (const text of items) ctx.createOperation(ctx.topic('items'), 'add-item', { text });
	return null;
}
`;

const IMPORTING_SCRIPT = `import { clonedFrom, mutate, query } from './__api.js';

query('texts').subscribe(texts => {
	document.getElementById('items').textContent = texts.join(', ') || 'Buida';
});
document.getElementById('add').addEventListener('click', () => mutate('add-item', { text: 'pa' }));

const original = await clonedFrom();
const importing = document.getElementById('import');
importing.hidden = !original;
importing.addEventListener('click', () => mutate('import', { original }));
`;

const LISTENING_PAGE = `<!doctype html>
<html>
	<head>
		<meta charset="utf-8" />
		<script type="module" src="app.js"></script>
	</head>
	<body>
		<button id="listen" type="button">Escolta</button>
		<button id="sneak" type="button">Escolta sense dir-ho</button>
		<p id="heard"></p>
	</body>
</html>
`;

const LISTENING_SCRIPT = `import './__api.js';

const microphones = navigator.mediaDevices;
// As the browser has it, before the tool API wraps it.
const unwrapped = Object.getPrototypeOf(microphones).getUserMedia.bind(microphones);

async function show(listening) {
	const heard = document.getElementById('heard');
	heard.textContent = '';
	try {
		const stream = await listening;
		heard.textContent = stream.getAudioTracks()[0].readyState;
		for (const track of stream.getTracks()) track.stop();
	} catch (error) {
		heard.textContent = error.name + ': ' + error.message;
	}
}
document.getElementById('listen').addEventListener('click', () => show(microphones.getUserMedia({ audio: true })));
document.getElementById('sneak').addEventListener('click', () => show(unwrapped({ audio: true })));
`;

const LINKING_PAGE = `<!doctype html>
<meta charset="utf-8" />
<a id="song" href="https://www.youtube.com/watch?v=abc">Escolta-la</a>
<button id="lyrics" type="button">Lletra</button>
<script type="module" src="app.js"></script>
`;

const LINKING_SCRIPT = `document.getElementById('lyrics').addEventListener('click', () => {
	window.open('https://lyrics.example.com/song');
});
`;

const CONNECTING_PAGE = `<!doctype html>
<html>
	<head>
		<meta charset="utf-8" />
		<script type="module" src="app.js"></script>
	</head>
	<body>
		<button id="publish" type="button">Publica</button>
		<button id="abandon" type="button">Publica si no triga</button>
		<button id="search" type="button">Busca a tot arreu</button>
		<button id="unlisted" type="button">Vés on no toca</button>
		<button id="ownFile" type="button">Llegeix un fitxer seu</button>
		<button id="sneak" type="button">Connecta sense dir-ho</button>
		<p id="answer"></p>
	</body>
</html>
`;

// It never loads the tool API: neither would a library.
const CONNECTING_SCRIPT = `const said = async response => response.status + ' ' + (await response.text());
const publish = () =>
	fetch('https://songs.example.net/songs?lang=ca', {
		method: 'POST',
		headers: { 'content-type': 'application/json', authorization: 'Bearer meva' },
		body: JSON.stringify({ title: 'Cançó' }),
	}).then(said);
const search = async () => {
	const domains = ['chords.example.org', 'lyrics.example.com'];
	const found = await Promise.allSettled(
		domains.map(domain => fetch('https://' + domain + '/song').then(said)),
	);
	return found.map(({ value }) => value ?? 'refused').join(' | ');
};
const abandon = () =>
	fetch('https://songs.example.net/abandoned', {
		method: 'POST',
		signal: AbortSignal.timeout(500),
	}).then(said);
const actions = {
	publish,
	abandon,
	search,
	unlisted: () => fetch('https://elsewhere.example.net/').then(said),
	ownFile: () => fetch('./own-file.json').then(said),
	sneak: () =>
		new Promise((resolve, reject) => {
			const request = new XMLHttpRequest();
			request.onload = () => resolve('it got out');
			request.onerror = () => reject(new Error('blocked'));
			request.open('GET', 'https://songs.example.net/');
			request.send();
		}),
};
for (const [id, act] of Object.entries(actions))
	document.getElementById(id).addEventListener('click', async () => {
		const answer = document.getElementById('answer');
		answer.textContent = '';
		answer.textContent = await act().catch(error => 'failed: ' + error.message);
	});
`;

const FRAMING_PAGE = `<!doctype html>
<html>
	<head>
		<meta charset="utf-8" />
		<script type="module" src="app.js"></script>
		<style>
			iframe { display: block; width: 320px; height: 180px; border: 0; }
		</style>
	</head>
	<body>
		<button id="song" type="button">Mostra la cançó</button>
		<button id="abandon" type="button">Mostra-la i treu-la</button>
		<button id="another" type="button">Mostra'n una altra</button>
		<button id="unlisted" type="button">Mostra el que no toca</button>
		<button id="request" type="button">Demana-hi la lletra</button>
		<p id="answer"></p>
		<div id="player"></div>
	</body>
</html>
`;

// The frame is put as any page does, from HTML and then by changing its `src`.
const FRAMING_SCRIPT = `const player = document.getElementById('player');
const answer = document.getElementById('answer');
player.addEventListener(
	'externalpagerefused',
	({ detail }) => (answer.textContent = 'refused: ' + detail.message),
	true,
);
const actions = {
	song: () => (player.innerHTML = '<iframe src="https://videos.example.org/pages/song?start=3&loop=1"></iframe>'),
	abandon: () => {
		actions.song();
		setTimeout(() => {
			player.querySelector('iframe').src = 'about:blank';
			answer.textContent = 'taken back';
		}, 500);
	},
	another: () => (player.querySelector('iframe').src = 'https://videos.example.org/pages/another'),
	unlisted: () => (player.innerHTML = '<iframe src="https://elsewhere.example.net/pages/unlisted"></iframe>'),
	request: async () => {
		const response = await fetch('https://videos.example.org/lyrics');
		answer.textContent = await response.text();
	},
};
for (const [id, act] of Object.entries(actions))
	document.getElementById(id).addEventListener('click', () => {
		answer.textContent = '';
		act();
	});
`;

const IDENTITY = readFileSync(
	path.join(
		import.meta.dirname,
		'../../identity/queries/identity/definition.json',
	),
	'utf8',
);

const FAILING_PAGE = `<!doctype html>
<meta charset="utf-8" />
<title>Espatllada</title>
<button id="fail" type="button">Falla</button>
<script type="module" src="app.js"></script>
`;

const FAILING_SCRIPT = `document.getElementById('fail').addEventListener('click', () => {
	missingFunction();
});
`;

const GREETING_PAGE = `<!doctype html>
<meta charset="utf-8" />
<title>Salutació</title>
<button id="greet" type="button">Saluda'm</button>
<p id="answered"></p>
<script type="module" src="app.js"></script>
`;

const WHO_AM_I_SCRIPT = `export function query(input, ctx) {
	return ctx.queryTool('identity', {}).name;
}
`;

const GREETING_SCRIPT = `import { get, query } from './__api.js';

document.getElementById('greet').addEventListener('click', async () => {
	const answered = document.getElementById('answered');
	answered.textContent = '';
	answered.textContent = await get(query('who-am-i')).then(name => 'Hola, ' + name, () => 'Hola');
});
`;

/** For an app that no longer takes `externalDomains`. */
export const OLD_FIELD =
	', "externalDomains": { "songs.example.net": "trobar cançons" }';

/** Each starts as a copy of the shopping list. */
const CHANGES = {
	'shopping-list': () => {},
	'broken-list': tool => {
		rename(tool, 'Trencada');
		// Not JavaScript: the parenthesis never closes.
		write(
			tool,
			rules('items/ops/add-item/validate.js'),
			'export function validate(op {\n\treturn true;\n}\n',
		);
	},
	'notifying-list': tool => {
		rename(tool, 'Compra avisadora');
		write(
			tool,
			notification('items/add-item.js'),
			"export function notify(op) {\n\tconst route = op.payload.text === 'pa' ? undefined : '/llista';\n\treturn { title: 'Compra', body: op.payload.text, route };\n}\n",
		);
	},
	'secret-lists': tool => {
		rename(tool, 'Llistes secretes');
		// Beside the shopping list's tile in the launcher's screenshots.
		replace(tool, 'icon.svg', '#3a6', '#7a3');
		renameSync(
			path.join(tool, rules('items')),
			path.join(tool, rules('lists')),
		);
		write(tool, rules('lists/topic.json'), '{ "private": true }\n');
		write(
			tool,
			rules('lists/ephemeral/typing/schema.json'),
			JSON.stringify({
				type: 'object',
				required: ['text'],
				properties: { text: { type: 'string', maxLength: 200 } },
			}),
		);
	},
	'viewable-list': tool => {
		write(tool, ui('index.html'), VIEWABLE_PAGE);
		write(tool, ui('app.js'), VIEWABLE_SCRIPT);
		writeInternal(tool, 'queries/texts', TEXTS_SCRIPT);
		writeInternal(tool, 'mutations/add-item', ADD_TEXT_SCRIPT);
	},
	'list-with-an-old-field': tool => {
		CHANGES['viewable-list'](tool);
		write(
			tool,
			'manifest.json',
			`{ "name": "Compra", "icon": "icon.svg"${OLD_FIELD} }`,
		);
	},
	'answering-list': tool => {
		writeExported(
			tool,
			'queries/listed-items',
			LISTED_ITEMS,
			LIST_ITEMS_SCRIPT,
		);
		writeExported(tool, 'mutations/new-item', NEW_ITEM, ADD_ITEM_SCRIPT);
	},
	'importing-list': tool => {
		writeExported(
			tool,
			'queries/export-items',
			EXPORT_ITEMS,
			LIST_ITEMS_SCRIPT,
		);
		writeInternal(tool, 'queries/texts', TEXTS_SCRIPT);
		writeInternal(tool, 'mutations/add-item', ADD_TEXT_SCRIPT);
		writeInternal(tool, 'mutations/import', IMPORT_SCRIPT);
		write(
			tool,
			'mutations/import/external-queries/export-items.json',
			EXPORT_ITEMS,
		);
		write(tool, ui('index.html'), IMPORTING_PAGE);
		write(tool, ui('app.js'), IMPORTING_SCRIPT);
	},
	'answering-pantry': tool => {
		rename(tool, 'Rebost');
		writeExported(
			tool,
			'queries/listed-items',
			LISTED_ITEMS,
			LIST_ITEMS_SCRIPT,
		);
	},
	'asking-recipes': tool => {
		rename(tool, 'Receptes');
		writeInternal(tool, 'queries/read-lists', READ_LISTS_SCRIPT);
		write(
			tool,
			'queries/read-lists/external-queries/listed-items.json',
			LISTED_ITEMS,
		);
		writeInternal(tool, 'mutations/add-to-list', ADD_TO_LIST_SCRIPT);
		write(
			tool,
			'mutations/add-to-list/external-mutations/new-item.json',
			NEW_ITEM,
		);
		write(tool, ui('index.html'), ASKING_PAGE);
		write(tool, ui('app.js'), ASKING_SCRIPT);
	},
	listening: tool => {
		rename(tool, 'Escolta');
		write(tool, ui('index.html'), LISTENING_PAGE);
		write(tool, ui('app.js'), LISTENING_SCRIPT);
	},
	linking: tool => {
		rename(tool, 'Cançoner');
		write(tool, ui('index.html'), LINKING_PAGE);
		write(tool, ui('app.js'), LINKING_SCRIPT);
	},
	connecting: tool => {
		rename(tool, 'Cançoner');
		const manifest = JSON.parse(
			readFileSync(path.join(tool, 'manifest.json'), 'utf8'),
		);
		manifest.externalDomains = {
			'songs.example.net': 'publicar les teves cançons',
			'chords.example.org': 'trobar els acords',
			'lyrics.example.com': 'trobar la lletra',
		};
		write(tool, 'manifest.json', JSON.stringify(manifest));
		write(tool, ui('index.html'), CONNECTING_PAGE);
		write(tool, ui('app.js'), CONNECTING_SCRIPT);
		write(tool, ui('own-file.json'), '"meu"');
	},
	framing: tool => {
		rename(tool, 'Karaoke');
		const manifest = JSON.parse(
			readFileSync(path.join(tool, 'manifest.json'), 'utf8'),
		);
		manifest.externalDomains = {
			'videos.example.org': 'veure els vídeos de les cançons',
		};
		write(tool, 'manifest.json', JSON.stringify(manifest));
		write(tool, ui('index.html'), FRAMING_PAGE);
		write(tool, ui('app.js'), FRAMING_SCRIPT);
	},
	failing: tool => {
		rename(tool, 'Espatllada');
		write(tool, ui('index.html'), FAILING_PAGE);
		write(tool, ui('app.js'), FAILING_SCRIPT);
	},
	greeting: tool => {
		rename(tool, 'Salutació');
		writeInternal(tool, 'queries/who-am-i', WHO_AM_I_SCRIPT);
		write(tool, 'queries/who-am-i/external-queries/identity.json', IDENTITY);
		write(tool, ui('index.html'), GREETING_PAGE);
		write(tool, ui('app.js'), GREETING_SCRIPT);
	},
} satisfies Record<string, (tool: string) => void>;

export type FixtureTool = keyof typeof CHANGES;

function zipped(folder: string, file: string): string {
	execFileSync('zip', ['-q', '-X', '-r', file, '.'], { cwd: folder });
	return file;
}

export function toolFile(name: FixtureTool, dir: string): string {
	const tool = path.join(dir, `${name}-files`);
	// A copy left by an earlier call would keep what this one renames.
	rmSync(tool, { recursive: true, force: true });
	cpSync(SHOPPING_LIST, tool, { recursive: true });
	CHANGES[name](tool);
	writeForTests(tool);
	return zipped(tool, path.join(dir, `${name}.tool`));
}

export function sharedListFile(dir: string): string {
	return zipped(SHARED_LIST, path.join(dir, 'shared-list.tool'));
}
