<script lang="ts">
	import { Page, f7 } from 'framework7-svelte';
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
	import { m } from '../lib/paraglide/messages.js';
	import { showToolAsItRuns } from '../lib/show-tool';

	let {
		opened,
		firstRequest,
		routeAfterMerge,
		f7router,
	}: {
		opened: OpenedEditor;
		firstRequest?: FirstRequest;
		routeAfterMerge?: string;
		f7router: { back(): void };
	} = $props();

	// A page shows one editor for as long as it is there.
	const draft = new Draft(untrack(() => opened));
	const { editorId, mode } = draft;
	const api = new ToolApi({ draftOfEditor: editorId });

	const access = new GatewayAccess();
	const conversation = new Conversation(editorId, access);
	const talk = new LiveTalk(draft, conversation);
	const editorExit = new EditorExit(
		draft,
		() => f7router.back(),
		() => conversation.summarizeForAuthor(),
		untrack(() => routeAfterMerge),
	);

	const isTextBoxShown = $derived(talk.talkState === 'off');

	// So that the bars animate only as the person switches, not as the editor
	// opens.
	let switched = $state(false);
	let typingAsked = false;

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

	$effect(() => {
		if (!isTextBoxShown || !typingAsked) return;
		typingAsked = false;
		document.querySelector<HTMLElement>('#editor-typed')?.focus();
	});

	// It is what runs while the customization stays diverged.
	function openAuthorsVersionInstead() {
		f7.dialog.alert(m.editor_merge_not_run(), () => {
			f7router.back();
			if (draft.toolId)
				showToolAsItRuns(
					draft.toolId,
					untrack(() => routeAfterMerge),
				);
		});
	}

	// A change request is described, and a diverged customization merged, before
	// the first talk. An editor opened with a request of its own stays at the
	// text box, where that can be stopped.
	onMount(() => {
		let left = false;
		const request = untrack(() => firstRequest);
		if (request) talk.end();
		(async () => {
			await access.handOverPlanFromStore();
			const descriptionToReadAloud =
				!left && mode === 'tryingRequest'
					? await conversation.describeChangeRequest()
					: undefined;
			// Shown again after saving it failed, it may be merged already.
			if (
				!left &&
				mode === 'mergingCustomization' &&
				!(await draft.readDraft()).customizationIsMerged &&
				(await conversation.mergeCustomization()) === 'refused'
			)
				return openAuthorsVersionInstead();
			if (!request) talk.beginFirst(descriptionToReadAloud);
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
		<div class={conversation.isChanging ? 'tool changing' : 'tool'}>
			{#if draft.filesHash && !draft.isBlank}
				<!-- Anew for each change: what the last page subscribed to ends with it. -->
				{#key draft.filesHash}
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
				onclose={granted => access.closeOffer(granted)}
			/>
		{/if}
	</div>

	{#if isTextBoxShown}
		<div class="bar" transition:fade={{ duration: switching }}>
			<TextBar
				{conversation}
				{editorExit}
				isBlank={draft.isBlank}
				ontalk={talkInstead}
			/>
		</div>
	{:else}
		<div class="bar" transition:fade={{ duration: switching }}>
			<TalkBar {talk} {conversation} {editorExit} ontype={typeInstead} />
		</div>
	{/if}
</Page>

<style>
	.editor {
		position: absolute;
		inset: 0 0 var(--keyboard-inset-height, 0px);
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		background: color-mix(
			in srgb,
			var(--f7-theme-color) 16%,
			var(--f7-page-bg-color)
		);
	}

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

	/* Offsets alone don't stretch a frame. */
	.tool > :global(iframe) {
		position: absolute;
		top: 0;
		left: 0;
		height: 100%;
	}

	.tool.changing :global(iframe) {
		pointer-events: none;
	}

	/* Room for the bar, which Framework7 places at the bottom of the page. */
	.dock {
		flex: 0 0 auto;
		padding: 0 16px
			calc(var(--f7-toolbar-height) + var(--f7-safe-area-bottom, 0px));
	}

	:global(.page.tool-editor) {
		/* What the safe area leaves room for is behind the keyboard. */
		--f7-safe-area-bottom: max(
			0px,
			env(safe-area-inset-bottom, 0px) - var(--keyboard-inset-height, 0px)
		);
		--f7-toolbar-height: 76px;
		--f7-messagebar-height: 76px;
		--f7-messagebar-textarea-height: 48px;
	}

	/* Or each bar would size its buttons from its own height. */
	:global(.page.tool-editor .toolbar-pane) {
		/* Material gives panes no box of their own. */
		display: flex;
		align-items: center;
		height: 48px;
		align-self: center;
		border-radius: 24px;
	}

	/* Material has no glass. */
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

	:global(.page.tool-editor .toolbar.talking .toolbar-inner) {
		justify-content: space-between;
		top: 0;
		height: 100%;
		padding-top: 0;
		padding-bottom: 0;
		align-items: center;
	}

	/* Some webviews barely blur the glass over the conversation. */
	:global(.page.tool-editor .messagebar textarea) {
		/* Framework7 sizes it inline, and a maximum still holds over that. */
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

	:global(.md .page.tool-editor .messagebar textarea) {
		background-color: color-mix(
			in srgb,
			var(--f7-theme-color) 18%,
			transparent
		);
	}

	:global(.page.tool-editor .toolbar),
	:global(.page.tool-editor .messagebar) {
		--f7-toolbar-bg-color: transparent;
		--f7-bars-bg-color: transparent;
		--f7-messagebar-bg-color: transparent;
		background: none;
	}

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

	:global(.page.tool-editor .messagebar .toolbar-pane) {
		align-self: flex-end;
	}

	/* iOS blurs and fades what is under its bars. */
	:global(.page.tool-editor .toolbar::before),
	:global(.page.tool-editor .toolbar::after) {
		display: none;
	}

	/* For the arc that turns around it. */
	:global(.page.tool-editor .toolbar-pane .link.working) {
		position: relative;
		overflow: visible;
	}

	:global(.page.tool-editor .messagebar-area) {
		position: relative;
	}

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

	/* Framework7 puts its own bars at the bottom of the page, but not these
	   wrappers. */
	.bar {
		position: absolute;
		left: 0;
		right: 0;
		bottom: var(--keyboard-inset-height, 0px);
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
