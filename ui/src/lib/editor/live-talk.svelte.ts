import type { OrbState } from '../VoiceOrb.svelte';
import { toast } from '../dialogs';
import { type GatewayRefusalReason, refusalReasonOf } from '../gateway';
import { m } from '../paraglide/messages.js';
import {
	type ChangeRequestDescription,
	type EditorNews,
	type TalkStart,
	talkOpening,
} from '../voice/agent';
import { type Line, type Voice, startVoice } from '../voice/voice';
import type { Conversation } from './conversation.svelte';
import type { Draft } from './draft';

/** A talk that lasted this long ran out of time, and is begun again. */
const MIN_TALK_BEFORE_RENEWAL_MS = 60_000;
/** A talk is paid for as long as it is open, also while nobody speaks. */
const SILENCE_BEFORE_HANGING_UP_MS = 3 * 60_000;
const SILENCE_CHECK_INTERVAL_MS = 10_000;

export class LiveTalk {
	/** `off` is at the text box. */
	talkState = $state<'off' | 'connecting' | 'listening' | 'paused'>(
		'connecting',
	);
	speaking = $state(false);
	voice = $state.raw<Voice>();
	private talkedBefore = false;
	// Shown getting ready from the start, not at the text box for a moment.
	private firstTalkPending = true;
	private left = false;
	private lastActiveAt = 0;
	/** The ids of the lines still being said. */
	private growingLineIds: Partial<Record<Line['from'], string>> = {};
	private requestUnderWay?: Promise<string>;
	private descriptionToReadAloud?: ChangeRequestDescription;
	private untoldByDroppedTalk: EditorNews[] = [];
	private draft: Draft;
	private conversation: Conversation;

	/** Within a component, for its effects. */
	constructor(draft: Draft, conversation: Conversation) {
		this.draft = draft;
		this.conversation = conversation;
		$effect(() => this.applyPause());
		$effect(() => {
			const checking = setInterval(
				() => this.hangUpAfterSilence(),
				SILENCE_CHECK_INTERVAL_MS,
			);
			return () => clearInterval(checking);
		});
	}

	private get silentForLong() {
		return Date.now() - this.lastActiveAt > SILENCE_BEFORE_HANGING_UP_MS;
	}

	private hangUpAfterSilence() {
		if (!this.voice) return;
		// Not while it speaks: sound that a webview holds back never ends.
		if (this.conversation.running) {
			this.lastActiveAt = Date.now();
		} else if (this.silentForLong) this.end();
	}

	private applyPause() {
		this.voice?.setPaused(this.talkState === 'paused');
	}

	get orbState(): OrbState {
		const talkState = this.talkState;
		if (talkState === 'listening')
			return this.speaking ? 'speaking' : 'listening';
		return talkState === 'paused' ? 'paused' : 'connecting';
	}

	beginFirst(descriptionToReadAloud?: ChangeRequestDescription) {
		this.descriptionToReadAloud = descriptionToReadAloud;
		if (!this.left && this.firstTalkPending) this.begin();
	}

	private talkStart(): TalkStart {
		if (this.talkedBefore) return 'wait';
		if (this.descriptionToReadAloud)
			return { readAloud: this.descriptionToReadAloud };
		// Not over what is already shown, such as what they typed.
		return this.conversation.lines.length === 0 ? 'greet' : 'wait';
	}

	/** `asked` by the person, who is then told if it can't be had. One that
	 * takes over from a paused talk is `startsPaused`. */
	async begin(asked = false, startsPaused = false) {
		if (this.voice || (this.talkState !== 'off' && !this.firstTalkPending))
			return;
		this.firstTalkPending = false;
		this.talkState = 'connecting';
		const startedAt = Date.now();
		const { draft, conversation } = this;
		try {
			const { name, blank } = await draft.readDraft();
			const start = this.talkStart();
			const started = await startVoice({
				opening: talkOpening({
					toolName: name,
					isBlank: blank,
					before: conversation.lines.map(({ from, text }) => ({ from, text })),
					start,
				}),
				answersOpening: start !== 'wait',
				hidesAnswerToOpening: typeof start === 'object',
				silentUntilPersonTalks: asked && start === 'wait',
				requestUnderWay: this.requestUnderWay,
				untoldByEarlierTalk: this.untoldByDroppedTalk,
				calls: {
					requestChange: request =>
						this.follow(conversation.ask('change', request)),
					askQuestion: question =>
						this.follow(conversation.ask('question', question)),
					stopRequest: () => conversation.stop(),
					pauseTalk: () => this.pause(),
					nameTool: async asked =>
						`The tool is now called "${await draft.rename(asked)}".`,
				},
				// All it says is shown, also how a request ended, which the
				// conversation has a line of already.
				onSaid: (said, newTurn) => this.turnGrew('agent', said, newTurn),
				onHeard: heard => this.turnGrew('person', heard, true),
				onSpeaking: now => (this.speaking = now),
				onClosed: (ended, untold) => {
					// The person ended it: it is not renewed.
					if (this.talkState === 'off') return;
					const wasPaused = this.talkState === 'paused';
					this.untoldByDroppedTalk.push(...untold);
					this.clearEndedTalk();
					if (this.left) return;
					this.talkState = 'off';
					const refused = refusalReasonOf(ended);
					if (refused) void this.beginOnceGranted(refused);
					else if (
						Date.now() - startedAt > MIN_TALK_BEFORE_RENEWAL_MS &&
						!this.silentForLong
					)
						this.begin(false, wasPaused);
				},
			});
			// The person ended it, or left, while it was getting ready.
			if (this.left || this.talkState !== 'connecting') return started.close();
			this.voice = started;
			this.untoldByDroppedTalk = [];
			// Not as a dropped talk begins again: with a microphone that brings
			// nothing it would go on, and be paid for, for ever.
			if (asked || !this.talkedBefore) this.lastActiveAt = Date.now();
			this.talkedBefore = true;
			this.talkState = startsPaused ? 'paused' : 'listening';
		} catch (error) {
			this.talkState = 'off';
			if (asked) console.warn('The tool editor has no voice', error);
			const refused = refusalReasonOf(error);
			if (refused) void this.beginOnceGranted(refused);
			if (refused || !asked) return;
			const noMicrophone =
				error instanceof DOMException || !navigator.mediaDevices?.getUserMedia;
			toast(
				noMicrophone ? m.editor_no_microphone() : m.editor_voice_unavailable(),
				3500,
			);
		}
	}

	/** For the next talk to tell how it ends, if this one is over by then. */
	private follow(request: Promise<string>) {
		if (this.conversation.running && this.requestUnderWay) return request;
		this.requestUnderWay = request;
		const forget = () => (this.requestUnderWay = undefined);
		request.then(forget, forget);
		return request;
	}

	private async beginOnceGranted(refused: GatewayRefusalReason) {
		if (await this.conversation.handleGatewayRefusal(refused)) this.begin(true);
	}

	private turnGrew(from: Line['from'], text: string, newTurn: boolean) {
		this.lastActiveAt = Date.now();
		const turn = this.growingLineIds[from];
		if (newTurn || turn === undefined)
			this.growingLineIds[from] = this.conversation.addLineOnlyForPerson(
				from,
				text,
			);
		else this.conversation.replaceLineText(turn, text);
	}

	private clearEndedTalk() {
		this.voice = undefined;
		this.speaking = false;
		this.growingLineIds = {};
	}

	end() {
		// Typing before the first talk began: it does not begin.
		this.firstTalkPending = false;
		this.talkState = 'off';
		this.voice?.close();
		this.clearEndedTalk();
	}

	pause() {
		if (this.talkState !== 'listening') return;
		this.talkState = 'paused';
		this.lastActiveAt = Date.now();
		this.applyPause();
	}

	goOn() {
		if (this.talkState !== 'paused') return;
		this.talkState = 'listening';
		this.lastActiveAt = Date.now();
		// Within the person's tap, which is when a webview lets sound wake.
		this.applyPause();
	}

	leave() {
		this.left = true;
		this.voice?.close();
	}
}
