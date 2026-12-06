import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync } from 'node:fs';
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
}

declare global {
	interface Window {
		toolApiForTests: ToolApiForTests;
	}
}

export async function setUpProfile(app: App, name: string) {
	await app.browser.$('#profile-name').setValue(name);
	await app.$('profile-continue').click();
	await app.page('launcher-page');
}

/** What the long press (a right click on desktop) offers for the tool. */
export async function toolAction(
	app: App,
	action: 'share' | 'edit' | 'delete',
) {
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
	const index = { share: 0, edit: 1, delete: 2 }[action];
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
	await callTool(app, 'createOperation', topicId, 'add-item', { text }, []);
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

/** Leaves the tool in `fixtures/<name>` on the mailbox, as sharing it would,
 * and returns the link the system would hand the app. */
export async function shareFixture(
	name: string,
	mailboxUrl: string,
): Promise<string> {
	const dir = path.join(import.meta.dirname, '..', 'fixtures', name);
	const bundle = path.join(
		mkdtempSync(path.join(tmpdir(), 'bundle-')),
		'tool.zip',
	);
	execFileSync('zip', ['-q', '-X', '-r', bundle, '.'], { cwd: dir });
	const response = await fetch(`${mailboxUrl}/blobs/upload`, {
		method: 'POST',
		body: readFileSync(bundle),
	});
	if (!response.ok) throw new Error(`the mailbox refused the bundle`);
	const { hash } = (await response.json()) as { hash: string };
	return `einesdebutxaca://tool/${hash}`;
}
