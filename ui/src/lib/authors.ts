import { f7 } from 'framework7-svelte';

import { type AuthorInfo, type AuthorRequestInfo, commands } from './bindings';
import { doneOrAlert, toast } from './dialogs';
import { escapeHtml } from './html';
import { m } from './paraglide/messages.js';
import { mutate, queryClient } from './queries/client';
import { identityQueries } from './queries/identity';
import type { Tool } from './queries/tools';

export function authorName({ name, isMe }: AuthorInfo) {
	if (isMe) return m.tool_author_me();
	// Everyone else said theirs as they asked to be one.
	return name ?? m.tool_author_unnamed();
}

export const authorCount = (count: number) =>
	count === 1 ? m.tool_author_count_one() : m.tool_author_count({ count });

async function toastOnceDone(
	done: string,
	failed: string,
	work: () => Promise<unknown>,
) {
	if (await doneOrAlert(failed, work)) toast(done);
}

/** The authors only know who asks by the name they go by in the app. */
export async function askToBeAuthor(tool: Tool) {
	const name = await queryClient.query(identityQueries.name());
	if (!name) return f7.views.main.router.navigate('/profile/name/');
	f7.dialog.confirm(
		m.tool_author_ask_confirm({ name: escapeHtml(name) }),
		escapeHtml(tool.name),
		() =>
			toastOnceDone(m.tool_author_asked(), m.tool_author_ask_failed(), () =>
				mutate(commands.askToBeAuthor(tool.id)),
			),
	);
}

export function leaveAuthors(tool: Tool, me: AuthorInfo) {
	f7.dialog.confirm(m.tool_author_leave_confirm(), escapeHtml(tool.name), () =>
		toastOnceDone(m.tool_author_left(), m.tool_author_leave_failed(), () =>
			mutate(commands.removeAuthor(tool.id, me.author)),
		),
	);
}

/** What an author may do with another one. */
export function offerAuthorActions(tool: Tool, author: AuthorInfo) {
	const name = escapeHtml(authorName(author));
	f7.actions
		.create({
			cssClass: 'author-actions',
			buttons: [
				[
					{
						text: m.tool_author_remove({ name }),
						color: 'red',
						onClick: () => removeAuthor(tool, author),
					},
				],
				[{ text: m.cancel(), strong: true }],
			],
		})
		.open();
}

function removeAuthor(tool: Tool, author: AuthorInfo) {
	f7.dialog.confirm(
		m.tool_author_remove_confirm({ name: escapeHtml(authorName(author)) }),
		escapeHtml(tool.name),
		() =>
			toastOnceDone(
				m.tool_author_removed(),
				m.tool_author_remove_failed(),
				() => mutate(commands.removeAuthor(tool.id, author.author)),
			),
	);
}

export const acceptAuthor = (tool: Tool, request: AuthorRequestInfo) =>
	toastOnceDone(
		m.author_request_accepted({ name: escapeHtml(request.name) }),
		m.author_request_failed(),
		() => mutate(commands.acceptAuthor(tool.id, request.hash)),
	);

export const declineAuthor = (tool: Tool, request: AuthorRequestInfo) =>
	toastOnceDone(m.author_request_declined(), m.author_request_failed(), () =>
		mutate(commands.declineAuthor(tool.id, request.hash)),
	);
