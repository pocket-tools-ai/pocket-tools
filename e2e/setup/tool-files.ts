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
const TEMPLATES = path.join(import.meta.dirname, '..', '..', 'templates');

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
		</main>
		<main id="detail" hidden>
			<button id="back" type="button">Enrere</button>
			<h1 id="item-title"></h1>
		</main>
	</body>
</html>
`;

const VIEWABLE_SCRIPT = `import { createOperation, showingRoute, topic, topicLogs } from './__api.js';

const items = await topic('items');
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

topicLogs(items, (_logs, ops) => {
	texts = ops.filter(op => op.type === 'add-item').map(op => op.payload.text);
	draw();
});
document.getElementById('back').addEventListener('click', () => go('/'));
document.getElementById('add').addEventListener('click', () => {
	createOperation(items, 'add-item', { text: 'pa' })
		.then(() => (document.getElementById('error').textContent = ''))
		.catch(error => (document.getElementById('error').textContent = error.message));
});
draw();
`;

/** What each fixture tool changes in a copy of the shopping list's files,
 * the only fixture tool kept whole. */
const CHANGES = {
	'shopping-list': () => {},
	'broken-list': tool => {
		// Not JavaScript: the parenthesis never closes.
		write(
			tool,
			rules('items/ops/add-item/validate.js'),
			'export function validate(op {\n\treturn true;\n}\n',
		);
	},
	'notifying-list': tool => {
		// Tells everyone else what was added, opening at the tool's start for
		// bread and on a page of its own for anything else.
		write(
			tool,
			notification('items/add-item.js'),
			"export function notify(op) {\n\tconst route = op.payload.text === 'pa' ? undefined : '/llista';\n\treturn { title: 'Compra', body: op.payload.text, route };\n}\n",
		);
	},
	'secret-lists': tool => {
		// Beside the shopping list's tile in the launcher's screenshots.
		replace(tool, ui('icon.svg'), '#3a6', '#7a3');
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
	// A list that draws its items and has a screen for each, to be shown
	// from its link on the web.
	'viewable-list': tool => {
		write(tool, ui('index.html'), VIEWABLE_PAGE);
		write(tool, ui('app.js'), VIEWABLE_SCRIPT);
	},
} satisfies Record<string, (tool: string) => void>;

export type FixtureTool = keyof typeof CHANGES;

/** What each is installed as: a tool nobody made yet is called as its file
 * is, unless whoever installs it types another name. */
const NAMES: Record<FixtureTool, string> = {
	'shopping-list': 'Compra',
	'broken-list': 'Trencada',
	'notifying-list': 'Compra avisadora',
	'secret-lists': 'Llistes secretes',
	'viewable-list': 'Compra',
};

/** Zips `folder` into `<dir>/<of>/<name>.tool`, as an agent publishes a
 * tool, and returns the file's path. */
function zipped(folder: string, dir: string, of: string, name: string): string {
	mkdirSync(path.join(dir, of), { recursive: true });
	const file = path.join(dir, of, `${name}.tool`);
	execFileSync('zip', ['-q', '-X', '-r', file, '.'], { cwd: folder });
	return file;
}

/** The fixture tool as a `.tool` file somewhere in `dir`. */
export function toolFile(name: FixtureTool, dir: string): string {
	const tool = path.join(dir, `${name}-files`);
	// A copy left by an earlier call would keep what this one renames.
	rmSync(tool, { recursive: true, force: true });
	cpSync(SHOPPING_LIST, tool, { recursive: true });
	CHANGES[name](tool);
	return zipped(tool, dir, name, NAMES[name]);
}

/** A template as it is, as a `.tool` file somewhere in `dir`. */
export function templateFile(name: string, dir: string): string {
	return zipped(path.join(TEMPLATES, name), dir, 'templates', name);
}
