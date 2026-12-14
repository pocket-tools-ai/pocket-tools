<script lang="ts">
	import {
		mdiCheck,
		mdiClose,
		mdiContentSave,
		mdiKeyboardOutline,
		mdiSend,
		mdiStop,
		mdiWaveform,
	} from '@mdi/js';
	import {
		Link,
		Message,
		Messagebar,
		Messages,
		Page,
		Preloader,
		Toolbar,
		ToolbarPane,
		f7,
	} from 'framework7-svelte';
	import { tick, untrack } from 'svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import PlanSheet from '../lib/PlanSheet.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import VoiceOrb, { type Talk } from '../lib/VoiceOrb.svelte';
	import { backend } from '../lib/backend';
	import { toast } from '../lib/dialogs';
	import { escapeHtml } from '../lib/html';
	import { m } from '../lib/paraglide/messages.js';
	import { getLocale } from '../lib/paraglide/runtime.js';
	import { forgetSession, resumeSession } from '../lib/account';
	import { findPlan } from '../lib/plan';
	import {
		type Line,
		type Voice,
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
	const typing = $derived(typed.trim() !== '');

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

	/** Why voice can't be had, as the person is told it. */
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
			request === 'change' ? m.editor_changing() : '',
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
		if (!asked || running) return;
		typed = '';
		// Through Framework7, which also shrinks the box back to one line.
		f7.messagebar.get('.page-current .messagebar')?.clear();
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
	const changing = $derived(running === 'change');

	/** Also while a change runs: the name is then given once it is over. */
	async function rename(asked: string): Promise<string> {
		name = await backend.renameDraft(editorId, asked);
		changed = true;
		reloadCount++;
		return name;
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
					// The person ended it: it is not renewed.
					if (live === 'off') return;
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
		live = 'off';
		voice?.close();
		voice = undefined;
		speaking = false;
		personTurn = voiceTurn = undefined;
	}

	async function typeInstead() {
		endTalk();
		await tick();
		document.querySelector<HTMLElement>('#editor-typed')?.focus();
	}

	function toggleMute() {
		if (live !== 'listening' && live !== 'muted') return;
		live = live === 'listening' ? 'muted' : 'listening';
		voice?.setListening(live === 'listening' && running !== 'change');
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

	/** A change request opens with the coding agent saying what it does, from
	 * its files, and then bringing over what it and the newest version both
	 * changed. */
	async function introduceRequest() {
		running = 'question';
		const description = say('agent', '', 'question');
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
			if (!settled) backend.discardEditing(opened);
		};
	});

	/** Saving or declining runs: the buttons wait for it, with nothing over
	 * the screen. */
	let settling = $state(false);

	/** Hands the draft in, or drops it, by `work`. If it fails, the person is
	 * told why under `failedTitle`, and it gives `undefined`. */
	async function settle<T>(
		failedTitle: string,
		work: () => Promise<T>,
	): Promise<T | undefined> {
		settling = true;
		try {
			return await work();
		} catch (error) {
			const why = error instanceof Error ? error.message : String(error);
			f7.dialog.alert(escapeHtml(why), failedTitle);
			return undefined;
		} finally {
			settling = false;
		}
	}

	async function finish() {
		const failed = tryingRequest
			? m.editor_accept_failed()
			: suggesting
				? m.editor_send_failed()
				: m.editor_finish_failed();
		const finished = await settle(failed, () =>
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
		toast(
			finished.kind === 'published'
				? m.tool_edit_published()
				: m.tool_edit_requested(),
		);
	}

	async function decline() {
		const declined = await settle(m.editor_decline_failed(), async () => {
			await backend.declineChangeRequest(editorId);
			return true;
		});
		if (!declined) return;
		settled = true;
		f7router.back();
		toast(m.tool_change_request_declined());
	}

	const sameAsBefore = (at: number) =>
		conversation[at - 1]?.from === conversation[at].from;
	const sameAsAfter = (at: number) =>
		conversation[at + 1]?.from === conversation[at].from;

	/** Saving, sending a suggestion and accepting a request are asked once
	 * more: none of them can be taken back from here. */
	function confirmFinish() {
		if (!changed && !tryingRequest) return finish();
		const asked = tryingRequest
			? m.editor_accept_confirm()
			: suggesting
				? m.editor_suggest_confirm()
				: fresh
					? m.editor_create_confirm()
					: m.editor_save_confirm();
		f7.dialog.confirm(asked, escapeHtml(name), finish);
	}

	function discard() {
		if (!changed) return f7router.back();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			f7router.back(),
		);
	}
</script>

<Page name="tool-editor" pageContent={false} data-testid="tool-editor-page">
	<div class="editor">
		<!-- The tool takes the screen: that is where changes show. -->
		<div class={running === 'change' ? 'tool changing' : 'tool'}>
			<!-- A new tool shows nothing until it is something. -->
			{#if !begins}
				<!-- Anew after each change: what the one before subscribed to and
				     waited for ends with it. -->
				{#key reloadCount}
					<ToolFrame {api} src={backend.draftUrl(editorId, 'index.html')} />
				{/key}
			{/if}
		</div>

		<div class="dock">
			<div class="said">
				<div
					class="conversation"
					bind:this={scroller}
					aria-live="polite"
					data-testid="editor-conversation"
				>
					<Messages init={false}>
						<!-- Until anything is said, what the editor would ask. -->
						{#if conversation.length === 0}
							<Message
								type="received"
								text={begins ? m.editor_new_tool_question() : m.editor_hint()}
								first
								last
								tail
							/>
						{/if}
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
				</div>
			</div>
		</div>

		{#if offering}
			<PlanSheet step={offering} onclose={offered} />
		{/if}
	</div>

	<!-- Framework7's own bars, so each look draws them its way: glass on iOS.
	     As tall in both modes, and the text box grows up, over the
	     conversation: the tool keeps its room. -->
	{#if live === 'off'}
		<Messagebar
			value={typed}
			placeholder={begins ? m.editor_type_here() : m.editor_placeholder()}
			textareaId="editor-typed"
			resizePage={false}
			onInput={(event: Event) =>
				(typed = (event.target as HTMLTextAreaElement).value)}
			onkeydown={(event: KeyboardEvent) => {
				if (event.key !== 'Enter' || event.shiftKey || event.isComposing)
					return;
				event.preventDefault();
				send();
			}}
			data-testid="editor-messagebar"
		>
			{#snippet innerStart()}
				<Link
					iconOnly
					onclick={() => talk(true)}
					aria-label={m.editor_talk()}
					data-testid="editor-talk"
				>
					<MdiIcon path={mdiWaveform} />
				</Link>
			{/snippet}
			<!-- Send, or quit and save: whichever is the next step, by whether
			     something is typed. -->
			{#snippet innerEnd()}
				<Link
					iconOnly
					class={typing && !changing ? 'swap' : 'swap away'}
					inert={!typing || changing}
					onclick={send}
					disabled={running !== undefined || settling}
					aria-label={m.editor_send()}
					data-testid="editor-send"
				>
					<MdiIcon path={mdiSend} />
				</Link>
				{@render quitAndSave(typing || changing)}
				<!-- Alone while a change runs: nothing else is for then. -->
				<Link
					iconOnly
					class={changing ? 'swap working' : 'swap away'}
					inert={!changing}
					onclick={stop}
					aria-label={m.editor_stop()}
					data-testid="editor-stop"
				>
					<MdiIcon path={mdiStop} />
					<span class="arc" aria-hidden="true"></span>
				</Link>
			{/snippet}
		</Messagebar>
	{:else}
		<Toolbar bottom class="talking">
			<ToolbarPane>
				<Link
					iconOnly
					onclick={typeInstead}
					aria-label={m.editor_type_instead()}
					data-testid="editor-end-talk"
				>
					<MdiIcon path={mdiKeyboardOutline} />
				</Link>
			</ToolbarPane>
			<!-- The circle is the one microphone: touching it mutes. A pane as the
			     other buttons', by hand: ToolbarPane drops its own class when given
			     one. -->
			<div class="toolbar-pane mic-pane">
				<!-- While a change runs it stops it, its arc turning around a stop
				     square. -->
				<button
					type="button"
					class="mic"
					class:stopping={changing}
					onclick={changing ? stop : toggleMute}
					disabled={live === 'connecting'}
					aria-label={changing
						? m.editor_stop()
						: live === 'muted'
							? m.editor_unmute()
							: m.editor_mute()}
					data-testid={changing ? 'editor-stop' : 'editor-mute'}
				>
					<VoiceOrb {voice} talk={talking} label={orbLabel} />
					{#if changing}
						<span class="stop-icon"><MdiIcon path={mdiStop} /></span>
						<span class="arc" aria-hidden="true"></span>
					{/if}
				</button>
			</div>
			<ToolbarPane>
				{@render quitAndSave()}
			</ToolbarPane>
		</Toolbar>
	{/if}
</Page>

{#snippet quitAndSave(away = false)}
	<Link
		iconOnly
		class={away ? 'swap away' : 'swap'}
		inert={away}
		onclick={tryingRequest ? decline : discard}
		disabled={running !== undefined || settling}
		aria-label={tryingRequest ? m.editor_decline() : m.editor_close()}
		data-testid={tryingRequest ? 'editor-decline' : 'editor-discard'}
	>
		<MdiIcon path={mdiClose} />
	</Link>
	<Link
		iconOnly
		class={away ? 'save swap away' : 'save swap'}
		inert={away}
		onclick={confirmFinish}
		disabled={running !== undefined || settling}
		aria-label={tryingRequest
			? m.editor_accept()
			: suggesting
				? m.editor_suggest()
				: m.editor_save()}
		data-testid={tryingRequest ? 'editor-accept' : 'editor-done'}
	>
		<!-- Accepting a request is not saving one's own work. -->
		<MdiIcon path={tryingRequest ? mdiCheck : mdiContentSave} />
	</Link>
{/snippet}

<style>
	/* The editor's own ground, tinted, so the tool on it reads as the tool
	   and not as more of the editor. */
	.editor {
		position: absolute;
		inset: 0;
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		background: color-mix(
			in srgb,
			var(--f7-theme-color) 16%,
			var(--f7-page-bg-color)
		);
	}

	/* Sized by the screen alone, never by what it shows. */
	.tool {
		position: relative;
		flex: 1 1 0;
		min-height: 0;
		overflow: hidden;
		border-radius: 0 0 24px 24px;
		background: var(--f7-page-bg-color);
		box-shadow: 0 2px 12px rgb(0 0 0 / 35%);
		/* Rounds the frame's corners in every webview. */
		isolation: isolate;
	}

	/* A frame keeps its own height unless given one: offsets alone don't
	   stretch it. */
	.tool > :global(iframe) {
		position: absolute;
		top: var(--f7-safe-area-top, 0px);
		left: 0;
		height: calc(100% - var(--f7-safe-area-top, 0px));
	}

	/* What it is changing stays as it was, untouched until it reloads: the
	   conversation says what runs. */
	.tool.changing :global(iframe) {
		pointer-events: none;
	}

	/* Room under the conversation for the bar, which Framework7 places at the
	   bottom of the page. */
	.dock {
		flex: 0 0 auto;
		padding: 8px 16px
			calc(var(--f7-toolbar-height) + var(--f7-safe-area-bottom, 0px));
	}

	.said {
		display: flex;
		align-items: center;
	}

	/* Only the last of what was said shows: the tool is what matters here,
	   and the rest is a scroll up. */
	.conversation {
		flex: 1;
		min-width: 0;
		height: 88px;
		display: flex;
		flex-direction: column;
		overflow-y: auto;
		overscroll-behavior: contain;
		/* Out to the dock's edges, so its scrollbar is at the screen's. */
		margin: 0 -16px;
		padding: 0 8px 8px;
		/* What scrolls away fades instead of being cut. */
		mask-image: linear-gradient(transparent, #000 12px);
	}

	/* On the dock's own ground, which iOS's messages would paint white. */
	.conversation :global(.messages) {
		background: none;
		min-height: 0;
		padding: 0;
	}

	/* The last bubble sits on the bar, not 16px above it. */
	.conversation :global(.message:last-child) {
		margin-bottom: 0;
	}

	/* The editor's words on the page's dark ground: on the tinted one they
	   would fade into it. */
	.conversation :global(.message-received .message-bubble) {
		background: var(--f7-page-bg-color);
	}

	/* Waiting looks as the other bubbles do: iOS gives it a thought bubble's
	   tail, in a colour of its own. */
	:global(.ios) .conversation :global(.message-typing .message-content::before),
	:global(.ios) .conversation :global(.message-typing .message-content::after) {
		display: none;
	}

	.conversation :global(.message-typing .message-bubble) {
		border-radius: var(--f7-message-bubble-border-radius);
	}

	/* What is said while a request runs: dots that wait with the words. */
	.conversation :global(.message.awaiting .message-text) {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	/* Both bars as tall, in voice and in text: room for the circle's halo. */
	:global(.page[data-name='tool-editor']) {
		--f7-toolbar-height: 76px;
		--f7-messagebar-height: 76px;
		--f7-messagebar-textarea-height: 48px;
	}

	/* Every button the same, in both bars: each bar would size its own from
	   its height. */
	:global(.page[data-name='tool-editor'] .toolbar-pane) {
		/* A row of its own in every look: Material lays panes out as nothing. */
		display: flex;
		align-items: center;
		height: 48px;
		align-self: center;
		border-radius: 24px;
	}

	/* Material has no glass: a tonal pill in its place. */
	:global(.md .page[data-name='tool-editor'] .toolbar-pane) {
		background: color-mix(in srgb, var(--f7-theme-color) 18%, transparent);
	}

	:global(.page[data-name='tool-editor'] .toolbar .toolbar-inner),
	:global(.page[data-name='tool-editor'] .messagebar .toolbar-inner) {
		padding-left: 16px;
		padding-right: 16px;
	}

	:global(.page[data-name='tool-editor'] .toolbar-pane .link) {
		width: 48px;
		min-width: 48px;
		height: 48px;
		min-height: 48px;
	}

	/* The buttons on one line in both bars, the middle of a one-line bar: the
	   text bar grows up from there. */
	:global(.page[data-name='tool-editor'] .toolbar.talking .toolbar-inner) {
		justify-content: space-between;
		top: 0;
		height: 100%;
		padding-top: 0;
		padding-bottom: 0;
		align-items: center;
	}

	/* In the middle of the screen, however wide the panes on either side. */
	.mic-pane {
		position: absolute;
		top: 50%;
		left: 50%;
		transform: translate(-50%, -50%);
	}

	/* As big as the other buttons, the circle in it a little smaller. */
	.mic {
		display: grid;
		place-items: center;
		/* Framework7 stretches every button across its row. */
		width: 48px;
		height: 48px;
		border: 0;
		padding: 0;
		background: none;
		cursor: pointer;
	}

	/* On the glass as the other buttons' icons are, without a ring or a fill:
	   the bars of its voice too, as it speaks. */
	.mic :global(.orb) {
		--size: 44px;
		color: inherit;
	}

	.mic :global(.orb .core),
	.mic :global(.orb.speaking .core) {
		background: none;
		box-shadow: none;
		color: inherit;
	}

	/* Readable over the conversation it grows into: some webviews barely
	   blur the glass. */
	:global(.page[data-name='tool-editor'] .messagebar textarea) {
		/* Three lines, and then it scrolls: Framework7 sizes it inline, and a
		   maximum still holds over that. */
		max-height: 88px;
		background-color: rgb(
			from var(--f7-messagebar-textarea-bg-color, var(--f7-page-bg-color)) r g
				b / 100%
		);
	}

	/* Material's own rules for these outrank the ones above. */
	:global(.page[data-name='tool-editor'] .messagebar .toolbar-inner),
	:global(.md .page[data-name='tool-editor'] .messagebar .toolbar-inner) {
		padding: 14px 16px;
		align-items: flex-end;
	}

	:global(.md .page[data-name='tool-editor'] .messagebar .toolbar-inner) {
		gap: 16px;
	}

	:global(.md .page[data-name='tool-editor'] .messagebar-area) {
		margin-top: 0;
		margin-bottom: 0;
	}

	/* Filled as the panes are, or it fades into the panel. */
	:global(.md .page[data-name='tool-editor'] .messagebar textarea) {
		background-color: color-mix(
			in srgb,
			var(--f7-theme-color) 18%,
			transparent
		);
	}

	/* The panel's tint under both bars, not a ground of their own. */
	:global(.page[data-name='tool-editor'] .toolbar),
	:global(.page[data-name='tool-editor'] .messagebar) {
		--f7-toolbar-bg-color: transparent;
		--f7-bars-bg-color: transparent;
		--f7-messagebar-bg-color: transparent;
		background: none;
	}

	/* Send, and quit and save, make room for each other: the pane and the text
	   box grow and shrink with them. */
	:global(.page[data-name='tool-editor'] .toolbar-pane .link.swap) {
		overflow: hidden;
		transition:
			width 0.2s ease,
			min-width 0.2s ease,
			opacity 0.2s ease;
	}

	:global(.page[data-name='tool-editor'] .toolbar-pane .link.swap.away) {
		width: 0;
		min-width: 0;
		opacity: 0;
	}

	@media (prefers-reduced-motion: reduce) {
		:global(.page[data-name='tool-editor'] .toolbar-pane .link.swap) {
			transition: none;
		}
	}

	/* In the text bar the buttons keep to the box's last line as it grows. */
	:global(.page[data-name='tool-editor'] .messagebar .toolbar-pane) {
		align-self: flex-end;
	}

	/* iOS blurs and fades what is under its bars: here that is the
	   conversation, which the panel already sets apart. */
	:global(.page[data-name='tool-editor'] .toolbar::before),
	:global(.page[data-name='tool-editor'] .toolbar::after) {
		display: none;
	}

	/* The stop square in the mic's place, while a change runs. */
	.mic {
		position: relative;
	}

	:global(.page[data-name='tool-editor'] .toolbar-pane .link.working) {
		position: relative;
		overflow: visible;
	}

	.mic.stopping :global(.orb) {
		visibility: hidden;
	}

	/* A thin arc that turns on the pane's own edge: the orb's ring would be
	   a second circle in it. An element of its own, as the look styles a
	   link's ::after. */
	.arc {
		pointer-events: none;
		position: absolute;
		inset: 0;
		border-radius: 50%;
		border: 2px solid transparent;
		border-top-color: var(--f7-theme-color);
		animation: turn 1s linear infinite;
	}

	@keyframes turn {
		to {
			transform: rotate(1turn);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.arc {
			animation: none;
		}
	}

	.stop-icon {
		position: absolute;
		inset: 0;
		display: grid;
		place-items: center;
	}
</style>
