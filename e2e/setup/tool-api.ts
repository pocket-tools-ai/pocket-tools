import type { App } from './app.ts';
import { SYNC_TIMEOUT } from './relay.ts';

type ShoppingListPayload = { text: string };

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

export async function topicId(app: App, topicType: string, key = '') {
	return (await callTool(app, 'topic', topicType, key)) as string;
}

export async function addItem(app: App, topicId: string, text: string) {
	await callTool(
		app,
		'createOperation',
		topicId,
		'add-item',
		{ text },
		{ blobs: [] },
	);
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
export async function sendEphemeralUntilHeard(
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
