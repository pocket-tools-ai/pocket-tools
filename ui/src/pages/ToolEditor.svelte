<script lang="ts">
	import {
		mdiArrowUp,
		mdiClose,
		mdiHelp,
		mdiMicrophone,
		mdiMicrophoneOff,
		mdiStop,
	} from '@mdi/js';
	import {
		Button,
		Card,
		Link,
		NavLeft,
		NavRight,
		Navbar,
		Page,
		Preloader,
		f7,
	} from 'framework7-svelte';
	import { untrack } from 'svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import PlanSheet from '../lib/PlanSheet.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import { backend } from '../lib/backend';
	import { escapeHtml } from '../lib/html';
	import { m } from '../lib/paraglide/messages.js';
	import { forgetSession, resumeSession } from '../lib/account';
	import { findPlan } from '../lib/plan';
	import {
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
			query: { name?: string; fresh?: string };
		};
		f7router: { back(): void };
	} = $props();

	const name = $derived(f7route.query.name ?? '');
	/** A tool that begins here, from nothing. */
	const fresh = $derived(f7route.query.fresh !== undefined);
	const editorId = $derived(f7route.params.editorId);
	const api = $derived(backend.draftApi(editorId));

	type Request = 'change' | 'question';
	/** The one request that runs, if one does: nothing queues behind it. */
	let running = $state<Request>();
	let reloadCount = $state(0);
	/** What was last answered or said, as text. */
	let caption = $state('');
	let typed = $state('');
	let changed = $state(false);
	/** `off` where there is no voice to be had; `muted` by the person. */
	let voiceState = $state<'off' | 'connecting' | 'listening' | 'muted'>('off');
	let speaking = $state(false);

	/** Whether the phone's store has a plan for the models. */
	let hasPlan = false;
	/** What is missing to use the models, while it is being offered. */
	let offering = $state<'sign-in' | 'plan'>();

	let voice: Voice | undefined;
	let talkedBefore = false;
	/** The draft was handed in or dropped. */
	let settled = false;
	let left = false;

	/** The agent gateway refused a call, with this word: nobody is signed
	 * in, or no plan pays. What is missing is offered, unless the plan is
	 * there and its week's credits are used up. Says whether it was that. */
	function refused(why: string): boolean {
		if (why === 'signed-out') {
			forgetSession();
			offering = 'sign-in';
		} else if (why === 'unpaid') {
			if (hasPlan) caption = m.plan_used_up();
			else offering = 'plan';
		}
		return why === 'signed-out' || why === 'unpaid';
	}

	async function offered(done: boolean) {
		const was = offering;
		offering = undefined;
		if (!done) return;
		caption = '';
		// A plan bought before signing in is handed over now.
		hasPlan = was === 'plan' || (await findPlan());
		talk();
	}

	/** Both of the voice model's calls, and what is typed, end up here. */
	async function ask(request: Request, asked: string): Promise<string> {
		if (running)
			throw new Error('The tool editor is busy with another request.');
		running = request;
		// A change is not talked over: only Stop interrupts it.
		if (request === 'change') voice?.setListening(false);
		try {
			if (request === 'question') {
				caption = await backend.askQuestion(editorId, asked);
				return caption;
			}
			const told = await backend.requestChange(editorId, asked);
			if (told.changed) {
				changed = true;
				reloadCount++;
			}
			caption = told.said;
			return caption;
		} catch (error) {
			const why = String(error);
			if (refused(why)) {
				throw new Error('It needs signing in, or a plan. The person was told.');
			}
			const stopped = why === 'stopped';
			caption = stopped ? m.editor_stopped() : m.editor_failed({ why });
			throw new Error(
				stopped ? 'The person stopped it. Nothing changed.' : why,
			);
		} finally {
			running = undefined;
			voice?.setListening(voiceState === 'listening');
		}
	}

	function submit(request: Request) {
		const asked = typed.trim();
		if (!asked || running) return;
		typed = '';
		// What a plan was offered for is still there to send once it is bought.
		ask(request, asked).catch(() => offering && (typed = asked));
	}

	const stop = () => backend.stopRequest(editorId);

	async function talk() {
		voiceState = 'connecting';
		const begins = fresh && !changed;
		const startedAt = Date.now();
		try {
			const session = await backend.voiceSession();
			const started = await startVoice(session, {
				instructions: voiceInstructions(name, begins),
				// It greets once, not each time a session is renewed.
				opening: talkedBefore ? '' : voiceOpening(begins),
				calls: {
					requestChange: request => ask('change', request),
					askQuestion: question => ask('question', question),
					stop,
				},
				onSaid: said => (caption = said),
				onSpeaking: now => (speaking = now),
				onClosed: why => {
					voice = undefined;
					speaking = false;
					if (left) return;
					voiceState = 'off';
					// A session only lasts so long: one that did is renewed.
					if (!refused(why) && Date.now() - startedAt > 60_000) talk();
				},
			});
			if (left) return started.close();
			voice = started;
			talkedBefore = true;
			voiceState = 'listening';
			if (running === 'change') started.setListening(false);
		} catch (error) {
			console.warn('The tool editor has no voice', error);
			voiceState = 'off';
			if (error instanceof Error) refused(error.message);
		}
	}

	function toggleMicrophone() {
		if (voiceState === 'off') talk();
		if (voiceState === 'off' || voiceState === 'connecting') return;
		voiceState = voiceState === 'listening' ? 'muted' : 'listening';
		voice?.setListening(voiceState === 'listening' && running !== 'change');
	}

	// The voice starts with the editor, once it is known who is signed in
	// and whether the store has their plan. Leaving it any way drops the
	// draft, unless the person was done.
	$effect(() => {
		const opened = editorId;
		untrack(async () => {
			await resumeSession();
			hasPlan = await findPlan();
			if (!left) talk();
		});
		return () => {
			left = true;
			voice?.close();
			if (!settled) backend.discardEditing(opened);
		};
	});

	async function finish() {
		const saving = f7.dialog.preloader(m.editor_finishing());
		let finished;
		try {
			finished = await backend.finishEditing(editorId);
		} catch (error) {
			f7.dialog.alert(escapeHtml(String(error)), m.editor_finish_failed());
			return;
		} finally {
			saving.close();
		}
		settled = true;
		f7router.back();
		if (!finished) return;
		if (finished.kind === 'created') {
			const text = m.editor_created({ name: escapeHtml(name) });
			f7.toast.show({ text, closeTimeout: 2500 });
			return;
		}
		const told =
			finished.kind === 'published'
				? m.tool_edit_published()
				: m.tool_edit_requested();
		f7.dialog.alert(told, escapeHtml(name));
	}

	function discard() {
		if (!changed) return f7router.back();
		f7.dialog.confirm(m.editor_discard_confirm(), escapeHtml(name), () =>
			f7router.back(),
		);
	}

	const hint = $derived(
		voiceState === 'off'
			? m.editor_hint_typing()
			: voiceState === 'connecting'
				? m.editor_hint_connecting()
				: m.editor_hint_talking(),
	);

	const listening = $derived(
		voiceState === 'listening' && running !== 'change',
	);
</script>

<Page name="tool-editor" data-testid="tool-editor-page" noToolbar>
	<Navbar title={name}>
		<NavLeft>
			<Link
				iconOnly
				onclick={discard}
				aria-label={m.editor_close()}
				data-testid="editor-discard"
			>
				<MdiIcon path={mdiClose} />
			</Link>
		</NavLeft>
		<NavRight>
			<Link
				onclick={finish}
				disabled={running !== undefined}
				data-testid="editor-done"
			>
				{m.editor_save()}
			</Link>
		</NavRight>
	</Navbar>

	<div class="editor">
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
					<Button fill round onclick={stop}>
						<MdiIcon path={mdiStop} size={20} />
						<span>{m.editor_stop()}</span>
					</Button>
				</div>
			{/if}
		</Card>

		<footer>
			<p
				class="caption"
				class:speaking
				aria-live="polite"
				data-testid="editor-caption"
			>
				{#if running === 'question'}
					{m.editor_thinking()}
				{:else}
					{caption || hint}
				{/if}
			</p>
			<form
				onsubmit={event => {
					event.preventDefault();
					submit('change');
				}}
			>
				<Button
					type="button"
					round
					fill={listening}
					tonal={!listening}
					class={voiceState === 'connecting' ? 'connecting' : undefined}
					onclick={toggleMicrophone}
					aria-label={voiceState === 'listening'
						? m.editor_microphone_off()
						: m.editor_microphone_on()}
					data-testid="editor-microphone"
				>
					<MdiIcon
						path={voiceState === 'listening' ? mdiMicrophone : mdiMicrophoneOff}
					/>
				</Button>
				<input
					type="text"
					bind:value={typed}
					placeholder={m.editor_placeholder()}
					disabled={running !== undefined}
					enterkeyhint="send"
					data-testid="editor-typed"
				/>
				{#if running === 'question'}
					<Button
						type="button"
						round
						fill
						onclick={stop}
						aria-label={m.editor_stop()}
					>
						<MdiIcon path={mdiStop} />
					</Button>
				{:else}
					<Button
						type="button"
						round
						tonal
						onclick={() => submit('question')}
						disabled={running !== undefined || !typed.trim()}
						aria-label={m.editor_ask()}
						data-testid="editor-ask"
					>
						<MdiIcon path={mdiHelp} />
					</Button>
					<Button
						type="submit"
						round
						fill
						disabled={running !== undefined || !typed.trim()}
						aria-label={m.editor_change()}
						data-testid="editor-change"
					>
						<MdiIcon path={mdiArrowUp} />
					</Button>
				{/if}
			</form>
		</footer>
		{#if offering}
			<PlanSheet step={offering} onclose={offered} />
		{/if}
	</div>
</Page>

<style>
	.editor {
		display: flex;
		flex-direction: column;
		height: 100%;
	}

	.editor :global(.tool) {
		position: relative;
		flex: 1;
		min-height: 0;
		overflow: hidden;
		/* Rounds the frame's corners in every webview. */
		isolation: isolate;
	}

	.editor :global(.tool iframe) {
		transition:
			filter 0.2s,
			opacity 0.2s;
	}

	.editor :global(.tool.changing iframe) {
		filter: grayscale(1);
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
		font-weight: 500;
	}

	.veil :global(.button) {
		gap: 8px;
		width: auto;
	}

	footer {
		padding: 0 var(--f7-block-padding-horizontal) 8px;
	}

	.caption {
		display: -webkit-box;
		min-height: 2.6em;
		margin: 0 0 8px;
		overflow: hidden;
		color: var(--f7-block-footer-text-color);
		font-size: var(--f7-block-footer-font-size);
		line-height: 1.3;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 3;
		line-clamp: 3;
	}

	.caption.speaking {
		color: inherit;
	}

	form {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	/* Framework7's message box is a textarea, which Enter does not send
	   from: this input only borrows its looks. */
	input {
		flex: 1;
		min-width: 0;
		height: var(--f7-messagebar-textarea-height);
		padding: 0 16px;
		border: var(--f7-messagebar-textarea-border, none);
		border-radius: var(--f7-messagebar-textarea-border-radius);
		background: var(--f7-messagebar-textarea-bg-color);
		color: var(--f7-messagebar-textarea-text-color);
		font: inherit;
		font-size: var(--f7-messagebar-textarea-font-size);
	}

	input::placeholder {
		color: var(--f7-messagebar-textarea-placeholder-color);
	}

	form :global(.button) {
		flex: none;
		width: var(--f7-button-height);
		padding: 0;
	}

	form :global(.button.connecting) {
		animation: waiting 1s ease-in-out infinite alternate;
	}

	@keyframes waiting {
		to {
			opacity: 0.4;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		form :global(.button.connecting) {
			animation: none;
		}

		.editor :global(.tool iframe) {
			transition: none;
		}
	}
</style>
