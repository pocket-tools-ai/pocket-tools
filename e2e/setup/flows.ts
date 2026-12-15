import { execFileSync } from 'node:child_process';
import path from 'node:path';

import type { ToolApiForTests } from '../../ui/src/lib/e2e.ts';
import { type App, UI_TIMEOUT } from './app.ts';

/** Syncing goes through the relay, which is polled. */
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

type ToolAction = 'delete' | 'share' | 'edit' | 'manage';

// The WebDriver server clicks the element itself, and a menu item is tapped
// on its link.
export const toolMenuItem = (app: App, action: ToolAction) =>
	app.browser.$(`[data-testid="tool-menu-${action}"] .item-link`);

/** What a right click on the tool offers, in a menu over its tile. */
export async function toolAction(app: App, action: ToolAction) {
	await openToolMenu(app);
	await toolMenuItem(app, action).click();
}

/** Taps the arrow at the top of the page, as a person does: the app keeps
 * no browser history, so the driver's own back goes nowhere. */
export async function goBack(app: App) {
	await app.browser.$('.page-current .navbar .back').click();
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
	await callTool(app, 'createOperation', topicId, 'add-item', { text }, { blobs: [] });
}

/** Every item's text in the topic, by anyone, sorted. */
export async function texts(app: App, topicId: string): Promise<string[]> {
	return app.browser.execute(
		async topicId =>
			(await window.toolApiForTests.ops(topicId))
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
 * relay. */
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

function zipped(folder: string, file: string): string {
	execFileSync('zip', ['-q', '-X', '-r', file, '.'], { cwd: folder });
	return file;
}

/** Zips the fixture into `<dir>/<name>.tool`, as an agent publishes a tool,
 * and returns the file's path. */
export function toolFile(name: string, dir: string): string {
	return zipped(
		path.join(import.meta.dirname, '..', 'fixtures', name),
		path.join(dir, `${name}.tool`),
	);
}

/** A template as it is, zipped into `<dir>/template-<name>.tool`. */
export function templateFile(name: string, dir: string): string {
	return zipped(
		path.join(import.meta.dirname, '..', '..', 'templates', name),
		path.join(dir, `template-${name}.tool`),
	);
}

/** Does `use` inside the tool itself, as a person touching its screen, and
 * goes back to driving the launcher's window. */
export async function inTool<T>(app: App, use: () => Promise<T>): Promise<T> {
	await app.browser.switchToWindow((await toolWindow(app))!);
	await app.browser.switchFrame(app.$('tool-frame'));
	try {
		return await use();
	} finally {
		await app.browser.switchFrame(null);
		await app.browser.switchToWindow(LAUNCHER_WINDOW);
	}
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
