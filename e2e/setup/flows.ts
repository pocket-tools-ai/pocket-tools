import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';

import type { App } from './app.ts';

/** Syncing goes through the mailbox, which is polled. */
export const SYNC_TIMEOUT = 60_000;

interface ToolApiForTests {
	toolIds(): string[];
	call(toolId: string, method: string, args: unknown[]): Promise<unknown>;
	logs(
		toolId: string,
		topicId: string,
	): { author: string; ops: { type: string; payload: { text: string } }[] }[];
	members(
		toolId: string,
		topicId: string,
	): { member: string; access: string }[];
	ephemeral(toolId: string): {
		topicId: string;
		author: string;
		type: string;
		payload: { text: string };
	}[];
}

declare global {
	interface Window {
		toolApiForTests: ToolApiForTests;
	}
}

/** What the long press (a right click on desktop) offers for the tool. */
export async function toolAction(app: App, action: 'delete') {
	// The WebDriver server's right click sends no contextmenu event, which is
	// what a right click opens the menu with.
	const tile = await app.$('tool-tile');
	await app.browser.execute(
		tile =>
			tile.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true })),
		tile,
	);
	await app.browser.$('.actions-modal.modal-in').waitForDisplayed();
	const buttons = await app.browser.$$(
		'.actions-modal.modal-in .actions-button',
	);
	const index = { delete: 0 }[action];
	await buttons[index].click();
}

export function dialog(app: App) {
	return app.browser.$('.dialog.modal-in');
}

export async function openTool(app: App) {
	await app.$('tool-tile').click();
	await app.page('tool-page');
}

/** Calls the tool API of the app's only tool, as the tool itself would. */
export async function callTool(
	app: App,
	method: string,
	...args: unknown[]
): Promise<unknown> {
	return app.browser.execute(
		async (method, args) => {
			const [toolId] = window.toolApiForTests.toolIds();
			return window.toolApiForTests.call(toolId, method, args);
		},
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
	return app.browser.execute(topicId => {
		const [toolId] = window.toolApiForTests.toolIds();
		return window.toolApiForTests
			.logs(toolId, topicId)
			.flatMap(log => log.ops)
			.filter(op => op.type === 'add-item')
			.map(op => op.payload.text)
			.sort();
	}, topicId);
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
			const heard = await to.browser.execute(() => {
				const [toolId] = window.toolApiForTests.toolIds();
				return window.toolApiForTests.ephemeral(toolId);
			});
			return heard.find(
				message => message.topicId === topicId && message.payload.text === text,
			);
		},
		{ timeout, interval: 500, timeoutMsg: `"${text}" was never heard` },
	);
}

export async function members(app: App, topicId: string) {
	return app.browser.execute(topicId => {
		const [toolId] = window.toolApiForTests.toolIds();
		return window.toolApiForTests.members(toolId, topicId);
	}, topicId);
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

export interface FixtureServer {
	/** The link a published tool's QR code would hold. */
	linkTo(name: string): string;
	stop(): void;
}

/** Serves the tools in `fixtures/` as .tool files, the way a coding agent publishes
 * one. */
/** Says yes when the app asks whether to install a shared tool. */
export async function agreeToInstall(app: App) {
	// The checking dialog may still be fading out.
	const buttons = () =>
		app.browser.$$('.install-dialog.modal-in:not(.modal-out) .dialog-button');
	await app.browser.waitUntil(async () => (await buttons().length) === 2, {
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

export async function serveFixtures(): Promise<FixtureServer> {
	const zips = mkdtempSync(path.join(tmpdir(), 'zips-'));
	const server = createServer((request, response) => {
		const name = path.basename(request.url ?? '', '.tool');
		try {
			const file = toolFile(name, zips);
			response.writeHead(200, { 'content-type': 'application/zip' });
			response.end(readFileSync(file));
		} catch {
			response.writeHead(404).end();
		}
	});
	await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve));
	const { port } = server.address() as AddressInfo;
	return {
		linkTo: name =>
			`einesdebutxaca://install?url=${encodeURIComponent(`http://127.0.0.1:${port}/${name}.tool`)}`,
		stop: () => server.close(),
	};
}
