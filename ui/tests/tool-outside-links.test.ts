import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const OUTSIDE_LINKS = readFileSync(
	new URL('../../toolkit/outside-links.js', import.meta.url),
	'utf8',
);
const TOOL_PAGE = 'http://tool.songs.localhost/index.html';

class Link {
	classes: string[] = [];
	classList = { add: (name: string) => this.classes.push(name) };
	href: string;
	constructor(href: string) {
		this.href = href;
	}
}

/** The links of a tool's page, and what the app is asked to open. */
function toolPage() {
	const asked: string[] = [];
	let onClick: (event: object) => void;
	const window = {
		addEventListener: (_: 'click', listener: typeof onClick) =>
			(onClick = listener),
		open: undefined as unknown as (address?: string) => null,
	};
	new Function(
		'window',
		'document',
		'location',
		'HTMLAnchorElement',
		'HTMLAreaElement',
		'loadToolApi',
		OUTSIDE_LINKS.replace("import('./__api.js')", 'loadToolApi()'),
	)(
		window,
		{ baseURI: TOOL_PAGE },
		{ href: `${TOOL_PAGE}?theme=ios` },
		Link,
		Link,
		async () => ({ openOutsideLink: async (url: string) => asked.push(url) }),
	);
	const settled = () => new Promise(resolve => setTimeout(resolve, 5));
	return {
		asked,
		async tap(link: Link, isHandledByTool = false) {
			let isFollowed = true;
			const event = {
				composedPath: () => [{}, link],
				defaultPrevented: false,
				preventDefault: () => (isFollowed = false),
			};
			onClick(event);
			assert.equal(event.defaultPrevented, false);
			if (isHandledByTool) event.preventDefault();
			await settled();
			return { isFollowed };
		},
		async open(address?: string) {
			assert.equal(window.open(address), null);
			await settled();
		},
	};
}

const SONG = 'https://www.youtube.com/watch?v=abc';

test('the app opens a link to the web, and the frame stays where it is', async () => {
	const page = toolPage();
	const link = new Link(SONG);
	const { isFollowed } = await page.tap(link);
	assert.deepEqual(page.asked, [SONG]);
	assert.equal(isFollowed, false);
	// Framework7 leaves these alone.
	assert.deepEqual(link.classes, ['external']);
});

test("the tool's own links stay its own", async () => {
	const page = toolPage();
	for (const own of [
		`${TOOL_PAGE}#songs`,
		'http://tool.songs.localhost/song/1/',
		'mailto:marta@example.com',
		'',
	]) {
		const { isFollowed } = await page.tap(new Link(own));
		assert.equal(isFollowed, true, own);
	}
	assert.deepEqual(page.asked, []);
});

test('a link whose tap the tool handles itself does not open', async () => {
	const page = toolPage();
	await page.tap(new Link(SONG), true);
	assert.deepEqual(page.asked, []);
});

test('`window.open` asks the app too', async () => {
	const page = toolPage();
	await page.open(SONG);
	await page.open('./song/1/');
	await page.open('https://');
	await page.open();
	assert.deepEqual(page.asked, [SONG]);
});
