import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, describe, it } from 'node:test';

import { App } from '../setup/app.ts';
import {
	addItem,
	agreeToInstall,
	callTool,
	linkTo,
	SYNC_TIMEOUT,
	sharedLink,
	texts,
	untilHeard,
	untilMembers,
	untilTexts,
	untilToolShown,
} from '../setup/flows.ts';
import { type Mailbox, startMailbox } from '../setup/mailbox.ts';

describe('a private topic, between the people in it', () => {
	let dir: string;
	let mailbox: Mailbox;
	let marta: App | undefined;
	let joan: App | undefined;
	let martasList: string;
	let joansList: string;
	let joansId: string;
	let failed = false;

	/** Each step builds on the last, so after one fails the rest are skipped,
	 * and what each app showed is kept beside the logs. */
	function step(name: string, run: () => Promise<void>) {
		it(name, async t => {
			if (failed) return t.skip('an earlier step failed');
			try {
				await run();
			} catch (error) {
				failed = true;
				for (const [who, app] of [
					['marta', marta],
					['joan', joan],
				] as const) {
					await app?.browser
						.saveScreenshot(path.join(dir, `${who}-at-failure.png`))
						.catch(() => {});
				}
				throw error;
			}
		});
	}

	/** Someone new, who then opens the link: to the fixture for whoever
	 * makes the tool theirs, to their shared tool for anyone else. */
	async function personWithTheTool(name: string, link: string): Promise<App> {
		const device = path.join(dir, name.toLowerCase());
		await mkdir(device);
		const withTool = await App.launch(device, mailbox.url, [link]);
		await agreeToInstall(withTool, SYNC_TIMEOUT);
		await untilToolShown(withTool, 60_000);
		return withTool;
	}

	before(async () => {
		dir = await mkdtemp(path.join(tmpdir(), 'eines-e2e-'));
		mailbox = await startMailbox(dir);
		console.log(`Logs and data are in ${dir}`);
	});

	after(async () => {
		await marta?.quit();
		await joan?.quit();
		mailbox?.stop();
	});

	step('two people get a tool with private lists', async () => {
		marta = await personWithTheTool('Marta', await linkTo(mailbox, 'secret-lists'));
		joan = await personWithTheTool('Joan', await sharedLink(marta));
	});

	step('one starts a private list and adds the other', async () => {
		martasList = (await callTool(marta!, 'createSpace', 'lists')) as string;
		// Shared however the tool chooses to, such as in a public operation.
		joansList = (await callTool(
			joan!,
			'joinSpace',
			'lists',
			martasList,
		)) as string;
		assert.equal(joansList, martasList, 'the same list on both devices');
		const joansBundle = (await callTool(joan!, 'myKeyBundle')) as string;
		joansId = (await callTool(
			marta!,
			'addMember',
			martasList,
			joansBundle,
			'write',
		)) as string;
		await untilMembers(marta!, martasList, 2);
		const joanIs = (await callTool(joan!, 'me')) as string;
		assert.equal(joanIs, joansId, 'one id for the same person');
	});

	step('both read and write in it', async () => {
		await addItem(marta!, martasList, 'regal per la Laia');
		await untilTexts(joan!, joansList, ['regal per la Laia']);
		await untilMembers(joan!, joansList, 2);
		await addItem(joan!, joansList, 'pastís');
		await untilTexts(marta!, martasList, ['pastís', 'regal per la Laia']);
	});

	step('both hear what the other sends while they have it open', async () => {
		await untilHeard(marta!, joan!, martasList, 'escrivint…');
		await untilHeard(joan!, marta!, joansList, 'jo també');
	});

	step('someone removed gets nothing written after', async () => {
		await callTool(marta!, 'removeMember', martasList, joansId);
		await untilMembers(marta!, martasList, 1);
		await addItem(marta!, martasList, 'només per a mi');
		await untilTexts(marta!, martasList, [
			'només per a mi',
			'pastís',
			'regal per la Laia',
		]);
		// Long enough for anything that could still arrive to arrive.
		await new Promise(resolve => setTimeout(resolve, 10_000));
		assert.deepEqual(await texts(joan!, joansList), [
			'pastís',
			'regal per la Laia',
		]);
	});

	step('the mailbox never holds what was written', async () => {
		const stored = readFileSync(path.join(dir, 'mailbox.redb'));
		for (const text of ['regal per la Laia', 'pastís', 'només per a mi']) {
			assert.equal(
				stored.includes(Buffer.from(text)),
				false,
				`the mailbox holds "${text}" in the clear`,
			);
		}
	});
});
