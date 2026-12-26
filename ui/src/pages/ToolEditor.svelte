<script lang="ts">
	import { Page } from 'framework7-svelte';
	import { onMount, untrack } from 'svelte';
	import { fade } from 'svelte/transition';

	import PlanSheet from '../lib/PlanSheet.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import { type OpenedEditor, commands } from '../lib/bindings';
	import ConversationLines from '../lib/editor/ConversationLines.svelte';
	import TalkBar from '../lib/editor/TalkBar.svelte';
	import TextBar from '../lib/editor/TextBar.svelte';
	import { GatewayAccess } from '../lib/editor/access.svelte';
	import { Conversation } from '../lib/editor/conversation.svelte';
	import { Draft } from '../lib/editor/draft';
	import { EditorExit } from '../lib/editor/editor-exit';
	import { LiveTalk } from '../lib/editor/live-talk.svelte';
	import { mutate } from '../lib/queries/client';
	import type { FirstRequest } from '../lib/show-editor';
	import { ToolApi } from '../lib/tool-api';
	import { toolFileUrl } from '../lib/tool-files';

	let {
		opened,
		firstRequest,
		f7router,
	}: {
		opened: OpenedEditor;
		firstRequest?: FirstRequest;
		f7router: { back(): void };
	} = $props();

	// A page shows one editor for as long as it is there.
	const draft = new Draft(untrack(() => opened));
	const { editorId, mode } = draft;
	const api = new ToolApi({ draftOfEditor: editorId });

	const access = new GatewayAccess();
	const conversation = new Conversation(editorId, access);
	const talk = new LiveTalk(draft, conversation);
	const editorExit = new EditorExit(draft, () => f7router.back());

	const changing = $derived(conversation.running === 'change');
	const busy = $derived(conversation.running !== undefined);
	const isTextBoxShown = $derived(talk.talkState === 'off');

	// The bars grow into each other only once the person switches, not as the
	// editor first shows one.
	let switched = $state(false);
	let typingAsked = false;

	// Voice and text cross-fade, standing still for whoever asked so.
	const switching = matchMedia('(prefers-reduced-motion: reduce)').matches
		? 0
		: 200;

	function talkInstead() {
		switched = true;
		talk.begin(true);
	}

	function typeInstead() {
		switched = true;
		typingAsked = true;
		talk.end();
	}

	// Once the text box the person asked for is there.
	$effect(() => {
		if (!isTextBoxShown || !typingAsked) return;
		typingAsked = false;
		document.querySelector<HTMLElement>('#editor-typed')?.focus();
	});

	// The editor starts in a live talk, a new tool's as an existing one's,
	// once the plan the store has for whoever is signed in was handed over;
	// a change request once the coding agent has said what it does. One
	// opened with a request of its own, such as fixing what went wrong,
	// begins on that and at the text box, where it can be stopped.
	// Leaving the editor any way drops the draft, unless the person was done.
	onMount(() => {
		let left = false;
		const request = untrack(() => firstRequest);
		if (request) talk.end();
		(async () => {
			await access.handOverPlanFromStore();
			if (!left && mode === 'tryingRequest')
				await conversation.introduceChangeRequest();
			if (!request) talk.beginFirst();
			else if (!left && (await conversation.askFirstRequest(request.text)))
				request.onAnswered?.();
		})();
		return () => {
			left = true;
			// Its call to the model would go on, and be paid for.
			conversation.stop();
			talk.leave();
			if (!editorExit.isHandingInOrDeclining)
				mutate(commands.discardEditing(editorId)).catch(error =>
					console.error('Could not discard the draft', error),
				);
		};
	});
</script>

<Page
	name="tool-editor"
	class={switched ? 'tool-editor switched' : 'tool-editor'}
	pageContent={false}
	data-testid="tool-editor-page"
>
	<div class="editor">
		<!-- The tool takes the screen: that is where changes show. -->
		<div class={changing ? 'tool changing' : 'tool'}>
			<!-- A new tool shows nothing until it is something. -->
			{#if draft.files && !draft.isBlank}
				<!-- Anew each time its files change: what the one before
				     subscribed to and waited for ends with it. -->
				{#key draft.files}
					<ToolFrame
						{api}
						src={toolFileUrl(`${editorId}.draft`, 'index.html')}
					/>
				{/key}
			{/if}
		</div>

		<div class="dock">
			<ConversationLines {conversation} isBlank={draft.isBlank} />
		</div>

		{#if access.offering}
			<PlanSheet
				missing={access.offering}
				onclose={done => access.closeOffer(done)}
			/>
		{/if}
	</div>

	<!-- Framework7's own bars, so each look draws them its way: glass on iOS.
	     As tall in both modes, and the text box grows up, over the
	     conversation: the tool keeps its room. -->
	{#if isTextBoxShown}
		<div class="bar" transition:fade={{ duration: switching }}>
			<TextBar
				{conversation}
				{editorExit}
				{busy}
				isBlank={draft.isBlank}
				ontalk={talkInstead}
			/>
		</div>
	{:else}
		<div class="bar" transition:fade={{ duration: switching }}>
			<TalkBar {talk} {conversation} {editorExit} {busy} ontype={typeInstead} />
		</div>
	{/if}
</Page>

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

	/* Sized by the screen alone, never by what it shows. Inset, with the
	   editor's ground showing all round: it reads as the tool being edited,
	   not as the tool itself. */
	.tool {
		position: relative;
		flex: 1 1 0;
		min-height: 0;
		margin: calc(var(--f7-safe-area-top, 0px) + 8px) 12px 0;
		overflow: hidden;
		border-radius: 24px;
		background: var(--f7-page-bg-color);
		box-shadow: 0 2px 12px rgb(0 0 0 / 35%);
		/* Rounds the frame's corners in every webview. */
		isolation: isolate;
	}

	/* A frame keeps its own height unless given one: offsets alone don't
	   stretch it. */
	.tool > :global(iframe) {
		position: absolute;
		top: 0;
		left: 0;
		height: 100%;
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
		padding: 0 16px
			calc(var(--f7-toolbar-height) + var(--f7-safe-area-bottom, 0px));
	}

	/* Both bars as tall, in voice and in text: room for the circle's halo. */
	:global(.page.tool-editor) {
		--f7-toolbar-height: 76px;
		--f7-messagebar-height: 76px;
		--f7-messagebar-textarea-height: 48px;
	}

	/* Every button the same, in both bars: each bar would size its own from
	   its height. */
	:global(.page.tool-editor .toolbar-pane) {
		/* A row of its own in every look: Material lays panes out as nothing. */
		display: flex;
		align-items: center;
		height: 48px;
		align-self: center;
		border-radius: 24px;
	}

	/* Material has no glass: a tonal pill in its place. */
	:global(.md .page.tool-editor .toolbar-pane) {
		background: color-mix(in srgb, var(--f7-theme-color) 18%, transparent);
	}

	:global(.page.tool-editor .toolbar .toolbar-inner),
	:global(.page.tool-editor .messagebar .toolbar-inner) {
		padding-left: 16px;
		padding-right: 16px;
	}

	:global(.page.tool-editor .toolbar-pane .link) {
		width: 48px;
		min-width: 48px;
		height: 48px;
		min-height: 48px;
	}

	/* The buttons on one line in both bars, the middle of a one-line bar: the
	   text bar grows up from there. */
	:global(.page.tool-editor .toolbar.talking .toolbar-inner) {
		justify-content: space-between;
		top: 0;
		height: 100%;
		padding-top: 0;
		padding-bottom: 0;
		align-items: center;
	}

	/* Readable over the conversation it grows into: some webviews barely
	   blur the glass. */
	:global(.page.tool-editor .messagebar textarea) {
		/* Three lines, and then it scrolls: Framework7 sizes it inline, and a
		   maximum still holds over that. */
		max-height: 88px;
		background-color: rgb(
			from var(--f7-messagebar-textarea-bg-color, var(--f7-page-bg-color)) r g
				b / 100%
		);
	}

	/* Material's own rules for these outrank the ones above. */
	:global(.page.tool-editor .messagebar .toolbar-inner),
	:global(.md .page.tool-editor .messagebar .toolbar-inner) {
		padding: 14px 16px;
		align-items: flex-end;
	}

	:global(.md .page.tool-editor .messagebar .toolbar-inner) {
		gap: 16px;
	}

	:global(.md .page.tool-editor .messagebar-area) {
		margin-top: 0;
		margin-bottom: 0;
	}

	/* Filled as the panes are, or it fades into the panel. */
	:global(.md .page.tool-editor .messagebar textarea) {
		background-color: color-mix(
			in srgb,
			var(--f7-theme-color) 18%,
			transparent
		);
	}

	/* The panel's tint under both bars, not a ground of their own. */
	:global(.page.tool-editor .toolbar),
	:global(.page.tool-editor .messagebar) {
		--f7-toolbar-bg-color: transparent;
		--f7-bars-bg-color: transparent;
		--f7-messagebar-bg-color: transparent;
		background: none;
	}

	/* Send, and quit and save, make room for each other: the pane and the text
	   box grow and shrink with them. */
	:global(.page.tool-editor .toolbar-pane .link.swap) {
		overflow: hidden;
		transition:
			width 0.2s ease,
			min-width 0.2s ease,
			opacity 0.2s ease;
	}

	:global(.page.tool-editor .toolbar-pane .link.swap.away) {
		width: 0;
		min-width: 0;
		opacity: 0;
	}

	@media (prefers-reduced-motion: reduce) {
		:global(.page.tool-editor .toolbar-pane .link.swap) {
			transition: none;
		}
	}

	/* In the text bar the buttons keep to the box's last line as it grows. */
	:global(.page.tool-editor .messagebar .toolbar-pane) {
		align-self: flex-end;
	}

	/* iOS blurs and fades what is under its bars: here that is the
	   conversation, which the panel already sets apart. */
	:global(.page.tool-editor .toolbar::before),
	:global(.page.tool-editor .toolbar::after) {
		display: none;
	}

	/* Room around the stop square for the arc that turns while a change
	   runs. */
	:global(.page.tool-editor .toolbar-pane .link.working) {
		position: relative;
		overflow: visible;
	}

	/* The way back to talking sits inside the text box, at its end. */
	:global(.page.tool-editor .messagebar-area) {
		position: relative;
	}

	/* Once the person switches, the box grows out of the switch, which sits
	   where its middle is: not as the editor opens. */
	:global(.page.tool-editor.switched .messagebar-area) {
		animation: grow-from-switch 0.2s ease-out;
	}

	:global(.page.tool-editor .messagebar-area .link.talk) {
		position: absolute;
		right: 0;
		bottom: 0;
		width: 48px;
		height: 48px;
	}

	:global(.page.tool-editor .messagebar-area:has(.link.talk) textarea) {
		padding-right: 48px;
	}

	@keyframes -global-grow-from-switch {
		from {
			opacity: 0;
			transform: scaleX(0.2);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		:global(.page.tool-editor.switched .messagebar-area) {
			animation: none;
		}
	}

	/* Each bar fades in a wrapper of its own, which Framework7 does not know
	   to put at the bottom of the page: the wrapper is put there, and the bar
	   at the bottom of it, growing up from there. */
	.bar {
		position: absolute;
		left: 0;
		right: 0;
		bottom: 0;
		height: calc(var(--f7-toolbar-height) + var(--f7-safe-area-bottom, 0px));
		z-index: 1;
	}

	.bar > :global(.toolbar) {
		position: absolute;
		left: 0;
		right: 0;
		top: auto;
		bottom: 0;
	}
</style>
