// The live talk with the voice model: the tool editor opens in one, and the
// person goes between it and the text box. What is said in it is written
// in the conversation, and what the voice model asks for runs there.
import type { OrbState } from '../VoiceOrb.svelte';
import { toast } from '../dialogs';
import {
	type GatewayRefusalReason,
	gatewaySession,
	refusedOf,
} from '../gateway';
import { m } from '../paraglide/messages.js';
import { getLocale } from '../paraglide/runtime.js';
import {
	type Line,
	type Voice,
	startVoice,
	voiceInstructions,
	voiceOpening,
} from '../voice/voice';
import type { Conversation } from './conversation.svelte';
import type { Draft } from './draft';

/** A talk that lasted this long ran out of time, and is begun again. */
const MIN_TALK_BEFORE_RENEWAL_MS = 60_000;
/** A talk is paid for as long as it is open, also while nobody speaks: after
 * this long in silence it ends, back at home. */
const SILENCE_BEFORE_HANGING_UP_MS = 3 * 60_000;
const SILENCE_CHECK_INTERVAL_MS = 10_000;

export class LiveTalk {
	/** `off` at home, with the text box; `muted` by the person. */
	talkState = $state<'off' | 'connecting' | 'listening' | 'muted'>(
		'connecting',
	);
	speaking = $state(false);
	// The voice is no state of its own, only whether there is one.
	voice = $state.raw<Voice>();
	private talkedBefore = false;
	// The editor opens in its first talk, shown getting ready from the start
	// rather than at home for the moment before it begins.
	private firstTalkPending = true;
	private left = false;
	/** When either of them last spoke, or something was being done. */
	private lastActiveAt = 0;
	/** The turns still being said, as lines of the conversation that grow. */
	private turns: Partial<Record<Line['from'], string>> = {};
	private requestUnderWay?: Promise<string>;
	private draft: Draft;
	private conversation: Conversation;

	/** Within a component, for as long as it is there. */
	constructor(draft: Draft, conversation: Conversation) {
		this.draft = draft;
		this.conversation = conversation;
		$effect(() => this.hear());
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

	private hear() {
		this.voice?.setListening(this.talkState === 'listening');
	}

	get orbState(): OrbState {
		if (this.speaking) return 'speaking';
		const talkState = this.talkState;
		return talkState === 'listening' || talkState === 'muted'
			? talkState
			: 'connecting';
	}

	/** The first talk, unless the person began to type or left meanwhile. */
	beginFirst() {
		if (!this.left && this.firstTalkPending) this.begin();
	}

	/** `asked` when the person asked for it, and is told if it can't be
	 * had; otherwise the editor stays at home quietly. */
	async begin(asked = false) {
		if (this.voice || (this.talkState !== 'off' && !this.firstTalkPending))
			return;
		this.firstTalkPending = false;
		this.talkState = 'connecting';
		const startedAt = Date.now();
		const { draft, conversation } = this;
		try {
			const [session, { name, blank }] = await Promise.all([
				gatewaySession(),
				draft.readDraft(),
			]);
			const started = await startVoice(session, {
				instructions: voiceInstructions(
					name,
					blank,
					conversation.lines.map(({ from, text }) => ({ from, text })),
				),
				// It greets once, not each time a talk begins.
				opening: this.talkedBefore ? '' : voiceOpening(blank),
				requestUnderWay: this.requestUnderWay,
				language: getLocale() === 'en' ? 'en-US' : 'ca-ES',
				calls: {
					requestChange: request =>
						this.follow(conversation.ask('change', request)),
					askQuestion: question =>
						this.follow(conversation.ask('question', question)),
					stopRequest: () => conversation.stop(),
					nameTool: async asked =>
						`The tool is now called "${await draft.rename(asked)}".`,
				},
				onSaid: (said, newTurn, aboutRequest) => {
					// How a request ended is a line of the conversation already.
					if (aboutRequest) this.lastActiveAt = Date.now();
					else this.turnGrew('agent', said, newTurn);
				},
				onHeard: heard => this.turnGrew('person', heard, true),
				onSpeaking: now => (this.speaking = now),
				onClosed: ended => {
					// The person ended it: it is not renewed.
					if (this.talkState === 'off') return;
					this.clearEndedTalk();
					if (this.left) return;
					this.talkState = 'off';
					const refused = refusedOf(ended);
					if (refused) void this.beginOnceGranted(refused);
					else if (
						Date.now() - startedAt > MIN_TALK_BEFORE_RENEWAL_MS &&
						!this.silentForLong
					)
						this.begin();
				},
			});
			// The person ended it, or left, while it was getting ready.
			if (this.left || this.talkState !== 'connecting') return started.close();
			this.voice = started;
			// Not as a dropped talk begins again: with a microphone that brings
			// nothing, it would go on for ever, and be paid for.
			if (asked || !this.talkedBefore) this.lastActiveAt = Date.now();
			this.talkedBefore = true;
			this.talkState = 'listening';
		} catch (error) {
			this.talkState = 'off';
			if (asked) console.warn('The tool editor has no voice', error);
			const refused = refusedOf(error);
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

	/** As the conversation's, and the person talks again once what was
	 * missing is there. */
	private async beginOnceGranted(refused: GatewayRefusalReason) {
		if (await this.conversation.offerWhatIsMissingOrSayUsedUp(refused))
			this.begin(true);
	}

	private turnGrew(from: Line['from'], text: string, newTurn: boolean) {
		this.lastActiveAt = Date.now();
		const turn = this.turns[from];
		if (newTurn || turn === undefined)
			this.turns[from] = this.conversation.addLineOnlyForPerson(from, text);
		else this.conversation.replaceLineText(turn, text);
	}

	private clearEndedTalk() {
		this.voice = undefined;
		this.speaking = false;
		this.turns = {};
	}

	/** Back home, to the text box: what was said stays in the conversation. */
	end() {
		// Typing before the first talk began: it does not begin.
		this.firstTalkPending = false;
		this.talkState = 'off';
		this.voice?.close();
		this.clearEndedTalk();
	}

	toggleMute() {
		const talkState = this.talkState;
		if (talkState !== 'listening' && talkState !== 'muted') return;
		this.talkState = talkState === 'listening' ? 'muted' : 'listening';
		this.lastActiveAt = Date.now();
		// Within the person's tap, which is when a webview lets sound wake.
		this.hear();
	}

	leave() {
		this.left = true;
		this.voice?.close();
	}
}
