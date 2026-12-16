// Everything the person and the tool editor say to each other, typed or
// spoken, for as long as the editor is open, and the one request to the
// coding agent that runs meanwhile.
import { signal } from 'signalium';

import { backend } from '../backend';
import { m } from '../paraglide/messages.js';
import type { Line } from '../voice/voice';
import type { Access } from './access';
import type { Draft } from './draft';

export type Request = 'change' | 'question';

export interface ConversationLine extends Line {
	id: number;
	/** The request it waits for, while that runs. */
	awaiting?: Request;
}

export class Conversation {
	lines = signal<ConversationLine[]>([]);
	/** Nothing queues behind it. */
	running = signal<Request | undefined>(undefined);
	typed = signal('');
	private linesSaid = 0;
	private draft: Draft;
	private access: Access;

	constructor(draft: Draft, access: Access) {
		this.draft = draft;
		this.access = access;
	}

	/** Gives the line's id, to say it otherwise later. */
	say(from: Line['from'], text: string, awaiting?: Request): number {
		const id = this.linesSaid++;
		this.lines.value = [...this.lines.value, { id, from, text, awaiting }];
		return id;
	}

	/** What a line says now: a turn of a talk as it grows, or the answer
	 * that was awaited. */
	resay(id: number, text: string) {
		this.lines.value = this.lines.value.map(line =>
			line.id === id ? { id, from: line.from, text } : line,
		);
	}

	private unsay(id: number) {
		this.lines.value = this.lines.value.filter(line => line.id !== id);
	}

	/** The agent gateway refused a call with `why`: what is missing is
	 * offered, or the person is told their plan's credits are used up.
	 * Nothing if `why` is no such refusal; otherwise whether what was missing
	 * is there, once the person answered. */
	refused(why: string): Promise<boolean> | undefined {
		const refusal = this.access.refuse(why);
		if (refusal !== 'credits-used-up') return refusal?.granted;
		this.say('agent', m.plan_used_up());
		return Promise.resolve(false);
	}

	/** Both of the voice model's calls, and what is typed, end up here.
	 * Resolves with what to tell the person, and rejects with why it could
	 * not be done, as the voice model is told either. */
	async ask(request: Request, asked: string): Promise<string> {
		if (this.running.value)
			throw new Error('The tool editor is busy with another request.');
		this.running.value = request;
		const answer = this.say(
			'agent',
			request === 'change' ? m.editor_changing() : '',
			request,
		);
		try {
			const said =
				request === 'question'
					? await backend.editor.askQuestion(this.draft.editorId, asked)
					: await this.change(asked);
			this.resay(answer, said);
			return said;
		} catch (error) {
			const why = String(error);
			if (this.refused(why)) {
				this.unsay(answer);
				throw new Error('It needs signing in, or a plan. The person was told.');
			}
			const stopped = why === 'stopped';
			this.resay(
				answer,
				stopped ? m.editor_stopped() : m.editor_failed({ why }),
			);
			throw new Error(
				stopped ? 'The person stopped it. Nothing changed.' : why,
			);
		} finally {
			this.running.value = undefined;
		}
	}

	private async change(asked: string): Promise<string> {
		const change = await backend.editor.requestChange(
			this.draft.editorId,
			asked,
		);
		this.draft.took(change);
		return change.said;
	}

	/** Asks for what is typed, as a change. Says whether there was anything
	 * to send. */
	send(): boolean {
		const asked = this.typed.value.trim();
		if (!asked || this.running.value) return false;
		this.typed.value = '';
		const line = this.say('person', asked);
		this.ask('change', asked).catch(() => {
			// What a plan was offered for is still there to send once it is
			// bought.
			if (!this.access.offering.value) return;
			this.unsay(line);
			this.typed.value = asked;
		});
		return true;
	}

	stop() {
		return backend.editor.stopRequest(this.draft.editorId);
	}

	/** A change request opens with the coding agent saying what it does, from
	 * its files, and then bringing over what it and the newest version both
	 * changed. */
	async introduceRequest() {
		const { editorId } = this.draft;
		this.running.value = 'question';
		const description = this.say('agent', '', 'question');
		try {
			this.resay(
				description,
				await backend.editor.describeChangeRequest(editorId),
			);
		} catch (error) {
			const why = String(error);
			if (this.refused(why)) this.unsay(description);
			else this.resay(description, m.editor_failed({ why }));
		}
		this.running.value = 'change';
		const resolving = this.say('agent', m.editor_changing(), 'change');
		try {
			const resolved = await backend.editor.resolveConflicts(editorId);
			if (resolved.change) {
				this.resay(resolving, resolved.change.said);
				this.draft.took(resolved.change);
			} else {
				this.unsay(resolving);
			}
			if (resolved.leftOut.length > 0) {
				const files = resolved.leftOut.join(', ');
				this.say('agent', m.editor_request_left_out({ files }));
			}
		} catch (error) {
			this.resay(resolving, m.editor_failed({ why: String(error) }));
		} finally {
			this.running.value = undefined;
		}
	}
}
