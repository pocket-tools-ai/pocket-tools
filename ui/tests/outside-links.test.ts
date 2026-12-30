import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import { commands } from '../src/lib/bindings.ts';
import { OutsideLinks } from '../src/lib/outside-links.ts';
import { queryClient } from '../src/lib/queries/client.ts';
import { toolQueries } from '../src/lib/queries/tools.ts';

const SONG = 'https://www.youtube.com/watch?v=abc';
let opened: string[];
let hasTapped: boolean;

Object.defineProperty(navigator, 'userActivation', {
	get: () => ({ isActive: hasTapped }),
});

beforeEach(() => {
	opened = [];
	hasTapped = true;
	commands.openOutsideLink = async url => {
		opened.push(url);
		return null;
	};
	queryClient.setQueryData(toolQueries.tool('songs').queryKey, {
		id: 'songs',
		name: 'Cançoner',
		isAuthor: true,
		outsideLinksPermission: 'granted',
	} as never);
});

test('a tool always allowed opens the links the person taps', async t => {
	t.after(() => queryClient.clear());
	const links = new OutsideLinks(new AbortController().signal);
	await links.openFromTool('songs', SONG);
	assert.deepEqual(opened, [SONG]);
	// The same tap still counts.
	await assert.rejects(links.openFromTool('songs', SONG));
	assert.deepEqual(opened, [SONG]);
});

test('no tool opens one by itself, nor one that is not of the web', async t => {
	t.after(() => queryClient.clear());
	const links = new OutsideLinks(new AbortController().signal);
	hasTapped = false;
	await assert.rejects(links.openFromTool('songs', SONG));
	hasTapped = true;
	await assert.rejects(links.openFromTool('songs', 'file:///etc/passwd'));
	assert.deepEqual(opened, []);
});

test('a tool that was closed opens nothing', async t => {
	t.after(() => queryClient.clear());
	const links = new OutsideLinks(AbortSignal.abort());
	await assert.rejects(links.openFromTool('songs', SONG));
	assert.deepEqual(opened, []);
});
