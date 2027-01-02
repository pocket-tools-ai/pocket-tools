import assert from 'node:assert/strict';
import { describe } from 'node:test';

import type { App } from '../setup/app.ts';
import { temporaryDevices } from '../setup/devices.ts';
import { sharedLink } from '../setup/gestures.ts';
import { againstProduction, relayHasUnencrypted } from '../setup/relay.ts';
import {
	addItem,
	callTool,
	itemTexts,
	sendEphemeralUntilHeard,
	untilItemTexts,
	untilMembers,
} from '../setup/tool-api.ts';
import { toolFile } from '../setup/tool-files.ts';

describe('groups, between the people in them', () => {
	const devices = temporaryDevices();
	const { step } = devices;
	let marta: App;
	let joan: App;
	let martasList: string;
	let joansList: string;
	let joansId: string;

	step('two people get a tool with private lists', async () => {
		marta = await devices.launchToInstall(
			'marta',
			toolFile('secret-lists', devices.dir),
		);
		joan = await devices.launchToInstall('joan', await sharedLink(marta));
	});

	step('one starts a private list and adds the other', async () => {
		martasList = (await callTool(marta, 'createGroup', 'lists', {
			private: true,
		})) as string;
		joansList = (await callTool(
			joan,
			'joinGroup',
			'lists',
			martasList,
		)) as string;
		assert.equal(joansList, martasList, 'the same list on both devices');
		const joansBundle = (await callTool(joan, 'myKeyBundle')) as string;
		joansId = (await callTool(
			marta,
			'addMember',
			martasList,
			joansBundle,
			'write',
		)) as string;
		await untilMembers(marta, martasList, 2);
		const joanIs = (await callTool(joan, 'me')) as string;
		assert.equal(joanIs, joansId, 'one id for the same person');
	});

	step('both read and write in it', async () => {
		await addItem(marta, martasList, 'regal per la Laia');
		await untilItemTexts(joan, joansList, ['regal per la Laia']);
		await untilMembers(joan, joansList, 2);
		await addItem(joan, joansList, 'pastís');
		await untilItemTexts(marta, martasList, ['pastís', 'regal per la Laia']);
	});

	step('both hear what the other sends while they have it open', async () => {
		await sendEphemeralUntilHeard(marta, joan, martasList, 'escrivint…');
		await sendEphemeralUntilHeard(joan, marta, joansList, 'jo també');
	});

	step('someone removed gets nothing written after', async () => {
		// It shows when what Marta writes after has reached Joan.
		const ourList = (await callTool(marta, 'createGroup', 'lists', {
			private: true,
		})) as string;
		await callTool(joan, 'joinGroup', 'lists', ourList);
		const joansBundle = (await callTool(joan, 'myKeyBundle')) as string;
		await callTool(marta, 'addMember', ourList, joansBundle, 'write');
		await untilMembers(joan, ourList, 2);

		await callTool(marta, 'removeMember', martasList, joansId);
		await untilMembers(marta, martasList, 1);
		await addItem(marta, martasList, 'només per a mi');
		await untilItemTexts(marta, martasList, [
			'només per a mi',
			'pastís',
			'regal per la Laia',
		]);
		await addItem(marta, ourList, 'per a tots dos');
		await untilItemTexts(joan, ourList, ['per a tots dos']);
		assert.deepEqual(await itemTexts(joan, joansList), [
			'pastís',
			'regal per la Laia',
		]);
	});

	step('everyone reads a public one, and whoever is added writes', async () => {
		const openToAll = (await callTool(marta, 'createGroup', 'lists', {
			private: false,
		})) as string;
		await addItem(marta, openToAll, 'dissabte a les 10');
		await callTool(joan, 'joinGroup', 'lists', openToAll);
		await untilItemTexts(joan, openToAll, ['dissabte a les 10']);
		await untilMembers(joan, openToAll, 1);
		await assert.rejects(addItem(joan, openToAll, 'i diumenge'));

		await callTool(marta, 'addMember', openToAll, joansId, 'write');
		await untilMembers(joan, openToAll, 2);
		await addItem(joan, openToAll, 'porto coca');
		await untilItemTexts(marta, openToAll, ['dissabte a les 10', 'porto coca']);
	});

	step(
		'the relay never holds what was written in a private one',
		async () => {
			for (const text of ['regal per la Laia', 'pastís', 'només per a mi']) {
				assert.equal(
					await relayHasUnencrypted(devices.relay, text),
					false,
					`the relay holds "${text}" in the clear`,
				);
			}
		},
		{ skip: againstProduction && "production's database is out of reach" },
	);
});
