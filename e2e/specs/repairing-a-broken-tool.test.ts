import assert from 'node:assert/strict';
import { after, describe } from 'node:test';

import type { App } from '../setup/app.ts';
import {
	type Answer,
	needsScriptedModel,
	simulateCodingModel,
} from '../setup/coding-model.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { ask, endTalk, finishEditing, simulateVoice } from '../setup/editor.ts';
import {
	leaveTool,
	openTool,
	toolWindow,
	untilToolText,
} from '../setup/gestures.ts';
import { addItem, topicId } from '../setup/tool-api.ts';
import { OLD_FIELD, toolFile } from '../setup/tool-files.ts';

const PLAN = 'Trec una cosa que ja no fa falta. Acceptes el pla?';
const CHANGED_PLAN = 'Només trec això. Acceptes el pla?';
const REPAIRED = 'Ja torna a funcionar.';

describe('a tool that a later version of the app no longer takes', () => {
	const devices = temporaryDevices(needsScriptedModel);
	const { step } = devices;
	let marta: App;
	const asked: string[] = [];

	// Each call has the conversation before it too.
	simulateCodingModel((call): Answer => {
		asked.push(call);
		if (call.includes('endavant amb el pla'))
			return {
				edit: { path: 'manifest.json', old: OLD_FIELD, new: '' },
				said: REPAIRED,
			};
		return call.includes('Sense canviar res més') ? CHANGED_PLAN : PLAN;
	});

	after(() => delete process.env.FIELD_A_LATER_APP_REFUSES);

	const isBroken = () => marta.$('tool-tile-broken').isExisting();
	const conversation = () => marta.$('editor-conversation').getText();

	async function openOnThePlan() {
		await simulateVoice(marta, {});
		await marta.$('tool-tile').click();
		await marta.untilPage('tool-editor-page');
		await marta.$('repair-plan-accept').waitForClickable();
		assert.ok((await conversation()).includes(PLAN));
	}

	step('works, and has something in it', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('list-with-an-old-field', devices.dir),
		);
		await addItem(marta, await topicId(marta, 'items'), 'pa');
		await untilToolText(
			marta,
			'#items',
			text => text.includes('pa'),
			'what was added never showed',
		);
		await leaveTool(marta);
		assert.equal(await isBroken(), false);
	});

	step('shows as broken once the app is updated', async () => {
		process.env.FIELD_A_LATER_APP_REFUSES = 'httpRequestDomains';
		marta = await devices.launch('marta');
		await marta.untilPage('launcher-page');
		await marta.$('tool-tile-broken').waitForDisplayed();
		assert.match(await marta.$('tool-tile').getText(), /Compra/);
	});

	step('opens in the editor, which proposes a plan by itself', async () => {
		await openOnThePlan();
		assert.equal(await toolWindow(marta), undefined);
		assert.equal(asked.length, 1);
		assert.match(asked[0], /manifest\.json: .*httpRequestDomains/);
		assert.equal(await marta.$('editor-preview').isExisting(), false);
	});

	step('stays broken if the plan is not accepted', async () => {
		await marta.$('repair-plan-decline').click();
		await marta.untilPage('launcher-page');
		assert.ok(await isBroken());
	});

	step('is proposed another plan when asked for one', async () => {
		await openOnThePlan();
		await endTalk(marta);
		await ask(marta, 'Sense canviar res més', CHANGED_PLAN);
		await marta.$('repair-plan-accept').waitForClickable();
		assert.equal(await marta.$('editor-preview').isExisting(), false);
	});

	step('is repaired once the plan is accepted', async () => {
		await marta.$('repair-plan-accept').click();
		await marta.$('editor-preview').waitForExist({ timeout: 60_000 });
		assert.ok((await conversation()).includes(REPAIRED));
		assert.equal(await marta.$('repair-plan-accept').isExisting(), false);
		await marta.$('editor-hand-in').waitForClickable();
		await finishEditing(marta, 'editor-hand-in');
		await marta.untilPage('launcher-page');
		await marta.browser.waitUntil(async () => !(await isBroken()), {
			timeoutMsg: 'the repaired tool still shows as broken',
		});
	});

	step('opens again, with what it had', async () => {
		await openTool(marta);
		await untilToolText(
			marta,
			'#items',
			text => text.includes('pa'),
			'what it had is gone',
		);
		await leaveTool(marta);
	});
});
