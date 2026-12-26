import assert from 'node:assert/strict';
import { test } from 'node:test';

import { commands } from '../src/lib/bindings.ts';
import {
	ToolMicrophone,
	expectMicrophoneRequest,
} from '../src/lib/microphone.ts';
import { queryClient } from '../src/lib/queries/client.ts';
import { toolQueries } from '../src/lib/queries/tools.ts';
import { isWebviewTooOld } from '../src/lib/webview-too-old.ts';

function toolLetAlways(toolId: string, isOutOfSight: () => boolean) {
	queryClient.setQueryData(toolQueries.about(toolId).queryKey, {
		id: toolId,
		name: toolId,
		isAuthor: true,
		microphonePermission: 'granted',
	} as never);
	const state = { isLoaded: true };
	const microphone = new ToolMicrophone(toolId, {
		isOutOfSight,
		unloadTool: () => (state.isLoaded = false),
	});
	return { microphone, state };
}

test('only the tool in sight listens, with no other there to take its turn', async t => {
	let expected = 0;
	let isOtherThere = true;
	const under = toolLetAlways('under', () => true);
	const inSight = toolLetAlways('in-sight', () => false);
	t.after(() => {
		under.microphone.leave();
		inSight.microphone.leave();
		queryClient.clear();
	});
	commands.expectMicrophoneRequest = async () => {
		expected += 1;
		isOtherThere = under.state.isLoaded;
		return null;
	};

	await assert.rejects(under.microphone.letToolRequestIt());
	assert.equal(expected, 0);

	await inSight.microphone.letToolRequestIt();
	assert.equal(expected, 1);
	assert.equal(isOtherThere, false);
	assert.equal(inSight.state.isLoaded, true);

	await expectMicrophoneRequest();
	assert.equal(inSight.state.isLoaded, false);
});

test('the app starts only where the webview tells who calls it', () => {
	const android = { userAgent: 'Mozilla/5.0 (Linux; Android 7.0) Chrome/60' };
	const tellsNobody = { ipc: { postMessage() {} } };
	const tells = { ipc: { postMessage() {}, addEventListener() {} } };
	assert.equal(isWebviewTooOld(tellsNobody, android), true);
	assert.equal(isWebviewTooOld(tells, android), false);
	assert.equal(isWebviewTooOld(tellsNobody, { userAgent: 'Linux' }), false);
});
