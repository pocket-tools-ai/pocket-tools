<script lang="ts">
	import {
		mdiContentSave,
		mdiClose,
		mdiHelp,
		mdiKeyboardOutline,
		mdiMicrophone,
		mdiSend,
		mdiStop,
	} from '@mdi/js';
	import {
		BlockFooter,
		Card,
		Link,
		Navbar,
		Page,
		Preloader,
		Toolbar,
		f7,
	} from 'framework7-svelte';
	import { untrack } from 'svelte';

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

	/** It changes here, by renaming. */
	let name = $state(untrack(() => f7route.query.name ?? ''));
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
	/** A change request went through: the tool is no longer blank. */
	let built = $state(false);
	/** A new tool, empty yet: the editor asks which tool it will be. */
	const begins = $derived(fresh && !built);
	/** `off` where there is no voice to be had; `muted` by the person. */
	let voiceState = $state<'off' | 'connecting' | 'listening' | 'muted'>('off');
	let speaking = $state(false);
	/** What the person is saying, as the voice model hears it. */
	let heard = $state('');
	const MODE_KEPT = 'tool-editor-mode';
	/** Talking, or typing: never both, so the room is not heard while
	 * typing. */
	let mode = $state<'voice' | 'text'>(keptMode());

	/** Whether the phone's store has a plan for the models. */
	let hasPlan = false;
	/** What is missing to use the models, while it is being offered. */
	let offering = $state<'sign-in' | 'plan'>();

	let voice = $state.raw<Voice>();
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
		toVoice();
	}

	/** How the person last chose to tell the editor, on this device. */
	function keptMode(): 'voice' | 'text' {
		try {
			return localStorage.getItem(MODE_KEPT) === 'text' ? 'text' : 'voice';
		} catch {
			return 'voice';
		}
	}

	function choose(chosen: 'voice' | 'text') {
		mode = chosen;
		try {
			localStorage.setItem(MODE_KEPT, chosen);
		} catch {
			// It is chosen again next time.
		}
	}

	function toText() {
		choose('text');
		voice?.close();
		voice = undefined;
		voiceState = 'off';
		speaking = false;
	}

	function toVoice() {
		choose('voice');
		talk(true);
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
				built = true;
				name = told.name || name;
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

	/** `asked` when the person switched to talking, and is told if they
	 * can't. Without a voice the editor is typed to. */
	async function talk(asked = false) {
		if (voice || voiceState === 'connecting') return;
		voiceState = 'connecting';
		const startedAt = Date.now();
		try {
			const session = await backend.voiceSession();
			const started = await startVoice(session, {
				instructions: voiceInstructions(name, begins),
				// It greets once, not each time a session is renewed.
				opening: talkedBefore ? '' : voiceOpening(begins),
				language: getLocale() === 'en' ? 'en-US' : 'ca-ES',
				calls: {
					requestChange: request => ask('change', request),
					askQuestion: question => ask('question', question),
					nameTool: async asked =>
						`The tool is now called "${await rename(asked)}".`,
					stop,
				},
				onSaid: said => (caption = said),
				onHeard: said => (heard = said),
				onSpeaking: now => (speaking = now),
				onClosed: why => {
					voice = undefined;
					speaking = false;
					if (left) return;
					voiceState = 'off';
					// A session only lasts so long: one that did is renewed.
					if (!refused(why) && Date.now() - startedAt > 60_000) talk();
					else mode = 'text';
				},
			});
			if (left || mode === 'text') return started.close();
			voice = started;
			talkedBefore = true;
			voiceState = 'listening';
			if (running === 'change') started.setListening(false);
		} catch (error) {
			console.warn('The tool editor has no voice', error);
			voiceState = 'off';
			mode = 'text';
			const why = error instanceof Error ? error.message : String(error);
			if (!refused(why) && asked) caption = m.editor_voice_unavailable();
		}
	}

	function toggleMicrophone() {
		if (voiceState !== 'listening' && voiceState !== 'muted') return;
		voiceState = voiceState === 'listening' ? 'muted' : 'listening';
		voice?.setListening(voiceState === 'listening' && running !== 'change');
	}

	const talking = $derived<Talk>(
		running
			? 'working'
			: speaking
				? 'speaking'
				: voiceState === 'listening'
					? 'listening'
					: voiceState === 'muted'
						? 'muted'
						: 'connecting',
	);

	// The voice starts with the editor, once it is known who is signed in
	// and whether the store has their plan. Leaving it any way drops the
	// draft, unless the person was done.
	$effect(() => {
		const opened = editorId;
		untrack(async () => {
			await resumeSession();
			hasPlan = await findPlan();
			if (!left && mode === 'voice') talk();
		});
		return () => {
			left = true;
			voice?.close();
			if (!settled) backend.discardEditing(opened);
		};
	});

	async function finish() {
		const finished = await withPreloader(
			m.editor_finishing(),
			m.editor_finish_failed(),
			() => backend.finishEditing(editorId),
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
		mode === 'voice' && voiceState === 'connecting'
			? m.editor_hint_connecting()
			: begins
				? m.editor_new_tool_question()
				: mode === 'text'
					? m.editor_hint_typing()
					: m.editor_hint_talking(),
	);
</script>

<Page
	name="tool-editor"
	class={mode === 'voice' ? 'talking' : ''}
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
			<Link
				iconOnly
				onclick={finish}
				disabled={running !== undefined}
				aria-label={m.editor_save()}
				data-testid="editor-done"
			>
				<MdiIcon path={mdiContentSave} />
			</Link>
		{/snippet}
	</Navbar>

	<!-- Talking or typing: a circle that moves with whoever talks, or a
	     text box. -->
	<Toolbar bottom class={mode === 'voice' ? 'talking' : 'typing'}>
		{#if mode === 'voice'}
			<Link
				iconOnly
				onclick={toText}
				aria-label={m.editor_to_text()}
				data-testid="editor-to-text"
			>
				<MdiIcon path={mdiKeyboardOutline} />
			</Link>
			<VoiceOrb
				{voice}
				talk={talking}
				label={voiceState === 'listening'
					? m.editor_microphone_off()
					: m.editor_microphone_on()}
				onclick={toggleMicrophone}
			/>
			{#if running}
				<Link iconOnly onclick={stop} aria-label={m.editor_stop()}>
					<MdiIcon path={mdiStop} />
				</Link>
			{:else}
				<!-- Keeps the circle in the middle. -->
				<span class="toolbar-space"></span>
			{/if}
		{:else}
			<Link
				iconOnly
				onclick={toVoice}
				aria-label={m.editor_to_voice()}
				data-testid="editor-to-voice"
			>
				<MdiIcon path={mdiMicrophone} />
			</Link>
			<input
				type="text"
				bind:value={typed}
				placeholder={begins
					? m.editor_new_tool_question()
					: m.editor_placeholder()}
				disabled={running !== undefined}
				enterkeyhint="send"
				onkeydown={event => {
					if (event.key !== 'Enter' || event.isComposing) return;
					event.preventDefault();
					submit('change');
				}}
				data-testid="editor-typed"
			/>
			{#if running}
				<Link iconOnly onclick={stop} aria-label={m.editor_stop()}>
					<MdiIcon path={mdiStop} />
				</Link>
			{:else}
				<Link
					iconOnly
					onclick={() => submit('question')}
					disabled={!typed.trim()}
					aria-label={m.editor_ask()}
					data-testid="editor-ask"
				>
					<MdiIcon path={mdiHelp} />
				</Link>
				<Link
					iconOnly
					onclick={() => submit('change')}
					disabled={!typed.trim()}
					aria-label={m.editor_change()}
					data-testid="editor-change"
				>
					<MdiIcon path={mdiSend} />
				</Link>
			{/if}
		{/if}
	</Toolbar>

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
				</div>
			{/if}
		</Card>
		{#if mode === 'voice' && heard}
			<!-- The person's words, so they see they were understood. -->
			<p class="heard" data-testid="editor-heard">{heard}</p>
		{/if}
		<BlockFooter
			class={speaking ? 'caption speaking' : 'caption'}
			aria-live="polite"
			data-testid="editor-caption"
		>
			{#if running === 'question'}
				{m.editor_thinking()}
			{:else}
				{caption || hint}
			{/if}
		</BlockFooter>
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
	}

	.editor :global(.tool) {
		position: relative;
		flex: 1;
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

	/* A long answer would squeeze the tool. The iOS theme tucks a block
	   footer under what comes before it, which here is the tool. */
	.editor :global(.caption) {
		margin-top: 8px;
		display: -webkit-box;
		overflow: hidden;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 3;
		line-clamp: 3;
	}

	.editor :global(.caption.speaking) {
		color: inherit;
	}

	/* What the person says sits on the other side from what the model says,
	   as in a conversation. */
	.heard {
		align-self: flex-end;
		max-width: 80%;
		margin: 8px var(--f7-block-padding-horizontal) 0;
		padding: 6px 12px;
		border-radius: 16px 16px 4px 16px;
		background: rgb(from var(--f7-theme-color) r g b / 14%);
		font-size: 14px;
		display: -webkit-box;
		overflow: hidden;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
	}

	/* Room for the circle. The page's content makes room by the same
	   measure. */
	:global(.page.talking) {
		--f7-toolbar-height: 76px;
	}

	:global(.toolbar.talking .toolbar-inner) {
		justify-content: space-between;
	}

	.toolbar-space {
		width: 48px;
	}

	/* Framework7's message box is a textarea, which Enter does not send
	   from: this input only borrows its looks. */
	input {
		flex: 1;
		min-width: 0;
		height: var(--f7-messagebar-textarea-height);
		padding: 0 16px;
		border: none;
		border-radius: var(--f7-messagebar-textarea-border-radius);
		background: var(--f7-messagebar-textarea-bg-color);
		color: var(--f7-messagebar-textarea-text-color);
		font-size: var(--f7-messagebar-textarea-font-size);
	}
</style>
