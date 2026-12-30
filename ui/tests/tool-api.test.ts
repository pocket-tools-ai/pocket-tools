import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import { type DecisionNeeded, commands } from '../src/lib/bindings.ts';
import {
	type BridgedCallDecisions,
	type HttpRequestDecisions,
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

type HttpRequestAnswer = Awaited<
	ReturnType<HttpRequestDecisions['decideHttpRequestDomains']>
>;

const KEPT = (domains: string[]) => ({ kept: domains, allowedForNow: [] });
const FOR_NOW = (domains: string[]) => ({ kept: [], allowedForNow: domains });
const LEFT = () => ({ kept: [], allowedForNow: [] });

/** A tool whose requests name their domain and nothing more. */
function connectingTool(says: (domains: string[]) => HttpRequestAnswer) {
	const granted = new Set<string>();
	const questions: string[][] = [];
	commands.toolCall = async (...call) => {
		const [domain] = call[2] as string[];
		const allowedForNow = call[6];
		if (granted.has(domain) || allowedForNow.includes(domain))
			return { value: `from ${domain}` };
		return {
			httpRequestDomainToDecide: {
				toolName: 'Cançoner',
				domain,
				purpose: 'trobar cançons',
			},
		};
	};
	const person: HttpRequestDecisions = {
		async decideHttpRequestDomains(_toolName, asked) {
			const domains = asked.map(({ domain }) => domain);
			assert.ok(asked.every(({ purpose }) => purpose === 'trobar cançons'));
			questions.push(domains);
			const answer = says(domains);
			for (const domain of answer.kept) granted.add(domain);
			return answer;
		},
	};
	const open = () => {
		const api = new ToolApi({ tool: 'songs' }, undefined, undefined, person);
		return (domain: string, abandoned?: AbortSignal) =>
			api.call('httpRequest', [domain], abandoned);
	};
	return { questions, open };
}

test('requests made at once are asked about in one question', async () => {
	const { questions, open } = connectingTool(KEPT);
	const request = open();
	const answers = await Promise.all(
		['lrclib.net', 'lacuerda.net', 'lrclib.net'].map(domain => request(domain)),
	);
	assert.deepEqual(answers, [
		'from lrclib.net',
		'from lacuerda.net',
		'from lrclib.net',
	]);
	assert.deepEqual(questions, [['lrclib.net', 'lacuerda.net']]);
});

test('a domain is asked about only once a request goes to it', async () => {
	const { questions, open } = connectingTool(KEPT);
	const request = open();
	await request('lrclib.net');
	await request('lrclib.net');
	await request('lacuerda.net');
	assert.deepEqual(questions, [['lrclib.net'], ['lacuerda.net']]);
});

test('of several domains, only those chosen are connected to', async () => {
	const { open } = connectingTool(() => FOR_NOW(['lrclib.net']));
	const request = open();
	const [chosen, other] = await Promise.allSettled(
		['lrclib.net', 'lacuerda.net'].map(domain => request(domain)),
	);
	assert.equal(chosen.status, 'fulfilled');
	assert.equal(other.status, 'rejected');
});

test('a domain allowed only this time is asked about once the tool is reopened', async () => {
	const { questions, open } = connectingTool(FOR_NOW);
	const request = open();
	await request('lrclib.net');
	await request('lrclib.net');
	assert.equal(questions.length, 1);
	await open()('lrclib.net');
	assert.equal(questions.length, 2);
});

test('a domain left undecided is refused and not asked about again', async () => {
	const { questions, open } = connectingTool(LEFT);
	const request = open();
	await assert.rejects(request('lrclib.net'), /did not let/);
	await assert.rejects(request('lrclib.net'), /did not let/);
	assert.equal(questions.length, 1);
});

test('a request abandoned while the person decides is never sent', async () => {
	const { questions, open } = connectingTool(domains => {
		abandoning.abort();
		return KEPT(domains);
	});
	const abandoning = new AbortController();
	const request = open();
	await assert.rejects(request('lrclib.net', abandoning.signal), {
		name: 'AbortError',
	});
	assert.equal(await request('lrclib.net'), 'from lrclib.net');
	assert.equal(questions.length, 1);
});

test('with nobody looking, no request is sent', async () => {
	connectingTool(KEPT);
	const unseen = new ToolApi({ tool: 'songs' });
	await assert.rejects(
		unseen.call('httpRequest', ['lrclib.net']),
		/nobody is here/,
	);
});
