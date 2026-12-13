import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';

import type { ToolApiForTests } from '../../ui/src/lib/e2e.ts';
import { type App, UI_TIMEOUT } from './app.ts';
import type { Mailbox } from './mailbox.ts';

/** Syncing goes through the mailbox, which is polled. */
export const SYNC_TIMEOUT = 60_000;

declare global {
	interface Window {
		toolApiForTests: ToolApiForTests;
	}
}

type ShoppingListPayload = { text: string };

export async function openToolMenu(app: App) {
	// The WebDriver server's right click sends no contextmenu event, which is
	// what a right click opens the menu with.
	const tile = await app.$('tool-tile');
	await app.browser.execute(
		tile =>
			tile.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true })),
		tile,
	);
}

type ToolAction = 'delete' | 'share' | 'edit' | 'change-requests';

// The WebDriver server clicks the element itself, and a menu item is tapped
// on its link.
export const toolMenuItem = (app: App, action: ToolAction) =>
	app.browser.$(`[data-testid="tool-menu-${action}"] .item-link`);

/** What a right click on the tool offers, in a menu over its tile. */
export async function toolAction(app: App, action: ToolAction) {
	await openToolMenu(app);
	await toolMenuItem(app, action).click();
}

export function dialog(app: App) {
	return app.browser.$('.dialog.modal-in');
}

const LAUNCHER_WINDOW = 'main';

export async function toolWindow(app: App) {
	const windows = await app.browser.getWindowHandles();
	return windows.find(window => window.startsWith('tool-'));
}

/** Waits for the tool to show in its own window, as on a desktop, and goes
 * back to driving the launcher's. */
export async function untilToolShown(app: App, timeout = UI_TIMEOUT) {
	await app.browser.waitUntil(
		async () => (await toolWindow(app)) !== undefined,
		{ timeout, timeoutMsg: 'the tool never got its window' },
	);
	await app.browser.switchToWindow((await toolWindow(app))!);
	await app.$('tool-frame').waitForDisplayed({ timeout });
	await app.browser.switchToWindow(LAUNCHER_WINDOW);
}

/** As a person closes the tool's window. */
export async function leaveTool(app: App) {
	await app.browser.switchToWindow((await toolWindow(app))!);
	await app.browser.closeWindow();
	await app.browser.switchToWindow(LAUNCHER_WINDOW);
	await app.browser.waitUntil(
		async () => (await toolWindow(app)) === undefined,
		{ timeoutMsg: "the tool's window never closed" },
	);
}

export async function openTool(app: App) {
	await app.$('tool-tile').click();
	await untilToolShown(app);
}

/** Calls the tool API of the app's only tool, as the tool itself would. */
export async function callTool(
	app: App,
	method: string,
	...args: unknown[]
): Promise<unknown> {
	return app.browser.execute(
		async (method, args) => window.toolApiForTests.call(method, args),
		method,
		args,
	);
}

export async function topicRef(app: App, topicType: string, key = '') {
	return (await callTool(app, 'topic', topicType, key)) as string;
}

export async function addItem(app: App, topicId: string, text: string) {
	await callTool(app, 'createOperation', topicId, 'add-item', { text });
}

/** Every item's text in the topic, by anyone, sorted. */
export async function texts(app: App, topicId: string): Promise<string[]> {
	return app.browser.execute(
		topicId =>
			window.toolApiForTests
				.logs(topicId)
				.flatMap(log => log.ops)
				.filter(op => op.type === 'add-item')
				.map(op => (op.payload as ShoppingListPayload).text)
				.sort(),
		topicId,
	);
}

export async function untilTexts(
	app: App,
	topicId: string,
	expected: string[],
	timeout = SYNC_TIMEOUT,
) {
	await app.browser.waitUntil(
		async () =>
			JSON.stringify(await texts(app, topicId)) === JSON.stringify(expected),
		{ timeout, timeoutMsg: `the tool never showed ${expected.join(', ')}` },
	);
}

/** Sends a short-lived message from `from` until `to` hears it: they reach
 * only peers already connected, which takes a moment after opening. */
export async function untilHeard(
	from: App,
	to: App,
	topicId: string,
	text: string,
	timeout = SYNC_TIMEOUT,
) {
	await to.browser.waitUntil(
		async () => {
			await callTool(from, 'sendEphemeral', topicId, 'typing', { text });
			const heard = await to.browser.execute(() =>
				window.toolApiForTests.ephemeral(),
			);
			return heard.find(
				message =>
					message.topicId === topicId &&
					(message.payload as ShoppingListPayload).text === text,
			);
		},
		{ timeout, interval: 500, timeoutMsg: `"${text}" was never heard` },
	);
}

export async function members(app: App, topicId: string) {
	return app.browser.execute(
		topicId => window.toolApiForTests.members(topicId),
		topicId,
	);
}

export async function untilMembers(
	app: App,
	topicId: string,
	count: number,
	timeout = SYNC_TIMEOUT,
) {
	await app.browser.waitUntil(
		async () => (await members(app, topicId)).length === count,
		{ timeout, timeoutMsg: `the topic never had ${count} members` },
	);
}

/** Says yes when the app asks whether to install a shared tool. Someone's
 * tool is only offered once its author's versions arrived, through the
 * mailbox. */
export async function agreeToInstall(app: App, timeout = UI_TIMEOUT) {
	// The checking dialog may still be fading out.
	const buttons = () =>
		app.browser.$$('.install-dialog.modal-in:not(.modal-out) .dialog-button');
	await app.browser.waitUntil(async () => (await buttons().length) === 2, {
		timeout,
		timeoutMsg: 'the app never asked whether to install the tool',
	});
	await buttons()[1].click();
}

/** Zips the fixture into `<dir>/<name>.tool`, as an agent publishes a tool,
 * and returns the file's path. */
export function toolFile(name: string, dir: string): string {
	const file = path.join(dir, `${name}.tool`);
	execFileSync('zip', ['-q', '-X', '-r', file, '.'], {
		cwd: path.join(import.meta.dirname, '..', 'fixtures', name),
	});
	return file;
}

/** The link to the app's tool, as sharing it from the launcher gives it and
 * as a desktop app gets it: the web link opens the website, which hands the
 * app its own kind of link. */
export async function sharedLink(app: App): Promise<string> {
	const webLink = await app.browser.execute(() =>
		window.toolApiForTests.shareLink(),
	);
	return `einesdebutxaca://install${new URL(webLink).search}`;
}

/** Hands the fixture's files to the mailbox as a bundle, an iroh-blobs
 * collection, and returns the link to it. Whoever installs it first makes it
 * their own tool: anyone else joins it through the link they share. */
export async function linkTo(mailbox: Mailbox, name: string): Promise<string> {
	const root = path.join(import.meta.dirname, '..', 'fixtures', name);
	const files = (readdirSync(root, { recursive: true }) as string[])
		.map(file => file.split(path.sep).join('/'))
		.filter(file => statSync(path.join(root, file)).isFile())
		.sort();
	const upload = async (bytes: Uint8Array) => {
		const response = await fetch(`${mailbox.url}/blobs/upload`, {
			method: 'POST',
			body: bytes,
		});
		if (!response.ok)
			throw new Error(`the mailbox did not take ${name}: ${response.status}`);
		return ((await response.json()) as { hash: string }).hash;
	};
	const hashes: string[] = [];
	for (const file of files) {
		hashes.push(await upload(readFileSync(path.join(root, file))));
	}
	// The collection's names, as iroh-blobs writes them with postcard: its
	// header, then each name after its length.
	const names = [
		Buffer.from('CollectionV0.'),
		varint(files.length),
		...files.flatMap(file => [
			varint(Buffer.byteLength(file)),
			Buffer.from(file),
		]),
	];
	const meta = await upload(Buffer.concat(names));
	const links = Buffer.concat(
		[meta, ...hashes].map(hash => Buffer.from(hash, 'hex')),
	);
	return `einesdebutxaca://install?tool=${await upload(links)}`;
}

function varint(value: number): Buffer {
	const bytes: number[] = [];
	do {
		let byte = value & 0x7f;
		value >>>= 7;
		if (value > 0) byte |= 0x80;
		bytes.push(byte);
	} while (value > 0);
	return Buffer.from(bytes);
}
