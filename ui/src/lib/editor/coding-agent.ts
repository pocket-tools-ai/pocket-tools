// The tool editor's coding agent, as it runs in the interface: the coding
// model, reached through the agent gateway as whoever is signed in, and
// the tools it is offered, which the app does on the request's attempt.
// What the model is sent of the conversation so far is shaped here too.
import { type UIMessage, toolDefinition } from '@tanstack/ai';
import { createAnthropicChat } from '@tanstack/ai-anthropic';
import { webFetchTool, webSearchTool } from '@tanstack/ai-anthropic/tools';

import { renderAttempt } from '../ToolRenderer.svelte';
import { type Asked, type Template, commands } from '../bindings';
import { messageOf } from '../errors';
import { fetchGateway, gatewaySession } from '../gateway';
import { m } from '../paraglide/messages.js';
import { mutate } from '../queries/client';

/** How many times the model may answer within one request. */
export const MAX_TURNS = 40;
/** Past this the oldest requests shrink to what was asked and answered. In
 * bytes of text: a few of them make a token. */
export const HISTORY_BUDGET = 200_000;
/** Stands for the answer of a model that finished without a word. */
export const NOTHING_SAID = 'Done.';

export type Work = 'change' | 'question' | 'introduction';

/** How a request ended: answered, or not, which leaves nothing of it. */
export type Ended =
	{ answered: string } | { stopped: true } | { failed: string };

/** What the message a request opens with says of it, beyond what the model
 * is sent. */
export interface Opening {
	asked: Asked['kind'];
	/** The request alone, without the files it was sent with: what later
	 * requests are told of it in short. */
	inShort: string;
	/** What the person typed, when they typed it. */
	typed?: string;
	ended?: Ended;
}

export function workOf(asked: Asked['kind']): Work {
	return asked === 'description' || asked === 'resolution'
		? 'introduction'
		: asked;
}

export const readsOnly = (asked: Asked['kind']) =>
	asked === 'question' || asked === 'description';

export const openingOf = (message: UIMessage): Opening | undefined =>
	message.role === 'user' ? message.metadata?.opening : undefined;

const TEMPLATES = ['app', 'game', 'page'] satisfies Template[];

const pathProperty = (description: string) => ({
	type: 'string',
	description,
});

// What the model gave a tool, as its schema says: the app refuses anything
// else.
const given = <Input>(input: unknown) => input as Input;

/** A command's refusal is its message: the model reads it. */
async function told<T>(command: Promise<T>): Promise<T> {
	try {
		return await command;
	} catch (refusal) {
		throw refusal instanceof Error ? refusal : new Error(messageOf(refusal));
	}
}

/** Searching the web and reading a page, which the provider runs: the
 * agent gateway says in which version and how often, whatever is asked
 * here. */
const onTheWeb = () => [
	webSearchTool({ name: 'web_search', type: 'web_search_20250305' }),
	webFetchTool({}),
];

/** Every tool the model is offered, the ones that only read for a request
 * that may change nothing. Each of the app's is done on the attempt at the
 * request, which a stop drops, a check under way with it. */
export function attemptTools(editorId: string, onlyReading: boolean) {
	const stopping = (context?: { abortSignal?: AbortSignal }) =>
		context?.abortSignal?.addEventListener(
			'abort',
			() => mutate(commands.attemptAbort(editorId)).catch(() => {}),
			{ once: true },
		);
	const reading = [
		toolDefinition({
			name: 'list_files',
			description: 'Lists every file of the tool with its size in bytes.',
			inputSchema: { type: 'object', properties: {} },
		}).server(() => told(commands.attemptListFiles(editorId))),
		toolDefinition({
			name: 'read_file',
			description: 'Reads one text file of the tool.',
			inputSchema: {
				type: 'object',
				properties: {
					path: pathProperty('Path inside the tool, such as index.html'),
				},
				required: ['path'],
			},
		}).server(input =>
			told(
				commands.attemptReadFile(editorId, given<{ path: string }>(input).path),
			),
		),
		...onTheWeb(),
	];
	if (onlyReading) return reading;
	return [
		...reading,
		toolDefinition({
			name: 'start_from_template',
			description:
				"Only for a tool that is still blank: makes it a copy of a template, a small whole tool of that kind to change into what was asked, and answers its files. It keeps the tool's name and icon. `app`: lists, trackers and everyday tools, made of Framework7 so they look native on the phone; what most tools start as. `game`: something playful drawn on a canvas, with a lobby and turns. `page`: plain HTML and CSS with no libraries, for a simple page that shares little or no data. Each has an AGENTS.md that says how it is built: read it before changing anything.",
			inputSchema: {
				type: 'object',
				properties: { template: { type: 'string', enum: TEMPLATES } },
				required: ['template'],
			},
		}).server(input => {
			const { template } = given<{ template: Template }>(input);
			return told(commands.attemptStartFromTemplate(editorId, template));
		}),
		toolDefinition({
			name: 'write_file',
			description:
				'Writes a whole text file, whether it is new or replaces one. For a small change to a large file use edit_file.',
			inputSchema: {
				type: 'object',
				properties: {
					path: pathProperty('Path inside the tool'),
					contents: { type: 'string', description: 'The whole file' },
				},
				required: ['path', 'contents'],
			},
		}).server(async input => {
			const { path, contents } = given<{ path: string; contents: string }>(
				input,
			);
			await told(commands.attemptWriteFile(editorId, path, contents));
			return 'done';
		}),
		toolDefinition({
			name: 'edit_file',
			description:
				'Replaces the one place where `old` appears in a file with `new`. `old` must appear exactly once: include enough around the change to make it so.',
			inputSchema: {
				type: 'object',
				properties: {
					path: pathProperty('Path inside the tool'),
					old: {
						type: 'string',
						description: 'Text that is in the file now, exactly once',
					},
					new: { type: 'string', description: 'What takes its place' },
				},
				required: ['path', 'old', 'new'],
			},
		}).server(async input => {
			const edit = given<{ path: string; old: string; new: string }>(input);
			await told(
				commands.attemptEditFile(editorId, edit.path, edit.old, edit.new),
			);
			return 'done';
		}),
		toolDefinition({
			name: 'delete_file',
			description: 'Removes a file from the tool.',
			inputSchema: {
				type: 'object',
				properties: { path: pathProperty('Path inside the tool') },
				required: ['path'],
			},
		}).server(async input => {
			await told(
				commands.attemptDeleteFile(
					editorId,
					given<{ path: string }>(input).path,
				),
			);
			return 'done';
		}),
		toolDefinition({
			name: 'check',
			description:
				'Runs every check the tool must pass before the person can see the change: its files make a tool, its rules compile, its scenarios hold, made-up operations do not trip its rules, and its page loads on a phone-sized screen without errors. Answers { valid, problems, notes, on_screen }: errors on the page, and a page that does not finish loading in time, are problems; what the layout looks like (text something covers, the page wider than the screen, text cut short, small tap targets) are notes, since some are on purpose; on_screen lists the visible elements with their boxes.',
			inputSchema: { type: 'object', properties: {} },
		}).server(async (_input: unknown, context) => {
			stopping(context);
			const page = await renderAttempt(editorId, context?.abortSignal);
			return told(commands.attemptCheck(editorId, page));
		}),
	];
}

/** What to tell the model when what the attempt changed does not pass the
 * check; nothing if it passes, or nothing changed, which needs no render. */
export async function failingCheck(editorId: string) {
	if (!(await commands.attemptIsUnchecked(editorId))) return null;
	return commands.attemptFailingCheck(editorId, await renderAttempt(editorId));
}

/** The site a page is on, which says more to the person than its address. */
function siteOf(url: string): string {
	try {
		return new URL(url).host || url;
	} catch {
		return url;
	}
}

/** What a tool the model asked for is doing, for the person: a line short
 * enough to stand in for the answer while it is on its way. */
export function stepOf(name: string, input: Record<string, unknown>): string {
	const path = String(input.path ?? '');
	switch (name) {
		case 'list_files':
			return m.editor_step_listing();
		case 'read_file':
			return m.editor_step_reading({ path });
		case 'start_from_template':
			return m.editor_step_starting();
		case 'write_file':
			return m.editor_step_writing({ path });
		case 'edit_file':
			return m.editor_step_editing({ path });
		case 'delete_file':
			return m.editor_step_deleting({ path });
		case 'web_search':
			return m.editor_step_searching({ query: String(input.query ?? '') });
		case 'web_fetch':
			return m.editor_step_fetching({ site: siteOf(String(input.url ?? '')) });
		default:
			return m.editor_step_checking();
	}
}

/** Everything a message says in words. */
export function textOf(message: UIMessage): string {
	const texts = message.parts.flatMap(part =>
		part.type === 'text' && part.content.trim() ? [part.content.trim()] : [],
	);
	return texts.join('\n');
}

const weightOf = (messages: UIMessage[]) =>
	messages.reduce(
		(weight, message) => weight + JSON.stringify(message.parts).length,
		0,
	);

interface Exchange {
	opening: UIMessage;
	messages: UIMessage[];
}

/** What the model is sent for the request the conversation ends with: the
 * requests that were answered before it, and all of it. A request that
 * reads only gets the ones before in short, so nothing in them names a
 * tool it is not offered; a change gets them whole, the oldest in short
 * once together they weigh more than `budget`. One dropped midway, or that
 * failed, was never said. What the person and the voice said is not for
 * the model. */
export function forTheModel(
	messages: readonly UIMessage[],
	budget = HISTORY_BUDGET,
): UIMessage[] {
	const exchanges: Exchange[] = [];
	for (const message of messages) {
		if (openingOf(message)) exchanges.push({ opening: message, messages: [] });
		else if (message.role === 'user' || message.role === 'assistant')
			exchanges.at(-1)?.messages.push(message);
	}
	const current = exchanges.pop();
	if (!current) return [];
	const answered = exchanges.filter(
		({ opening }) =>
			openingOf(opening)?.ended && 'answered' in openingOf(opening)!.ended!,
	);
	const whole = ({ opening, messages }: Exchange) => [opening, ...messages];
	// Anthropic takes a thinking block only after the very conversation it
	// was thought in, which shrinking an earlier request changes. Only the
	// request being answered needs its thinking, and keeps it.
	const unthought = (exchange: Exchange): UIMessage[] =>
		whole(exchange).map(message => ({
			...message,
			parts: message.parts.filter(part => part.type !== 'thinking'),
		}));
	const inShort = ({ opening }: Exchange): UIMessage[] => {
		const { inShort, ended } = openingOf(opening)!;
		const said = ended && 'answered' in ended ? ended.answered : '';
		return [
			{
				id: `${opening.id}-asked`,
				role: 'user',
				parts: [{ type: 'text', content: inShort }],
			},
			{
				id: `${opening.id}-answered`,
				role: 'assistant',
				parts: [{ type: 'text', content: said }],
			},
		];
	};
	const shortOnly = readsOnly(openingOf(current.opening)!.asked);
	let weight = answered.reduce(
		(sum, exchange) => sum + weightOf(whole(exchange)),
		0,
	);
	const before = answered.flatMap(exchange => {
		if (shortOnly || weight > budget) {
			weight -= weightOf(whole(exchange));
			return inShort(exchange);
		}
		return unthought(exchange);
	});
	return [...before, ...whole(current)];
}

/** Why a call failed, in the words of whoever refused it. */
export function whyOf(error: Error): string {
	const raw = (error as { rawEvent?: { error?: unknown } }).rawEvent?.error;
	if (typeof raw === 'string') return raw;
	const message = (raw as { message?: unknown } | undefined)?.message;
	return typeof message === 'string' ? message : error.message;
}

/** The coding model behind the agent gateway, called as whoever is signed
 * in now: a new session is a new model. The model named is the gateway's
 * to say; this one only sizes what the adapter asks for. */
export async function codingModel() {
	const coding = await gatewaySession();
	// The session is the gateway's to check: one that charges nobody takes
	// none.
	return createAnthropicChat('claude-sonnet-5-5', coding.session ?? '', {
		baseURL: coding.url,
		auth: 'bearer',
		maxRetries: 0,
		dangerouslyAllowBrowser: true,
		fetch: fetchGateway,
	});
}
