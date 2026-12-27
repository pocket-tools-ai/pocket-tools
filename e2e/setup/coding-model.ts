import { randomUUID } from 'node:crypto';
import { after, before } from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';

import { againstProduction } from './relay.ts';

// The apps reach the real agent gateway, in the tests' own local Supabase,
// which reaches the scripted model (supabase-engine/tests/scripted-model) in
// place of Claude. An app's coding calls name the script in
// CODING_MODEL_SCRIPT, and this test answers those.

export const needsScriptedModel = {
	skip:
		againstProduction && 'production has the real model, not the scripted one',
};

/** The edit is made first, and then `said`. */
export type Answer = string | { edit: FileEdit; said: string };

export interface FileEdit {
	path: string;
	old: string;
	new: string;
}

/** What the scripted model streams as Claude. */
type Reply = { text: string } | { toolCall: { name: string; input: object } };

export interface Script {
	name: string;
	stop(): void;
}

function scriptedModelUrl(): string {
	const url = process.env.SCRIPTED_MODEL_URL;
	if (!url) throw new Error('SCRIPTED_MODEL_URL is not set: run `just e2e`');
	return url;
}

function replyTo(asked: string, answer: Answer): Reply {
	if (typeof answer === 'string') return { text: answer };
	const edited = asked.includes('"tool_result"');
	return edited
		? { text: answer.said }
		: { toolCall: { name: 'edit_file', input: answer.edit } };
}

/** When `answer` gives nothing, the change keeps running. */
export function startScript(
	answer: (asked: string) => Answer | undefined,
): Script {
	const url = scriptedModelUrl();
	const name = randomUUID();
	const stopping = new AbortController();
	const { signal } = stopping;
	const answerEachCall = async () => {
		while (!signal.aborted) {
			try {
				const taken = await fetch(`${url}/scripts/${name}/calls`, { signal });
				if (taken.status === 204) continue;
				const { id, asked } = await taken.json();
				const answered = answer(asked);
				if (answered === undefined) continue;
				await fetch(`${url}/calls/${id}`, {
					method: 'POST',
					body: JSON.stringify(replyTo(asked, answered)),
					signal,
				});
			} catch (error) {
				if (signal.aborted) return;
				console.warn('the scripted model was not reached:', error);
				await sleep(500);
			}
		}
	};
	void answerEachCall();
	return { name, stop: () => stopping.abort() };
}

/** For the apps this test launches: they inherit its environment. */
export function simulateCodingModel(
	answer: (asked: string) => Answer | undefined,
) {
	if (againstProduction) return;
	let script: Script | undefined;
	before(() => {
		script = startScript(answer);
		process.env.CODING_MODEL_SCRIPT = script.name;
	});
	after(() => script?.stop());
}
