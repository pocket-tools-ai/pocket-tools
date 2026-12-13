<script lang="ts">
	import {
		mdiCheck,
		mdiClose,
		mdiContentSave,
		mdiMicrophone,
		mdiMicrophoneOff,
		mdiSend,
		mdiWaveform,
	} from '@mdi/js';
	import {
		BlockFooter,
		Button,
		Card,
		Link,
		Message,
		Messages,
		Navbar,
		Page,
		Preloader,
		Toolbar,
		f7,
	} from 'framework7-svelte';
	import { tick, untrack } from 'svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import PlanSheet from '../lib/PlanSheet.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import VoiceOrb, { type Talk } from '../lib/VoiceOrb.svelte';
	import { backend } from '../lib/backend';
	import { toast, withPreloader } from '../lib/dialogs';
	import { escapeHtml } from '../lib/html';
	import { m } from '../lib/paraglide/messages.js';
	import { getLocale } from '../lib/paraglide/runtime.js';
	import { forgetSession, resumeSession } from '../lib/account';
	import { findPlan } from '../lib/plan';
	import {
		type Dictation,
		type Line,
		type Voice,
		startDictation,
		startVoice,
		voiceInstructions,
		voiceOpening,
	} from '../lib/voice/voice';

	let {
		f7route,
		f7router,
	}: {
		f7route: {
			params: { editorId: string };
			query: {
				name?: string;
				fresh?: string;
				suggest?: string;
				request?: string;
			};
		};
		f7router: { back(): void };
	} = $props();

	/** It changes here, by renaming. */
	let name = $state(untrack(() => f7route.query.name ?? ''));
	/** A tool that begins here, from nothing. */
	const fresh = $derived(f7route.query.fresh !== undefined);
	/** Someone else's tool: what is done here is suggested to its author. */
	const suggesting = $derived(f7route.query.suggest !== undefined);
	/** A change request its author tries, to accept or decline. */
	const tryingRequest = $derived(f7route.query.request !== undefined);
	const editorId = $derived(f7route.params.editorId);
	const api = $derived(backend.draftApi(editorId));
	const language = getLocale() === 'en' ? 'en-US' : 'ca-ES';

	type Request = 'change' | 'question';
	/** The one request that runs, if one does: nothing queues behind it. */
	let running = $state<Request>();
	let reloadCount = $state(0);
	let typed = $state('');
	let changed = $state(false);
	/** A change request went through: the tool is no longer blank. */
	let built = $state(false);
	/** A new tool, empty yet: the editor asks which tool it will be. */
	const begins = $derived(fresh && !built);

	/** A line of the conversation, and the request it waits for while that
	 * runs. */
	interface ConversationLine extends Line {
		id: number;
		awaiting?: Request;
	}
	/** Everything the person and the editor said to each other, typed or
	 * spoken, for as long as the editor is open. */
	let conversation = $state<ConversationLine[]>([]);
	let lineCount = 0;
	/** The turns of the live talk still being said, as lines that grow. */
	let personTurn: ConversationLine | undefined;
	let voiceTurn: ConversationLine | undefined;

	/** `off` at home, with the text box; `muted` by the person. */
	let live = $state<'off' | 'connecting' | 'listening' | 'muted'>('off');
	let speaking = $state(false);
	let voice = $state.raw<Voice>();
	let talkedBefore = false;

	let dictation = $state.raw<Dictation>();
	let dictating = $state<'off' | 'starting' | 'on' | 'finishing'>('off');
	/** What was in the text box before dictation added to it. */
	let typedBeforeDictation = '';

	/** Whether the phone's store has a plan for the models. */
	let hasPlan = false;
	/** What is missing to use the models, while it is being offered. */
	let offering = $state<'sign-in' | 'plan'>();
	/** What the person tried when it was found missing, to try again once
	 * it is there. */
	let afterOffer: (() => void) | undefined;

	/** The draft was handed in or dropped. */
	let settled = false;
	let left = false;

	let scroller = $state<HTMLElement>();
	let textBox = $state<HTMLTextAreaElement>();
	/** How much taller than one line the text box grew. */
	let textBoxGrowth = $state(0);

	function say(
		from: Line['from'],
		text: string,
		awaiting?: Request,
	): ConversationLine {
		conversation.push({ id: lineCount++, from, text, awaiting });
		return conversation[conversation.length - 1];
	}

	function unsay(line: ConversationLine) {
		const at = conversation.indexOf(line);
		if (at >= 0) conversation.splice(at, 1);
	}

	/** The agent gateway refused a call, with this word: nobody is signed
	 * in, or no plan pays. What is missing is offered, unless the plan is
	 * there and its week's credits are used up. Says whether it was that. */
	function refused(why: string, retry?: () => void): boolean {
		if (why === 'signed-out') {
			forgetSession();
			offering = 'sign-in';
		} else if (why === 'unpaid') {
			if (hasPlan) say('agent', m.plan_used_up());
			else offering = 'plan';
		}
		afterOffer = offering ? retry : undefined;
		return why === 'signed-out' || why === 'unpaid';
	}

	async function offered(done: boolean) {
		const was = offering;
		offering = undefined;
		const retry = afterOffer;
		afterOffer = undefined;
		if (!done) return;
		// A plan bought before signing in is handed over now.
		hasPlan = was === 'plan' || (await findPlan());
		retry?.();
	}

	/** Why voice or dictation can't be had, as the person is told it. */
	function noVoice(error: unknown, retry: () => void) {
		console.warn('The tool editor has no voice', error);
		const why = error instanceof Error ? error.message : String(error);
		if (refused(why, retry)) return;
		const noMicrophone =
			error instanceof DOMException || !navigator.mediaDevices?.getUserMedia;
		toast(
			noMicrophone ? m.editor_no_microphone() : m.editor_voice_unavailable(),
			3500,
		);
	}

	/** Both of the voice model's calls, and what is typed, end up here. */
	async function ask(request: Request, asked: string): Promise<string> {
		if (running)
			throw new Error('The tool editor is busy with another request.');
		running = request;
		// A change is not talked over: only Stop interrupts it.
		if (request === 'change') voice?.setListening(false);
		const answer = say(
			'agent',
			request === 'change' ? m.editor_changing() : m.editor_thinking(),
			request,
		);
		try {
			if (request === 'question') {
				answer.text = await backend.askQuestion(editorId, asked);
				return answer.text;
			}
			const told = await backend.requestChange(editorId, asked);
			if (told.changed) {
				changed = true;
				built = true;
				name = told.name || name;
				reloadCount++;
			}
			answer.text = told.said;
			return told.said;
		} catch (error) {
			const why = String(error);
			if (refused(why)) {
				unsay(answer);
				throw new Error('It needs signing in, or a plan. The person was told.');
			}
			const stopped = why === 'stopped';
			answer.text = stopped ? m.editor_stopped() : m.editor_failed({ why });
			throw new Error(
				stopped ? 'The person stopped it. Nothing changed.' : why,
			);
		} finally {
			answer.awaiting = undefined;
			running = undefined;
			voice?.setListening(live === 'listening');
		}
	}

	function send() {
		const asked = typed.trim();
		if (!asked || running || dictating !== 'off') return;
		typed = '';
		const line = say('person', asked);
		ask('change', asked).catch(() => {
			// What a plan was offered for is still there to send once it is
			// bought.
			if (!offering) return;
			unsay(line);
			typed = asked;
		});
	}

	const stop = () => backend.stopRequest(editorId);

	/** Also while a change runs: the name is then given once it is over. */
	async function rename(asked: string): Promise<string> {
		name = await backend.renameDraft(editorId, asked);
		changed = true;
		reloadCount++;
		return name;
	}

	function offerToRename() {
		f7.dialog.prompt(
			m.editor_rename_prompt(),
			m.editor_rename(),
			typed => {
				if (!typed.trim()) return;
				rename(typed).catch(error =>
					f7.dialog.alert(escapeHtml(String(error)), m.editor_rename()),
				);
			},
			undefined,
			escapeHtml(name),
		);
	}

	/** Starts a live talk. `asked` when the person asked for it, and is told
	 * if it can't be had; otherwise the editor stays at home quietly. */
	async function talk(asked = false) {
		if (voice || live !== 'off') return;
		live = 'connecting';
		const startedAt = Date.now();
		try {
			const session = await backend.voiceSession();
			const started = await startVoice(session, {
				instructions: voiceInstructions(
					name,
					begins,
					conversation.map(({ from, text }) => ({ from, text })),
				),
				// It greets once, not each time a talk begins.
				opening: talkedBefore ? '' : voiceOpening(begins),
				language,
				calls: {
					requestChange: request => ask('change', request),
					askQuestion: question => ask('question', question),
					nameTool: async asked =>
						`The tool is now called "${await rename(asked)}".`,
					stop,
				},
				onSaid: (said, newTurn) => {
					if (newTurn || !voiceTurn) voiceTurn = say('agent', said);
					else voiceTurn.text = said;
				},
				onHeard: (heard, newTurn) => {
					if (newTurn || !personTurn) personTurn = say('person', heard);
					else personTurn.text = heard;
				},
				onSpeaking: now => (speaking = now),
				onClosed: why => {
					voice = undefined;
					speaking = false;
					personTurn = voiceTurn = undefined;
					if (left) return;
					live = 'off';
					// A talk only lasts so long: one that did is renewed.
					if (
						!refused(why, () => talk(true)) &&
						Date.now() - startedAt > 60_000
					)
						talk();
				},
			});
			// The person ended it, or left, while it was getting ready.
			if (left || live !== 'connecting') return started.close();
			voice = started;
			talkedBefore = true;
			live = 'listening';
			if (running === 'change') started.setListening(false);
		} catch (error) {
			live = 'off';
			const retry = () => talk(true);
			if (asked) noVoice(error, retry);
			else
				refused(error instanceof Error ? error.message : String(error), retry);
		}
	}

	/** Back home, to the text box: what was said stays in the conversation. */
	function endTalk() {
		voice?.close();
		voice = undefined;
		live = 'off';
		speaking = false;
		personTurn = voiceTurn = undefined;
	}

	function toggleMute() {
		if (live !== 'listening' && live !== 'muted') return;
		live = live === 'listening' ? 'muted' : 'listening';
		voice?.setListening(live === 'listening' && running !== 'change');
	}

	/** Dictation writes what the person says into the text box, after what
	 * was there, for them to change before they send it. */
	async function dictate() {
		if (dictating !== 'off' || live !== 'off') return;
		dictating = 'starting';
		typedBeforeDictation = typed.trimEnd();
		const withDictated = (heard: string) =>
			[typedBeforeDictation, heard].filter(Boolean).join(' ');
		try {
			const session = await backend.voiceSession();
			const started = await startDictation(session, {
				language,
				onHeard: heard => (typed = withDictated(heard)),
				onClosed: why => {
					dictation = undefined;
					dictating = 'off';
					if (!left) noVoice(new Error(why), dictate);
				},
			});
			if (left || dictating !== 'starting') return started.cancel();
			dictation = started;
			dictating = 'on';
		} catch (error) {
			dictating = 'off';
			noVoice(error, dictate);
		}
	}

	async function finishDictating() {
		const finishing = dictation;
		if (!finishing || dictating !== 'on') return;
		dictating = 'finishing';
		const heard = await finishing.finish();
		typed = [typedBeforeDictation, heard].filter(Boolean).join(' ');
		dictation = undefined;
		dictating = 'off';
		await tick();
		textBox?.focus();
	}

	const talking = $derived<Talk>(
		running
			? 'working'
			: speaking
				? 'speaking'
				: live === 'listening'
					? 'listening'
					: live === 'muted'
						? 'muted'
						: 'connecting',
	);

	const orbLabel = $derived(
		{
			connecting: m.editor_voice_connecting(),
			listening: m.editor_voice_listening(),
			muted: m.editor_voice_muted(),
			speaking: m.editor_voice_speaking(),
			working: m.editor_voice_working(),
		}[talking],
	);

	// The newest line in sight, as it is said.
	$effect(() => {
		const shown = conversation.map(line => line.text).join('\n');
		if (scroller && shown) scroller.scrollTop = scroller.scrollHeight;
	});

	// Up to a few lines, as what is typed or dictated grows.
	$effect(() => {
		const box = textBox;
		if (!box || typed === undefined) return;
		box.style.height = '';
		const oneLine = box.clientHeight;
		const needed = Math.min(box.scrollHeight, oneLine * 3);
		if (needed > oneLine) box.style.height = `${needed}px`;
		textBoxGrowth = Math.max(0, needed - oneLine);
	});

	/** A change request opens with the coding agent saying what it does, from
	 * its files, and then bringing over what it and the newest version both
	 * changed. */
	async function introduceRequest() {
		running = 'question';
		const description = say('agent', m.editor_request_reading(), 'question');
		try {
			description.text = await backend.describeChangeRequest(editorId);
		} catch (error) {
			const why = String(error);
			if (refused(why)) unsay(description);
			else description.text = m.editor_failed({ why });
		} finally {
			description.awaiting = undefined;
			running = undefined;
		}
		running = 'change';
		const resolving = say('agent', m.editor_changing(), 'change');
		try {
			const resolved = await backend.resolveConflicts(editorId);
			if (resolved.change) {
				resolving.text = resolved.change.said;
				if (resolved.change.changed) {
					name = resolved.change.name || name;
					reloadCount++;
				}
			} else {
				unsay(resolving);
			}
			if (resolved.leftOut.length > 0) {
				const files = resolved.leftOut.join(', ');
				say('agent', m.editor_request_left_out({ files }));
			}
		} catch (error) {
			resolving.text = m.editor_failed({ why: String(error) });
		} finally {
			resolving.awaiting = undefined;
			running = undefined;
		}
	}

	// The editor starts in a live talk, a new tool's as an existing one's,
	// once it is known who is signed in and whether the store has their plan;
	// a change request once the coding agent has said what it does.
	// Leaving the editor any way drops the draft, unless the person was done.
	$effect(() => {
		const opened = editorId;
		untrack(async () => {
			await resumeSession();
			hasPlan = await findPlan();
			if (!left && tryingRequest) await introduceRequest();
			if (!left) talk();
		});
		return () => {
			left = true;
			voice?.close();
			dictation?.cancel();
			if (!settled) backend.discardEditing(opened);
		};
	});

	async function finish() {
		const [going, failed] = tryingRequest
			? [m.editor_accepting(), m.editor_accept_failed()]
			: suggesting
				? [m.editor_sending(), m.editor_send_failed()]
				: [m.editor_finishing(), m.editor_finish_failed()];
		const finished = await withPreloader(going, failed, () =>
			backend.finishEditing(editorId),
		);
		// It failed, and the draft stays to try again; null is nothing changed.
		if (finished === undefined) return;
		settled = true;
		f7router.back();
		if (!finished) return;
		if (finished.kind === 'created') {
			toast(m.editor_created({ name: escapeHtml(name) }), 2500);
			return;
		}
		if (finished.kind === 'accepted') {
			toast(m.tool_change_request_accepted());
			return;
		}
		const told =
			finished.kind === 'published'
				? m.tool_edit_published()
				: m.tool_edit_requested();
		f7.dialog.alert(told, escapeHtml(name));
	}

	async function decline() {
		const declined = await withPreloader(
			m.editor_declining(),
			m.editor_decline_failed(),
			async () => {
				await backend.declineChangeRequest(editorId);
				return true;
			},
		);
		if (!declined) return;
		settled = true;
		f7router.back();
		toast(m.tool_change_request_declined());
	}

	function discard() {
		if (!changed) return f7router.back();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			f7router.back(),
		);
	}

	const sameAsBefore = (at: number) =>
		conversation[at - 1]?.from === conversation[at].from;
	const sameAsAfter = (at: number) =>
		conversation[at + 1]?.from === conversation[at].from;
</script>

<Page
	name="tool-editor"
	class={live === 'off' ? '' : 'talking'}
	data-testid="tool-editor-page"
>
	<!-- Through its snippets: what is passed as children comes after the title. -->
	<Navbar>
		{#snippet title()}
			<button
				type="button"
				class="name"
				onclick={offerToRename}
				aria-label={m.editor_rename()}
				data-testid="editor-name"
			>
				{name}
			</button>
		{/snippet}
		{#snippet left()}
			<Link
				iconOnly
				onclick={discard}
				aria-label={m.editor_close()}
				data-testid="editor-discard"
			>
				<MdiIcon path={mdiClose} />
			</Link>
		{/snippet}
		{#snippet right()}
			{#if tryingRequest}
				<Link
					onclick={decline}
					disabled={running !== undefined}
					data-testid="editor-decline"
				>
					{m.editor_decline()}
				</Link>
				<Link
					onclick={finish}
					disabled={running !== undefined}
					data-testid="editor-accept"
				>
					<strong>{m.editor_accept()}</strong>
				</Link>
			{:else if suggesting}
				<Link
					onclick={finish}
					disabled={running !== undefined}
					data-testid="editor-done"
				>
					{m.editor_suggest()}
				</Link>
			{:else}
				<Link
					iconOnly
					onclick={finish}
					disabled={running !== undefined}
					aria-label={m.editor_save()}
					data-testid="editor-done"
				>
					<MdiIcon path={mdiContentSave} />
				</Link>
			{/if}
		{/snippet}
	</Navbar>

	<!-- One bar, which Framework7 places once: at home a text box, in a live
	     talk a circle that moves with whoever talks. -->
	<Toolbar bottom class={live === 'off' ? 'messagebar' : 'talking'}>
		{#if live === 'off'}
			<div class="messagebar-area">
				<textarea
					bind:this={textBox}
					bind:value={typed}
					rows="1"
					placeholder={dictating === 'off'
						? begins
							? m.editor_new_tool_question()
							: m.editor_placeholder()
						: m.editor_dictating()}
					readonly={dictating !== 'off'}
					enterkeyhint="send"
					onkeydown={event => {
						if (event.key !== 'Enter' || event.shiftKey || event.isComposing)
							return;
						event.preventDefault();
						send();
					}}
					data-testid="editor-typed"
				></textarea>
			</div>
			{#if dictating === 'off' || dictating === 'starting'}
				<Link
					iconOnly
					onclick={dictate}
					class={dictating === 'starting' ? 'starting' : ''}
					aria-label={m.editor_dictate()}
					data-testid="editor-dictate"
				>
					<MdiIcon path={mdiMicrophone} />
				</Link>
			{:else}
				<Link
					iconOnly
					onclick={finishDictating}
					class="dictating"
					aria-label={m.editor_dictate_done()}
					data-testid="editor-dictate-done"
				>
					<MdiIcon path={mdiCheck} />
				</Link>
			{/if}
			{#if typed.trim() || dictating !== 'off'}
				<Link
					iconOnly
					onclick={send}
					disabled={running !== undefined || dictating !== 'off'}
					aria-label={m.editor_send()}
					data-testid="editor-send"
				>
					<MdiIcon path={mdiSend} />
				</Link>
			{:else}
				<Link
					iconOnly
					onclick={() => talk(true)}
					aria-label={m.editor_talk()}
					data-testid="editor-talk"
				>
					<MdiIcon path={mdiWaveform} />
				</Link>
			{/if}
		{:else}
			<Link
				iconOnly
				onclick={toggleMute}
				disabled={live === 'connecting'}
				aria-label={live === 'muted' ? m.editor_unmute() : m.editor_mute()}
				data-testid="editor-mute"
			>
				<MdiIcon path={live === 'muted' ? mdiMicrophoneOff : mdiMicrophone} />
			</Link>
			<VoiceOrb {voice} talk={talking} label={orbLabel} />
			<Link
				iconOnly
				onclick={endTalk}
				aria-label={m.editor_end_talk()}
				data-testid="editor-end-talk"
			>
				<MdiIcon path={mdiClose} />
			</Link>
		{/if}
	</Toolbar>

	<div class="editor" style:padding-bottom="{textBoxGrowth}px">
		<!-- The tool as it would be, like a phone inside the phone. -->
		<Card outline class={running === 'change' ? 'tool changing' : 'tool'}>
			<!-- Anew after each change: what the one before subscribed to and
			     waited for ends with it. -->
			{#key reloadCount}
				<ToolFrame {api} src={backend.draftUrl(editorId, 'index.html')} />
			{/key}
			{#if running === 'change'}
				<div class="veil" data-testid="editor-changing">
					<Preloader />
					<span>{m.editor_changing()}</span>
					<Button round small fill onclick={stop} data-testid="editor-stop">
						{m.editor_stop()}
					</Button>
				</div>
			{/if}
		</Card>
		<div
			class="conversation"
			bind:this={scroller}
			aria-live="polite"
			data-testid="editor-conversation"
		>
			{#if conversation.length === 0}
				<BlockFooter>
					{begins ? m.editor_new_tool_question() : m.editor_hint()}
				</BlockFooter>
			{:else}
				<Messages init={false}>
					{#each conversation as line, at (line.id)}
						<Message
							type={line.from === 'person' ? 'sent' : 'received'}
							text={line.text}
							typing={line.awaiting !== undefined}
							first={!sameAsBefore(at)}
							last={!sameAsAfter(at)}
							tail={!sameAsAfter(at)}
							class={line.awaiting ? 'awaiting' : ''}
							data-testid={line.from === 'person'
								? 'editor-person-line'
								: 'editor-agent-line'}
						/>
					{/each}
				</Messages>
			{/if}
		</div>
		{#if offering}
			<PlanSheet step={offering} onclose={offered} />
		{/if}
	</div>
</Page>

<style>
	/* A title that renames, without looking like more than the title. */
	.name {
		max-width: 100%;
		overflow: hidden;
		border: 0;
		padding: 0;
		background: none;
		color: inherit;
		font: inherit;
		text-overflow: ellipsis;
		white-space: nowrap;
		text-decoration: underline dotted;
		text-decoration-color: var(--f7-navbar-subtitle-text-color, currentColor);
		text-underline-offset: 4px;
		cursor: pointer;
	}

	.editor {
		display: flex;
		flex-direction: column;
		height: 100%;
		box-sizing: border-box;
	}

	/* The tool keeps most of the screen: that is where changes show. */
	.editor :global(.tool) {
		position: relative;
		flex: 1 1 60%;
		min-height: 0;
		overflow: hidden;
		/* Rounds the frame's corners in every webview. */
		isolation: isolate;
	}

	.editor :global(.tool.changing iframe) {
		opacity: 0.35;
		pointer-events: none;
	}

	.veil {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 16px;
	}

	.conversation {
		flex: 0 1 auto;
		max-height: 40%;
		overflow-y: auto;
		overscroll-behavior: contain;
	}

	/* On the page's own ground, which iOS's messages would paint white. */
	.conversation :global(.messages) {
		background: none;
		min-height: 0;
		padding-top: 4px;
		padding-bottom: 8px;
	}

	/* What is said while a request runs: dots that wait with the words. */
	.conversation :global(.message.awaiting .message-text) {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	/* Room for the circle. The page's content makes room by the same
	   measure. */
	:global(.page.talking) {
		--f7-toolbar-height: 76px;
	}

	:global(.toolbar.talking .toolbar-inner) {
		justify-content: space-between;
	}

	textarea {
		display: block;
		resize: none;
	}

	/* Dictation listens: its button says so. */
	:global(.messagebar .link.dictating),
	:global(.messagebar .link.starting) {
		color: var(--f7-theme-color);
		animation: listening 1.6s ease-in-out infinite;
	}

	@keyframes listening {
		50% {
			opacity: 0.45;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		:global(.messagebar .link.dictating),
		:global(.messagebar .link.starting) {
			animation: none;
		}
	}
</style>
