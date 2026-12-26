// The tool editor's coding agent, as it runs in the interface: the coding
// model, reached through the agent gateway as whoever is signed in, and
// the tools it is offered, which the app does on the request's attempt.
// What the model is sent of the conversation so far is shaped here too.
import { type UIMessage, toolDefinition } from '@tanstack/ai';
import { createAnthropicChat } from '@tanstack/ai-anthropic';
import { webFetchTool, webSearchTool } from '@tanstack/ai-anthropic/tools';

import { renderAttempt } from '../AttemptRenderer.svelte';
import { type AgentRequest, type Value, commands } from '../bindings';
import { messageOf } from '../errors';
import { fetchGateway, gatewaySession } from '../gateway';
import { m } from '../paraglide/messages.js';
import { mutate } from '../queries/client';
import { shownPath, uiPath } from '../tool-files';

/** How many times the model may answer within one request. */
export const MAX_TURNS = 40;
/** Stands for the answer of a model that finished without a word. */
export const NOTHING_SAID = 'Done.';

export type Work = 'change' | 'question' | 'introduction';

/** How a request ended: answered, or not, which leaves nothing of it. */
export type RequestEnd =
	{ answered: string } | { stopped: true } | { failed: string };

/** What the message a request opens with says of it, beyond what the model
 * is sent. */
export interface RequestInfo {
	asked: AgentRequest['kind'];
	/** What the person typed, when they typed it. */
	typed?: string;
	ended?: RequestEnd;
}

export function workOf(asked: AgentRequest['kind']): Work {
	return asked === 'description' || asked === 'resolution'
		? 'introduction'
		: asked;
}

export const readsOnly = (asked: AgentRequest['kind']) =>
	asked === 'question' || asked === 'description';

export const requestInfoOf = (message: UIMessage): RequestInfo | undefined =>
	message.role === 'user' ? message.metadata?.opening : undefined;

const repositoryProperty = {
	type: 'string',
	description:
		'A public repository on GitHub, as owner/name, such as facebook/react',
};

const pathProperty = (description: string) => ({
	type: 'string',
	description,
});

/** Which tool a file is of: the one being edited, unless another is named. */
const toolProperty = {
	type: 'string',
	description:
		"The id of another of the person's tools, as list_tools gives it. Leave it out for the tool you are changing.",
};

// What the model gave a tool, as its schema says: the app refuses anything
// else.
const inputAs = <Input>(input: unknown) => input as Input;

/** A command's refusal is its message: the model reads it. */
async function withErrorMessage<T>(command: Promise<T>): Promise<T> {
	try {
		return await command;
	} catch (refusal) {
		throw refusal instanceof Error ? refusal : new Error(messageOf(refusal));
	}
}

/** Searching the web and reading a page, which the provider runs: the
 * agent gateway says in which version and how often, whatever is asked
 * here. */
const webTools = () => [
	webSearchTool({ name: 'web_search', type: 'web_search_20250305' }),
	webFetchTool({}),
];

/** Every tool the model is offered, the same for every request: Anthropic
 * holds the model's thinking only while they stay the same. A request that
 * may change nothing is offered the ones that write too, and the app
 * refuses them on its attempt. Each of the app's is done on the attempt at
 * the request, which a stop drops, a check under way with it. */
export function attemptTools(editorId: string) {
	const abortAttemptOnStop = (context?: { abortSignal?: AbortSignal }) =>
		context?.abortSignal?.addEventListener(
			'abort',
			() => mutate(commands.attemptAbort(editorId)).catch(() => {}),
			{ once: true },
		);
	const reading = [
		toolDefinition({
			name: 'list_tools',
			description:
				"Lists the person's other tools: the id, name and author of each, the functions it already has and the external ones it calls. For a request that needs something another tool has, and once when you make a new tool or have one keep a new kind of thing.",
			inputSchema: { type: 'object', properties: {} },
		}).server(() => withErrorMessage(commands.attemptListTools(editorId))),
		toolDefinition({
			name: 'list_files',
			description: 'Lists every file of the tool with its size in bytes.',
			inputSchema: { type: 'object', properties: { tool: toolProperty } },
		}).server(input =>
			withErrorMessage(
				commands.attemptListFiles(
					editorId,
					inputAs<{ tool?: string }>(input).tool || null,
				),
			),
		),
		toolDefinition({
			name: 'read_file',
			description: 'Reads one text file of the tool.',
			inputSchema: {
				type: 'object',
				properties: {
					path: pathProperty(
						`Path inside the tool, such as ${uiPath('index.html')}`,
					),
					tool: toolProperty,
				},
				required: ['path'],
			},
		}).server(input => {
			const { path, tool } = inputAs<{ path: string; tool?: string }>(input);
			return withErrorMessage(
				commands.attemptReadFile(editorId, tool || null, path),
			);
		}),
		...webTools(),
		toolDefinition({
			name: 'list_repository_files',
			description:
				'Lists the files of a public repository on GitHub, or of a folder of it, with their size in bytes. Where there are many, only what is directly there, with how many files each folder has.',
			inputSchema: {
				type: 'object',
				properties: {
					repository: repositoryProperty,
					folder: {
						type: 'string',
						description:
							'A folder of the repository. Leave it out for all of it.',
					},
				},
				required: ['repository'],
			},
		}).server(input => {
			const { repository, folder } = inputAs<{
				repository: string;
				folder?: string;
			}>(input);
			return withErrorMessage(
				commands.attemptListRepositoryFiles(
					editorId,
					repository,
					folder || null,
				),
			);
		}),
		toolDefinition({
			name: 'read_repository_file',
			description:
				'Reads one text file of a public repository on GitHub, without copying it into the tool.',
			inputSchema: {
				type: 'object',
				properties: {
					repository: repositoryProperty,
					path: pathProperty('Path from the top of the repository'),
				},
				required: ['repository', 'path'],
			},
		}).server(input => {
			const { repository, path } = inputAs<{
				repository: string;
				path: string;
			}>(input);
			return withErrorMessage(
				commands.attemptReadRepositoryFile(editorId, repository, path),
			);
		}),
	];
	const tools = [
		...reading,
		toolDefinition({
			name: 'copy_from_repository',
			description:
				"Copies files of a public repository on GitHub into the tool as they are, large ones and images too, and answers the tool's files. It copies all that is in `folder`, or only `paths` of it, each to the path it has inside `folder`. If the tool has another file in the place of one, nothing is copied. A tool that is still blank is replaced instead, and keeps its name and icon.",
			inputSchema: {
				type: 'object',
				properties: {
					repository: repositoryProperty,
					folder: {
						type: 'string',
						description:
							'The folder of the repository to copy from. Leave it out for the top of it.',
					},
					paths: {
						type: 'array',
						items: { type: 'string' },
						description:
							'Files, or folders with all that is in them, by their path inside `folder`',
					},
					to: {
						type: 'string',
						description:
							'The folder of the tool to put them in, such as ui/lib/three. Leave it out for the top of the tool.',
					},
				},
				required: ['repository'],
			},
		}).server(input => {
			const { repository, folder, paths, to } = inputAs<{
				repository: string;
				folder?: string;
				paths?: string[];
				to?: string;
			}>(input);
			return withErrorMessage(
				commands.attemptCopyFromRepository(
					editorId,
					repository,
					folder || null,
					paths?.length ? paths : null,
					to || null,
				),
			);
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
					tool: toolProperty,
				},
				required: ['path', 'contents'],
			},
		}).server(async input => {
			const { path, contents, tool } = inputAs<{
				path: string;
				contents: string;
				tool?: string;
			}>(input);
			await withErrorMessage(
				commands.attemptWriteFile(editorId, tool || null, path, contents),
			);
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
					tool: toolProperty,
				},
				required: ['path', 'old', 'new'],
			},
		}).server(async input => {
			const edit = inputAs<{
				path: string;
				old: string;
				new: string;
				tool?: string;
			}>(input);
			await withErrorMessage(
				commands.attemptEditFile(
					editorId,
					edit.tool || null,
					edit.path,
					edit.old,
					edit.new,
				),
			);
			return 'done';
		}),
		toolDefinition({
			name: 'delete_file',
			description: 'Removes a file from the tool.',
			inputSchema: {
				type: 'object',
				properties: {
					path: pathProperty('Path inside the tool'),
					tool: toolProperty,
				},
				required: ['path'],
			},
		}).server(async input => {
			const { path, tool } = inputAs<{ path: string; tool?: string }>(input);
			await withErrorMessage(
				commands.attemptDeleteFile(editorId, tool || null, path),
			);
			return 'done';
		}),
		toolDefinition({
			name: 'try_function',
			description:
				"Runs the code of a functions/<name>/ with an input, on what the tool's scenarios.json writes and never on the person's data, and answers its output, or why it failed. What it writes is checked and thrown away. The external functions it calls give the example of their output schema.",
			inputSchema: {
				type: 'object',
				properties: {
					name: {
						type: 'string',
						description: 'The name of the folder in functions/',
					},
					input: {
						type: 'object',
						description: 'What fits its inputSchema',
					},
					tool: toolProperty,
				},
				required: ['name', 'input'],
			},
		}).server(input => {
			const trying = inputAs<{ name: string; input: Value; tool?: string }>(
				input,
			);
			return withErrorMessage(
				commands.attemptTryFunction(
					editorId,
					trying.tool || null,
					trying.name,
					trying.input,
				),
			);
		}),
		toolDefinition({
			name: 'check',
			description:
				'Runs every check the tool must pass before the person can see the change: its files make a tool, its rules compile, its scenarios hold, made-up operations do not trip its rules, and its page loads on a phone-sized screen without errors. Answers { valid, problems, notes, on_screen }: errors on the page, and a page that does not finish loading in time, are problems; what the layout looks like (text something covers, the page wider than the screen, text cut short, small tap targets) are notes, since some are on purpose; on_screen lists the visible elements with their boxes.',
			inputSchema: { type: 'object', properties: {} },
		}).server(async (_input: unknown, context) => {
			abortAttemptOnStop(context);
			const page = await renderAttempt(editorId, context?.abortSignal);
			const report = await withErrorMessage(
				commands.attemptCheck(editorId, page),
			);
			logFindings(report);
			return report;
		}),
	];
	return tools.map(withDurationLogged);
}

/** Logs what a check found, by kind, to see what makes a change take
 * another round. */
function logFindings(report: string) {
	try {
		const { problems = [], notes = [] } = JSON.parse(report) as {
			problems?: { kind: string }[];
			notes?: { kind: string }[];
		};
		const kinds = (findings: { kind: string }[]) =>
			findings.map(finding => finding.kind).join(',') || 'none';
		console.info(
			`The check found problems: ${kinds(problems)}; notes: ${kinds(notes)}`,
		);
	} catch {
		// Not the report it gives: nothing to log.
	}
}

/** Logs how long a tool the app runs took, to see where a request's time
 * goes beside the model's own. */
function withDurationLogged<Tool extends { name: string; execute?: unknown }>(
	tool: Tool,
): Tool {
	const execute = tool.execute;
	if (typeof execute !== 'function') return tool;
	return {
		...tool,
		execute: async (...args: unknown[]) => {
			const began = performance.now();
			try {
				return await execute(...args);
			} finally {
				console.info(
					`The coding tool ${tool.name} took ${Math.round(performance.now() - began)} ms`,
				);
			}
		},
	};
}

/** What to tell the model when what the attempt changed does not pass the
 * check; nothing if it passes, or nothing changed, which needs no render. */
export async function checkFailureMessage(editorId: string) {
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
export function describeToolCall(
	name: string,
	input: Record<string, unknown>,
): string {
	const path = shownPath(String(input.path ?? ''));
	switch (name) {
		case 'list_tools':
			return m.editor_step_other_tools();
		case 'try_function':
			return m.editor_step_trying();
		case 'list_files':
			return m.editor_step_listing();
		case 'read_file':
			return m.editor_step_reading({ path });
		case 'list_repository_files':
		case 'read_repository_file':
			return m.editor_step_reading_repository({
				repository: String(input.repository ?? ''),
			});
		case 'copy_from_repository':
			return m.editor_step_copying_repository({
				repository: String(input.repository ?? ''),
			});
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

interface Exchange {
	opening: UIMessage;
	messages: UIMessage[];
}

/** What the model is sent for the request the conversation ends with: the
 * requests answered before it, and all of it, each whole and as it was
 * sent. Anthropic holds the model's thinking, and its prompt cache, only
 * for a conversation sent again as it was, so nothing sent once is ever
 * changed: a request that was stopped or failed, which is never sent
 * again, only goes from its end. What the person and the voice said is
 * not for the model. */
export function messagesForModel(messages: readonly UIMessage[]): UIMessage[] {
	const exchanges: Exchange[] = [];
	for (const message of messages) {
		if (requestInfoOf(message))
			exchanges.push({ opening: message, messages: [] });
		else if (message.role === 'user' || message.role === 'assistant')
			exchanges.at(-1)?.messages.push(message);
	}
	const current = exchanges.pop();
	if (!current) return [];
	const answered = exchanges.filter(
		({ opening }) =>
			requestInfoOf(opening)?.ended &&
			'answered' in requestInfoOf(opening)!.ended!,
	);
	return [...answered, current].flatMap(({ opening, messages }) => [
		opening,
		...messages,
	]);
}

/** Why a call failed, in the words of whoever refused it. */
export function failureReason(error: Error): string {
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
