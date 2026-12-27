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

export const MAX_TURNS = 40;
/** The answer of a model that finished without a word. */
export const NOTHING_SAID = 'Done.';

export type Work = 'change' | 'question' | 'introduction' | 'summary';

export type RequestEnd =
	{ answered: string } | { stopped: true } | { failed: string };

export interface RequestInfo {
	asked: AgentRequest['kind'];
	/** Only when they typed it. */
	typed?: string;
	ended?: RequestEnd;
	/** The line its answer is shown in, where it came: the voice may have
	 * said more while it ran. */
	answerLine?: string;
}

export const readsOnly = (asked: AgentRequest['kind']) =>
	asked === 'question' || asked === 'description' || asked === 'summary';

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

const toolToReadProperty = {
	type: 'string',
	description:
		"The id of another of the person's tools, as list_tools gives it, to read it: you can change only the tool you are changing. Leave it out for that one.",
};

// The app refuses what does not fit the tool's schema.
const inputAs = <Input>(input: unknown) => input as Input;

// A model that names another tool to write means that one, which it can never
// change.
function writingInputAs<Input>(input: unknown): Input {
	if (typeof input === 'object' && input !== null && 'tool' in input)
		throw new Error(
			'Only the tool being edited can be changed: another tool is only read.',
		);
	return input as Input;
}

/** The model reads the message. */
async function withErrorMessage<T>(command: Promise<T>): Promise<T> {
	try {
		return await command;
	} catch (refusal) {
		throw refusal instanceof Error ? refusal : new Error(messageOf(refusal));
	}
}

/** The agent gateway sets their version, and how often they may be used. */
const webTools = () => [
	webSearchTool({ name: 'web_search', type: 'web_search_20250305' }),
	webFetchTool({}),
];

/** The same for every request, also one that may change nothing, whose writes
 * the app refuses: Anthropic holds the model's thinking only while they stay
 * the same. */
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
				"Lists the person's other tools: the id and name of each, the functions it already has and the external ones it calls. Call it when you make a tool or give one a new kind of thing, to copy the definitions other tools have for that kind, and for a request that needs something another tool has.",
			inputSchema: { type: 'object', properties: {} },
		}).server(() => withErrorMessage(commands.attemptListTools(editorId))),
		toolDefinition({
			name: 'list_files',
			description: 'Lists every file of the tool with its size in bytes.',
			inputSchema: { type: 'object', properties: { tool: toolToReadProperty } },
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
					tool: toolToReadProperty,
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
				additionalProperties: false,
				properties: {
					path: pathProperty('Path inside the tool'),
					contents: { type: 'string', description: 'The whole file' },
				},
				required: ['path', 'contents'],
			},
		}).server(async input => {
			const { path, contents } = writingInputAs<{
				path: string;
				contents: string;
			}>(input);
			await withErrorMessage(
				commands.attemptWriteFile(editorId, path, contents),
			);
			return 'done';
		}),
		toolDefinition({
			name: 'edit_file',
			description:
				'Replaces the one place where `old` appears in a file with `new`. `old` must appear exactly once: include enough around the change to make it so.',
			inputSchema: {
				type: 'object',
				additionalProperties: false,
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
			const edit = writingInputAs<{
				path: string;
				old: string;
				new: string;
			}>(input);
			await withErrorMessage(
				commands.attemptEditFile(editorId, edit.path, edit.old, edit.new),
			);
			return 'done';
		}),
		toolDefinition({
			name: 'delete_file',
			description: 'Removes a file from the tool.',
			inputSchema: {
				type: 'object',
				additionalProperties: false,
				properties: {
					path: pathProperty('Path inside the tool'),
				},
				required: ['path'],
			},
		}).server(async input => {
			const { path } = writingInputAs<{ path: string }>(input);
			await withErrorMessage(commands.attemptDeleteFile(editorId, path));
			return 'done';
		}),
		toolDefinition({
			name: 'try_function',
			description:
				"Runs the code of a functions/<name>/ with an input, on what the tool's scenarios.json writes and never on the person's data, and answers its output, or why it failed. What it writes is checked and thrown away. The external functions it calls give the example of their output schema.",
			inputSchema: {
				type: 'object',
				additionalProperties: false,
				properties: {
					name: {
						type: 'string',
						description: 'The name of the folder in functions/',
					},
					input: {
						type: 'object',
						description: 'What fits its inputSchema',
					},
				},
				required: ['name', 'input'],
			},
		}).server(async input => {
			const trying = writingInputAs<{ name: string; input: Value }>(input);
			return withErrorMessage(
				commands.attemptTryFunction(editorId, trying.name, trying.input),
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

/** Null if it passes, or nothing changed, which needs no render. */
export async function checkFailureMessage(editorId: string) {
	if (!(await commands.attemptIsUnchecked(editorId))) return null;
	return commands.attemptFailingCheck(editorId, await renderAttempt(editorId));
}

function siteOf(url: string): string {
	try {
		return new URL(url).host || url;
	} catch {
		return url;
	}
}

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

/** Anthropic holds the model's thinking, and its prompt cache, only for a
 * conversation sent again as it was: nothing sent once is ever changed. Only
 * a request that was stopped or failed goes, which is always the last one. */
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

/** The model wrote more than one answer may hold, or the connection broke: the
 * gateway's refusals have a `status`. */
export const wasCutOff = (error: Error) => !('status' in error);

export function failureReason(error: Error): string {
	const raw = (error as { rawEvent?: { error?: unknown } }).rawEvent?.error;
	if (typeof raw === 'string') return raw;
	const message = (raw as { message?: unknown } | undefined)?.message;
	return typeof message === 'string' ? message : error.message;
}

/** A new session is a new model. The gateway chooses the model: the one named
 * here only sizes what the adapter asks for. */
export async function codingModel() {
	const coding = await gatewaySession();
	// A gateway that charges nobody takes no session.
	return createAnthropicChat('claude-sonnet-5-5', coding.session ?? '', {
		baseURL: coding.url,
		auth: 'bearer',
		maxRetries: 0,
		dangerouslyAllowBrowser: true,
		fetch: fetchGateway,
	});
}
