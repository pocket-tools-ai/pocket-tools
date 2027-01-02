import {
	type ChatMiddleware,
	type UIMessage,
	toolDefinition,
} from '@tanstack/ai';
import { createAnthropicChat } from '@tanstack/ai-anthropic';
import { webFetchTool, webSearchTool } from '@tanstack/ai-anthropic/tools';
import { z } from 'zod';

import { renderAttempt } from '../AttemptRenderer.svelte';
import { type AgentRequest, type Value, commands } from '../bindings';
import { messageOf } from '../errors';
import { fetchGateway, gatewaySession } from '../gateway';
import { m } from '../paraglide/messages.js';
import { mutate } from '../queries/client';
import { uiPath } from '../tool-files';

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
	asked === 'question' ||
	asked === 'description' ||
	asked === 'summary' ||
	asked === 'diagnosis';

export const requestInfoOf = (message: UIMessage): RequestInfo | undefined =>
	message.role === 'user' ? message.metadata?.opening : undefined;

const repository = z
	.string()
	.describe(
		'A public repository on GitHub, as owner/name, such as facebook/react, or owner/name@tag at one of its tags, branches or commits',
	);

const toolToRead = z
	.string()
	.optional()
	.describe(
		"The id of another of the person's tools, as list_tools gives it, to read it: you can change only the tool you are changing. Leave it out for that one.",
	);

const pathInTool = z.string().describe('Path inside the tool');

/** A model that names another tool to write means that one, which it can never
 * change. */
const inputForEditedTool = <Shape extends z.ZodRawShape>(shape: Shape) =>
	z.strictObject(shape, {
		error: issue =>
			issue.code === 'unrecognized_keys' && issue.keys.includes('tool')
				? 'Only the tool being edited can be changed: another tool is only read.'
				: undefined,
	});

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
	return [
		toolDefinition({
			name: 'list_tools',
			description:
				"Lists the person's other tools: the id and name of each, the functions it already has and the external ones it calls. Call it when you make a tool or give one a new kind of thing, to copy the definitions other tools have for that kind, for a request that needs something another tool has, and before you make something sizeable that another tool may have already.",
			inputSchema: z.object({}),
		}).server(() => withErrorMessage(commands.attemptListTools(editorId))),
		toolDefinition({
			name: 'list_files',
			description: 'Lists every file of the tool with its size in bytes.',
			inputSchema: z.object({ tool: toolToRead }),
		}).server(({ tool }) =>
			withErrorMessage(commands.attemptListFiles(editorId, tool || null)),
		),
		toolDefinition({
			name: 'read_file',
			description: 'Reads one text file of the tool.',
			inputSchema: z.object({
				path: z
					.string()
					.describe(`Path inside the tool, such as ${uiPath('index.html')}`),
				tool: toolToRead,
			}),
		}).server(({ path, tool }) =>
			withErrorMessage(commands.attemptReadFile(editorId, tool || null, path)),
		),
		...webTools(),
		toolDefinition({
			name: 'list_repository_files',
			description:
				'Lists the files of a public repository on GitHub, or of a folder of it, with their size in bytes. Where there are many, only what is directly there, with how many files each folder has.',
			inputSchema: z.object({
				repository,
				folder: z
					.string()
					.optional()
					.describe('A folder of the repository. Leave it out for all of it.'),
			}),
		}).server(({ repository, folder }) =>
			withErrorMessage(
				commands.attemptListRepositoryFiles(
					editorId,
					repository,
					folder || null,
				),
			),
		),
		toolDefinition({
			name: 'read_repository_file',
			description:
				'Reads one text file of a public repository on GitHub, without copying it into the tool.',
			inputSchema: z.object({
				repository,
				path: z.string().describe('Path from the top of the repository'),
			}),
		}).server(({ repository, path }) =>
			withErrorMessage(
				commands.attemptReadRepositoryFile(editorId, repository, path),
			),
		),
		toolDefinition({
			name: 'copy_from_repository',
			description:
				"Copies files of a public repository on GitHub into the tool as they are, large ones and images too, and answers the tool's files. It copies all that is in `folder`, or only `paths` of it, each to the path it has inside `folder`. If the tool has another file in the place of one, nothing is copied. A tool that is still blank is replaced instead, and keeps its name and icon.",
			inputSchema: z.object({
				repository,
				folder: z
					.string()
					.optional()
					.describe(
						'The folder of the repository to copy from. Leave it out for the top of it.',
					),
				paths: z
					.array(z.string())
					.optional()
					.describe(
						'Files, or folders with all that is in them, by their path inside `folder`',
					),
				to: z
					.string()
					.optional()
					.describe(
						'The folder of the tool to put them in, such as ui/lib/three. Leave it out for the top of the tool.',
					),
			}),
		}).server(({ repository, folder, paths, to }) =>
			withErrorMessage(
				commands.attemptCopyFromRepository(
					editorId,
					repository,
					folder || null,
					paths?.length ? paths : null,
					to || null,
				),
			),
		),
		toolDefinition({
			name: 'write_file',
			description:
				'Writes a whole text file, whether it is new or replaces one. For a small change to a large file use edit_file.',
			inputSchema: inputForEditedTool({
				path: pathInTool,
				contents: z.string().describe('The whole file'),
			}),
		}).server(async ({ path, contents }) => {
			await withErrorMessage(
				commands.attemptWriteFile(editorId, path, contents),
			);
			return 'done';
		}),
		toolDefinition({
			name: 'edit_file',
			description:
				'Replaces the one place where `old` appears in a file with `new`. `old` must appear exactly once: include enough around the change to make it so.',
			inputSchema: inputForEditedTool({
				path: pathInTool,
				old: z.string().describe('Text that is in the file now, exactly once'),
				new: z.string().describe('What takes its place'),
			}),
		}).server(async edit => {
			await withErrorMessage(
				commands.attemptEditFile(editorId, edit.path, edit.old, edit.new),
			);
			return 'done';
		}),
		toolDefinition({
			name: 'delete_file',
			description: 'Removes a file from the tool.',
			inputSchema: inputForEditedTool({ path: pathInTool }),
		}).server(async ({ path }) => {
			await withErrorMessage(commands.attemptDeleteFile(editorId, path));
			return 'done';
		}),
		toolDefinition({
			name: 'try_query_or_mutation',
			description:
				"Runs a query or a mutation of the tool with an input, on what the tool's scenarios.json writes and never on the person's data, and answers its output, or why it failed. What it writes is checked and thrown away. What it calls in other tools gives the example of its output schema.",
			inputSchema: inputForEditedTool({
				folder: z
					.string()
					.describe('Its folder: queries/<name> or mutations/<name>'),
				input: z
					.looseObject({})
					.describe('What it takes, fitting its inputSchema if it has one'),
			}),
		}).server(({ folder, input }) =>
			withErrorMessage(
				commands.attemptTryQueryOrMutation(editorId, folder, input as Value),
			),
		),
		toolDefinition({
			name: 'check',
			description:
				'Runs every check the tool must pass before the person can see the change: its files make a tool, its rules compile, its scenarios hold, made-up operations do not trip its rules, and its page loads on a phone-sized screen without errors. Answers { valid, problems, notes, on_screen }: errors on the page, and a page that does not finish loading in time, are problems; what the layout looks like (text something covers, the page wider than the screen, text cut short, small tap targets) are notes, since some are on purpose; on_screen lists the visible elements with their boxes.',
			inputSchema: z.object({}),
		}).server(async (_input, context) => {
			abortAttemptOnStop(context);
			const page = await renderAttempt(editorId, context?.abortSignal);
			const report = await withErrorMessage(
				commands.attemptCheck(editorId, page),
			);
			logFindings(report);
			return report;
		}),
	];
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

export const logToolDurations: ChatMiddleware = {
	name: 'tool-durations',
	onAfterToolCall: (_, { toolName, duration }) =>
		console.info(`The coding tool ${toolName} took ${duration} ms`),
};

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

/** In the person's terms, who knows nothing of files: for when the model says
 * nothing of what it is doing. */
export function describeToolCall(
	name: string,
	input: Record<string, unknown>,
): string {
	switch (name) {
		case 'list_tools':
			return m.editor_step_other_tools();
		case 'try_query_or_mutation':
			return m.editor_step_trying();
		case 'list_files':
		case 'read_file':
			return input.tool ? m.editor_step_other_tools() : m.editor_step_reading();
		case 'list_repository_files':
		case 'read_repository_file':
			return m.editor_step_reading_repository();
		case 'copy_from_repository':
			return m.editor_step_copying_repository();
		case 'write_file':
		case 'edit_file':
		case 'delete_file':
			return m.editor_step_writing();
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

/** Without what it said before a tool call in the same message, as it does
 * before it searches the web. */
function textAfterToolCalls({ parts, ...message }: UIMessage): string {
	const lastCall = parts.map(({ type }) => type).lastIndexOf('tool-call');
	return textOf({ ...message, parts: parts.slice(lastCall + 1) });
}

/** An answer cut off in its words, and gone on with after `cutOffPrompt`, is one
 * answer. One cut off in a tool call is not: its words led to the call. */
export function finalAnswerText(
	messages: readonly UIMessage[],
	cutOffPrompt: string,
): string {
	const sent = messages.filter(({ role }) => role !== 'activity');
	const last = sent.map(({ role }) => role).lastIndexOf('assistant');
	if (last < 0) return '';
	const texts = [textAfterToolCalls(sent[last])];
	for (let at = last - 1; at > 0; at -= 2) {
		if (textOf(sent[at]) !== cutOffPrompt) break;
		const lastPart = sent[at - 1].parts.at(-1);
		if (lastPart?.type !== 'text') break;
		const { content } = lastPart;
		texts.unshift(/\s$/.test(content) ? content : `${content} `);
	}
	return texts.join('').trim();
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

const CUT_OFF_CODES = ['max_tokens', 'incomplete-stream'];
/** What the adapter makes of an error that has none, as a broken connection. */
const MISSING_CODE = 'undefined';

const codeOf = (error: Error) => String((error as { code?: unknown }).code);

export const connectionBroke = (error: Error) => codeOf(error) === MISSING_CODE;

/** One that broke before the answer began would only break again. */
export function wasCutOff(error: Error, answerBegan: boolean): boolean {
	return (
		CUT_OFF_CODES.includes(codeOf(error)) ||
		(connectionBroke(error) && answerBegan)
	);
}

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
