import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import { type DecisionNeeded, commands } from '../src/lib/bindings.ts';
import {
	type BridgedCallDecisions,
	type SiteDecisions,
	ToolApi,
} from '../src/lib/tool-api.ts';

const needsPermissions = (caller = 'recipes'): DecisionNeeded => ({
	kind: 'permissions',
	permissions: {
		caller,
		callerName: 'Receptes',
		functionHash: 'items',
		title: 'Què hi ha',
		readOnly: true,
		destructive: false,
		targets: [{ toolId: 'list', permission: null }],
		preferred: null,
	},
	callTargets: 'all',
	targetsToCall: [],
});
const needsConfirmation: DecisionNeeded = {
	kind: 'confirmation',
	title: 'Buidar',
	target: 'list',
	targetName: 'Compra',
};

type ToolCall = typeof commands.toolCall;
let made: {
	leftUndecided: number;
	allowedForNow: number;
	confirmedTarget: string | null;
}[];
let granted: boolean;
let asked: number;

function app(answer: (...call: Parameters<ToolCall>) => DecisionNeeded | null) {
	commands.toolCall = async (...call) => {
		const [, , , leftUndecided, allowedForNow, confirmedTarget] = call;
		made.push({
			leftUndecided: leftUndecided.length,
			allowedForNow: allowedForNow.length,
			confirmedTarget,
		});
		const decisionNeeded = answer(...call);
		return decisionNeeded ? { decisionNeeded } : { value: 'answered' };
	};
}

function person(says: boolean): BridgedCallDecisions {
	return {
		async decidePermissions() {
			asked += 1;
			granted = says;
			return says;
		},
		async confirmChange() {
			asked += 1;
			return says;
		},
	};
}

beforeEach(() => {
	made = [];
	granted = false;
	asked = 0;
});

test('a call is made again once the person decides', async () => {
	app(() => (granted ? null : needsPermissions()));
	const api = new ToolApi({ tool: 'recipes' }, person(true));
	assert.equal(await api.call('callAll', ['items', {}]), 'answered');
	assert.equal(asked, 1);
});

test('two calls at once ask once', async () => {
	app(() => (granted ? null : needsPermissions()));
	const api = new ToolApi({ tool: 'recipes' }, person(true));
	const calls = [api.call('callAll', []), api.call('callAll', [])];
	assert.deepEqual(await Promise.all(calls), ['answered', 'answered']);
	assert.equal(asked, 1);
});

test('what is left undecided is not asked again', async () => {
	app((_origin, _method, _args, leftUndecided) =>
		leftUndecided.length > 0 ? null : needsPermissions(),
	);
	const api = new ToolApi({ tool: 'recipes' }, person(false));
	await api.call('callAll', []);
	await api.call('callAll', []);
	assert.equal(asked, 1);
});

test('a change is confirmed for one call only', async () => {
	app((_origin, _method, _args, _left, _allowed, confirmedTarget) =>
		confirmedTarget === 'list' ? null : needsConfirmation,
	);
	const api = new ToolApi({ tool: 'recipes' }, person(true));
	await api.call('callOne', []);
	await api.call('callOne', []);
	assert.equal(asked, 2);
	assert.equal(made[0].confirmedTarget, null);
});

test('a refused change is not made', async () => {
	app(() => needsConfirmation);
	const api = new ToolApi({ tool: 'recipes' }, person(false));
	await assert.rejects(api.call('callOne', []), /did not allow/);
	assert.ok(made.every(call => call.confirmedTarget === null));
});

test('with nobody looking, nobody is asked', async () => {
	app(() => needsPermissions());
	const unseen = new ToolApi({ tool: 'recipes' });
	await assert.rejects(unseen.call('callAll', []), /nobody is here/);
});

test('what waited for the person is not done once they leave', async () => {
	app((_origin, _method, _args, leftUndecided) =>
		leftUndecided.length > 0 ? null : needsPermissions(),
	);
	const closing = new AbortController();
	const leaves: BridgedCallDecisions = {
		...person(false),
		async decidePermissions() {
			asked += 1;
			closing.abort();
			return false;
		},
	};
	const api = new ToolApi({ tool: 'recipes' }, leaves, closing.signal);
	const calls = [api.call('callOne', []), api.call('callOne', [])];
	const results = await Promise.allSettled(calls);
	assert.ok(results.every(({ status }) => status === 'rejected'));
	assert.equal(asked, 1);
	assert.ok(made.every(call => call.leftUndecided === 0));
});

test('what is allowed only this time goes with every call, until the tool is opened again', async () => {
	app((_origin, _method, _args, _left, allowedForNow) =>
		allowedForNow.length > 0 ? null : needsPermissions(),
	);
	const once: BridgedCallDecisions = {
		...person(true),
		async decidePermissions() {
			asked += 1;
			return {
				caller: 'recipes',
				functionHash: 'items',
				callTargets: 'all',
				targets: ['list'],
			};
		},
	};
	const api = new ToolApi({ tool: 'recipes' }, once);
	assert.equal(await api.call('callAll', []), 'answered');
	assert.equal(await api.call('callAll', []), 'answered');
	assert.equal(asked, 1);
	const reopened = new ToolApi({ tool: 'recipes' }, once);
	await reopened.call('callAll', []);
	assert.equal(asked, 2);
});

type SitesAnswer = Awaited<ReturnType<SiteDecisions['decideSites']>>;

function toolReadingFrom(site: string, says: SitesAnswer) {
	const sites = { granted: says === 'decided', asked: 0 };
	let isDecided = false;
	commands.toolCall = async (...call) => {
		const allowedForNow = call[6];
		if ((sites.granted && isDecided) || allowedForNow.includes(site))
			return { value: 'a song' };
		return { sitesToDecide: { toolName: 'Cançoner', sites: [site] } };
	};
	const person: SiteDecisions = {
		async decideSites() {
			sites.asked += 1;
			isDecided = true;
			return says;
		},
	};
	const open = () =>
		new ToolApi({ tool: 'songs' }, undefined, undefined, person);
	return { sites, open };
}

test('two reads at once ask once about the sites', async () => {
	const { sites, open } = toolReadingFrom('lrclib.net', 'decided');
	const api = open();
	const reads = [api.call('fetchText', []), api.call('fetchText', [])];
	assert.deepEqual(await Promise.all(reads), ['a song', 'a song']);
	assert.equal(sites.asked, 1);
});

test('a site allowed only this time is asked about once the tool is reopened', async () => {
	const { sites, open } = toolReadingFrom('lrclib.net', 'allowedForNow');
	const api = open();
	await api.call('fetchText', []);
	assert.equal(await api.call('fetchText', []), 'a song');
	assert.equal(sites.asked, 1);
	await open().call('fetchText', []);
	assert.equal(sites.asked, 2);
});

test('a site left undecided is refused and not asked about again', async () => {
	const { sites, open } = toolReadingFrom('lrclib.net', 'leftUndecided');
	const api = open();
	await assert.rejects(api.call('fetchText', []), /does not let/);
	await assert.rejects(api.call('fetchText', []), /does not let/);
	assert.equal(sites.asked, 1);
});

test('with nobody looking, no site is read', async () => {
	toolReadingFrom('lrclib.net', 'decided');
	const unseen = new ToolApi({ tool: 'songs' });
	await assert.rejects(unseen.call('fetchText', []), /nobody is here/);
});
