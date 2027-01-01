import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

import { type DecisionNeeded, commands } from '../src/lib/bindings.ts';
import {
	type BridgedCallDecisions,
	type ExternalDomainDecisions,
	ToolApi,
} from '../src/lib/tool-api.ts';

const needsPermissions = (caller = 'recipes'): DecisionNeeded => ({
	kind: 'permissions',
	permissions: {
		caller,
		callerName: 'Receptes',
		definitionHash: 'items',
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
	change: { definitionHash: 'empty', target: 'list' },
	targetName: 'Compra',
};

type ToolCall = typeof commands.toolCall;
let made: {
	leftUndecided: number;
	allowedForNow: number;
	confirmed: string[];
}[];
let granted: boolean;
let asked: number;

function app(answer: (...call: Parameters<ToolCall>) => DecisionNeeded | null) {
	commands.toolCall = async (...call) => {
		const { leftUndecided, allowedForNow, confirmed } = call[3];
		made.push({
			leftUndecided: leftUndecided.length,
			allowedForNow: allowedForNow.length,
			confirmed: confirmed.map(({ target }) => target),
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
	assert.equal(await api.call('query', ['items', {}]), 'answered');
	assert.equal(asked, 1);
});

test('two calls at once ask once', async () => {
	app(() => (granted ? null : needsPermissions()));
	const api = new ToolApi({ tool: 'recipes' }, person(true));
	const calls = [api.call('query', []), api.call('query', [])];
	assert.deepEqual(await Promise.all(calls), ['answered', 'answered']);
	assert.equal(asked, 1);
});

test('what is left undecided is not asked again', async () => {
	app((_origin, _method, _args, { leftUndecided }) =>
		leftUndecided.length > 0 ? null : needsPermissions(),
	);
	const api = new ToolApi({ tool: 'recipes' }, person(false));
	await api.call('query', []);
	await api.call('query', []);
	assert.equal(asked, 1);
});

test('a change is confirmed for one call only', async () => {
	app((_origin, _method, _args, { confirmed }) =>
		confirmed.some(({ target }) => target === 'list')
			? null
			: needsConfirmation,
	);
	const api = new ToolApi({ tool: 'recipes' }, person(true));
	await api.call('mutate', []);
	await api.call('mutate', []);
	assert.equal(asked, 2);
	assert.deepEqual(made[0].confirmed, []);
});

test('each change of one call is confirmed, and only once', async () => {
	const change = (target: string): DecisionNeeded => ({
		...needsConfirmation,
		change: { definitionHash: 'empty', target },
	});
	app((_origin, _method, _args, { confirmed }) => {
		const isConfirmed = (one: string) =>
			confirmed.some(({ target }) => target === one);
		if (!isConfirmed('list')) return change('list');
		return isConfirmed('pantry') ? null : change('pantry');
	});
	const api = new ToolApi({ tool: 'recipes' }, person(true));
	assert.equal(await api.call('mutate', []), 'answered');
	assert.equal(asked, 2);
});

test('a refused change is not made', async () => {
	app(() => needsConfirmation);
	const api = new ToolApi({ tool: 'recipes' }, person(false));
	await assert.rejects(api.call('mutate', []), /did not allow/);
	assert.ok(made.every(call => call.confirmed.length === 0));
});

test('with nobody looking, nobody is asked', async () => {
	app(() => needsPermissions());
	const unseen = new ToolApi({ tool: 'recipes' });
	await assert.rejects(unseen.call('query', []), /nobody is here/);
});

test('what waited for the person is not done once they leave', async () => {
	app((_origin, _method, _args, { leftUndecided }) =>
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
	const calls = [api.call('mutate', []), api.call('mutate', [])];
	const results = await Promise.allSettled(calls);
	assert.ok(results.every(({ status }) => status === 'rejected'));
	assert.equal(asked, 1);
	assert.ok(made.every(call => call.leftUndecided === 0));
});

test('what is allowed only this time goes with every call, until the tool is opened again', async () => {
	app((_origin, _method, _args, { allowedForNow }) =>
		allowedForNow.length > 0 ? null : needsPermissions(),
	);
	const once: BridgedCallDecisions = {
		...person(true),
		async decidePermissions() {
			asked += 1;
			return {
				caller: 'recipes',
				definitionHash: 'items',
				callTargets: 'all',
				targets: ['list'],
			};
		},
	};
	const api = new ToolApi({ tool: 'recipes' }, once);
	assert.equal(await api.call('query', []), 'answered');
	assert.equal(await api.call('query', []), 'answered');
	assert.equal(asked, 1);
	const reopened = new ToolApi({ tool: 'recipes' }, once);
	await reopened.call('query', []);
	assert.equal(asked, 2);
});

type ExternalDomainAnswer = Awaited<
	ReturnType<ExternalDomainDecisions['decideExternalDomain']>
>;

/** A tool whose requests name their domain and nothing more. */
function connectingTool(says: (domain: string) => ExternalDomainAnswer) {
	const granted = new Set<string>();
	const asked: string[] = [];
	let dialogsOpen = 0;
	commands.toolCall = async (...call) => {
		const [domain] = call[2] as string[];
		const allowedForNow = call[4];
		if (granted.has(domain) || allowedForNow.includes(domain))
			return { value: `from ${domain}` };
		return {
			externalDomainToDecide: {
				toolName: 'Cançoner',
				domain,
				purpose: 'trobar cançons',
			},
		};
	};
	const person: ExternalDomainDecisions = {
		async decideExternalDomain({ domain }) {
			asked.push(domain);
			dialogsOpen += 1;
			assert.equal(dialogsOpen, 1, 'one dialog at a time');
			await new Promise(resolve => setTimeout(resolve));
			dialogsOpen -= 1;
			const answer = says(domain);
			if (answer === 'decided') granted.add(domain);
			return answer;
		},
	};
	const open = () => {
		const api = new ToolApi({ tool: 'songs' }, undefined, undefined, person);
		return (domain: string, abandoned?: AbortSignal) =>
			api.call('httpRequest', [domain], abandoned);
	};
	return { asked, open };
}

test('requests made at once ask once for each domain, one after another', async () => {
	const { asked, open } = connectingTool(() => 'decided');
	const request = open();
	const answers = await Promise.all(
		['lrclib.net', 'lacuerda.net', 'lrclib.net'].map(domain => request(domain)),
	);
	assert.deepEqual(answers, [
		'from lrclib.net',
		'from lacuerda.net',
		'from lrclib.net',
	]);
	assert.deepEqual(asked, ['lrclib.net', 'lacuerda.net']);
});

test('one domain can be let and not another', async () => {
	const { open } = connectingTool(domain =>
		domain === 'lrclib.net' ? 'allowedForNow' : 'leftUndecided',
	);
	const request = open();
	const [allowed, other] = await Promise.allSettled(
		['lrclib.net', 'lacuerda.net'].map(domain => request(domain)),
	);
	assert.equal(allowed.status, 'fulfilled');
	assert.equal(other.status, 'rejected');
});

test('a domain allowed only this time is asked about once the tool is reopened', async () => {
	const { asked, open } = connectingTool(() => 'allowedForNow');
	const request = open();
	await request('lrclib.net');
	await request('lrclib.net');
	assert.equal(asked.length, 1);
	await open()('lrclib.net');
	assert.equal(asked.length, 2);
});

test('a domain left undecided is refused and not asked about again', async () => {
	const { asked, open } = connectingTool(() => 'leftUndecided');
	const request = open();
	await assert.rejects(request('lrclib.net'), /did not let/);
	await assert.rejects(request('lrclib.net'), /did not let/);
	assert.equal(asked.length, 1);
});

test('a request abandoned while the person decides is never sent', async () => {
	const abandoning = new AbortController();
	const { asked, open } = connectingTool(() => {
		abandoning.abort();
		return 'decided';
	});
	const request = open();
	await assert.rejects(request('lrclib.net', abandoning.signal), {
		name: 'AbortError',
	});
	assert.equal(await request('lrclib.net'), 'from lrclib.net');
	assert.equal(asked.length, 1);
});

test('with nobody looking, no request is sent', async () => {
	connectingTool(() => 'decided');
	const unseen = new ToolApi({ tool: 'songs' });
	await assert.rejects(
		unseen.call('httpRequest', ['lrclib.net']),
		/nobody is here/,
	);
});
