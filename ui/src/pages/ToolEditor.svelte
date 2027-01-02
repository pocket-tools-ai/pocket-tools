<script lang="ts">
	import { mdiChevronDown, mdiChevronUp } from '@mdi/js';
	import { Page } from 'framework7-svelte';
	import { onMount, untrack } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { fade } from 'svelte/transition';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import PlanSheet from '../lib/PlanSheet.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import { type OpenedEditor, commands } from '../lib/bindings';
	import EditorTour from '../lib/editor/EditorTour.svelte';
	import ConversationLines from '../lib/editor/ConversationLines.svelte';
	import WorkingLine from '../lib/editor/WorkingLine.svelte';
	import StopButton from '../lib/editor/StopButton.svelte';
	import TalkBar from '../lib/editor/TalkBar.svelte';
	import TextBar from '../lib/editor/TextBar.svelte';
	import { GatewayAccess } from '../lib/editor/access.svelte';
	import { Conversation } from '../lib/editor/conversation.svelte';
	import { Draft } from '../lib/editor/draft';
	import { EditorExit } from '../lib/editor/editor-exit';
	import { LiveTalk } from '../lib/editor/live-talk.svelte';
	import { isExplained, markExplained } from '../lib/first-steps.svelte';
	import { mutate } from '../lib/queries/client';
	import type { FirstRequest } from '../lib/show-editor';
	import type { ReadAloudStart } from '../lib/voice/agent';
	import { externalDomainDialogs } from '../lib/external-domain-dialogs';
	import { OutsideLinks } from '../lib/outside-links';
	import { ToolApi } from '../lib/tool-api';
	import { draftIconUrl, toolFileUrl } from '../lib/tool-files';
	import { m } from '../lib/paraglide/messages.js';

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
	const closing = new AbortController();
	$effect(() => () => closing.abort());
	const api = new ToolApi(
		{ draftOfEditor: editorId },
		undefined,
		closing.signal,
		externalDomainDialogs(),
	);

	const outsideLinks = new OutsideLinks(closing.signal);

	const access = new GatewayAccess();
	const conversation = new Conversation(editorId, access);
	const talk = new LiveTalk(draft, conversation);
	const editorExit = new EditorExit(
		draft,
		() => f7router.back(),
		() => conversation.summarizeForAuthor(),
	);

	const isProposing = mode === 'proposing';
	const hasMetEditor = isExplained('meetEditor');
	const wasBroken = draft.isBroken;
	// Not over a request, a change of someone's or a broken tool, which is what
	// they came for.
	let isOnTour = $state(
		untrack(() => !firstRequest) &&
			!wasBroken &&
			mode !== 'tryingRequest' &&
			mode !== 'merging' &&
			(!hasMetEditor || (isProposing && !isExplained('proposeAChange'))),
	);

	if (untrack(() => isOnTour)) {
		markExplained('meetEditor');
		if (isProposing) markExplained('proposeAChange');
	}

	function endTour() {
		isOnTour = false;
		talk.beginFirst();
	}

	const isTextBoxShown = $derived(talk.talkState === 'off');

	// A blank tool has nothing to show: it is talked into being first. Nor has a
	// broken one until it is repaired, which then comes up to be seen.
	const hasPreview = $derived(
		!!draft.filesHash && !draft.isBlank && !draft.isBroken,
	);
	// Wide enough for both: the conversation a little wider than a phone, and
	// the tool beside it, always shown, at least as wide as a phone.
	const roomForBoth = new MediaQuery('min-width: 860px');
	const isSideBySide = $derived(roomForBoth.current);
	let isPreviewShown = $state(false);
	// Beside the chat, the tool's card is there from the start, empty until
	// the first change builds something.
	const hasSheet = $derived(isSideBySide ? !!draft.filesHash : hasPreview);
	const hasPreviewBar = $derived(hasPreview && !isSideBySide);
	const isPreviewOver = $derived(hasPreviewBar && isPreviewShown);
	// Each version built comes up to be seen, the one there on opening too. A
	// change thrown away goes back to one already seen, which stays where it is.
	const versionsSeen = new Set<string>();
	$effect(() => {
		const version = draft.filesHash;
		if (!version || !hasPreview || versionsSeen.has(version)) return;
		versionsSeen.add(version);
		untrack(showPreview);
	});

	// What is being done now shows in the preview bar, or just above the
	// bottom bar where there is none.
	const working = $derived(conversation.lines.filter(line => line.isWorking));
	const doingNow = $derived(working.at(-1));
	let workingHeight = $state(0);
	let miniBarHeight = $state(0);
	let stopWidth = $state(0);

	// Grown to several lines, the text box pushes up what is above it.
	let bottomBar = $state<HTMLElement>();
	let textBoxOverflow = $state(0);
	$effect(() => {
		const messagebar = bottomBar?.querySelector<HTMLElement>('.messagebar');
		if (!bottomBar || !messagebar) return;
		const bar = bottomBar;
		const observer = new ResizeObserver(() => {
			textBoxOverflow = Math.max(0, messagebar.offsetHeight - bar.offsetHeight);
		});
		observer.observe(messagebar);
		return () => {
			observer.disconnect();
			textBoxOverflow = 0;
		};
	});

	function showPreview() {
		isPreviewShown = true;
	}

	function hidePreview() {
		isPreviewShown = false;
	}

	function togglePreview() {
		if (isPreviewShown) hidePreview();
		else showPreview();
	}

	let conversationLines = $state<ConversationLines>();

	function showSentMessage() {
		hidePreview();
		conversationLines?.followLatest();
	}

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

	/** What the editor says by itself of what they opened. */
	async function introduce(): Promise<ReadAloudStart | undefined> {
		if (mode === 'tryingRequest') {
			const readAloud = await conversation.describeChangeRequest();
			return readAloud && { readAloud };
		}
		if (mode === 'merging') {
			await conversation.introduceMerge();
			return;
		}
		if (!wasBroken) return;
		const readRepairPlan = await conversation.proposeRepairPlan();
		return readRepairPlan ? { readRepairPlan } : undefined;
	}

	// A change request or a broken tool is described before the first talk. An
	// editor opened with a request of its own stays at the text box, where that
	// can be stopped.
	onMount(() => {
		let left = false;
		const request = untrack(() => firstRequest);
		if (request) talk.end();
		(async () => {
			await access.handOverPlanFromStore();
			const toReadAloud = left ? undefined : await introduce();
			if (isOnTour) return;
			if (!request) talk.beginFirst(toReadAloud);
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
	// A string: Page passes its class on as given, unlike an element.
	class={['tool-editor', switched && 'switched', isSideBySide && 'side-by-side']
		.filter(Boolean)
		.join(' ')}
	pageContent={false}
	data-testid="tool-editor-page"
>
	<div
		class="editor"
		style:--text-box-overflow="{textBoxOverflow}px"
		style:--working-height="{workingHeight}px"
		style:--mini-bar-height="{hasPreviewBar ? miniBarHeight : 0}px"
	>
		<div class="chat" inert={isPreviewOver}>
			<div class="dock">
				<ConversationLines
					bind:this={conversationLines}
					{conversation}
					isBlank={draft.isBlank}
				/>
			</div>
		</div>

		{#if hasSheet}
			<!-- The tool slides down under the bar below it and back up out of
			     it. Kept while hidden, so it stays where the person left it. -->
			<div class="sheet-room">
				<div
					class={isSideBySide || isPreviewShown ? 'sheet shown' : 'sheet'}
					inert={!isSideBySide && !isPreviewShown}
					data-testid="editor-preview"
				>
					<div class="tool">
						<!-- A blank tool's placeholder page is not shown: the card waits empty. -->
						{#if hasPreview}
							<!-- Anew for each change: what the last page subscribed to ends with it. -->
							{#key draft.filesHash}
								<ToolFrame
									{api}
									src={toolFileUrl(`${editorId}.draft`, 'index.html')}
									onOutsideLink={address =>
										outsideLinks.openFromDraft(draft.name, address)}
								/>
							{/key}
						{/if}
					</div>
				</div>
			</div>
		{/if}

		{#if hasPreviewBar}
			<!-- Always there: it shows the tool, or puts it away into itself. -->
			<div class="mini-bar-room" bind:clientHeight={miniBarHeight}>
				<button
					type="button"
					class="mini-bar"
					onclick={togglePreview}
					aria-label={isPreviewShown
						? m.editor_hide_tool()
						: m.editor_show_tool()}
					aria-expanded={isPreviewShown}
					data-testid="editor-preview-bar"
				>
					{#if draft.filesHash}
						<img
							class="mini-icon"
							src={draftIconUrl(editorId, draft.filesHash)}
							alt=""
						/>
					{/if}
					<!-- What is being done now shows here while it lasts, so nothing
					     around moves. -->
					{#if doingNow}
						<span class="mini-doing">
							{#key doingNow.id}<WorkingLine text={doingNow.text} />{/key}
						</span>
					{:else}
						<span class="mini-name">{draft.name}</span>
					{/if}
					{#if conversation.isChanging}
						<span class="stop-room" style:width="{stopWidth}px"></span>
					{/if}
					<MdiIcon path={isPreviewShown ? mdiChevronDown : mdiChevronUp} />
				</button>
				<!-- Over the room the bar leaves it: a button can't hold another. -->
				{#if conversation.isChanging}
					<div class="mini-stop" bind:clientWidth={stopWidth}>
						<StopButton {conversation} />
					</div>
				{/if}
			</div>
		{/if}

		<div class="working" bind:clientHeight={workingHeight}>
			{#if (working.length > 0 || conversation.isChanging) && !hasPreviewBar}
				<div class="working-row">
					<div class="working-lines">
						{#each working as line (`${line.id}-working`)}
							<WorkingLine text={line.text} />
						{/each}
					</div>
					{#if conversation.isChanging}<StopButton {conversation} />{/if}
				</div>
			{/if}
		</div>

		{#if access.offering}
			<PlanSheet
				missing={access.offering}
				onclose={granted => access.closeOffer(granted)}
			/>
		{/if}
	</div>

	{#if isTextBoxShown}
		<div
			class="bar"
			bind:this={bottomBar}
			transition:fade={{ duration: switching }}
		>
			<TextBar
				{conversation}
				{editorExit}
				isBlank={draft.isBlank}
				onsent={showSentMessage}
				ontalk={talkInstead}
			/>
		</div>
	{:else}
		<div class="bar" transition:fade={{ duration: switching }}>
			<TalkBar
				{talk}
				{conversation}
				{editorExit}
				{isOnTour}
				ontype={typeInstead}
			/>
		</div>
	{/if}

	{#if isOnTour}
		<EditorTour {hasMetEditor} {isProposing} onend={endTour} />
	{/if}
</Page>

<style>
	.editor {
		--bottom-bar-height: calc(
			var(--f7-toolbar-height) + var(--f7-safe-area-bottom, 0px) +
				var(--text-box-overflow)
		);
		position: absolute;
		inset: 0 0 var(--keyboard-inset-height, 0px);
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		background: var(--editor-ground-color);
	}

	.chat {
		position: absolute;
		inset: 0 0
			calc(
				var(--bottom-bar-height) + var(--working-height) +
					var(--mini-bar-height)
			);
		display: flex;
		flex-direction: column;
		/* Clear of the screen's top, as the tool's card is. */
		padding-top: calc(var(--f7-safe-area-top, 0px) + 12px);
	}

	/* Above the bar, and above what is being done now. */
	.mini-bar-room {
		position: absolute;
		/* Apart from the tool's card above it. */
		padding-top: 8px;
		left: 0;
		right: 0;
		bottom: calc(var(--bottom-bar-height) + var(--working-height));
		display: flex;
		flex-direction: column;
		/* The bottom bar has room of its own round its buttons. */
		padding-bottom: 0;
		z-index: 1;
	}

	.mini-bar {
		flex: 0 0 auto;
		/* Framework7 makes every button as wide as what holds it, margins aside. */
		width: auto;
		box-sizing: border-box;
		display: flex;
		align-items: center;
		gap: 10px;
		height: 52px;
		margin: 0 12px;
		padding: 0 14px;
		border: 0;
		border-radius: 16px;
		background: var(--f7-page-bg-color);
		color: var(--f7-text-color);
		font: inherit;
		box-shadow: 0 2px 12px rgb(0 0 0 / 25%);
		cursor: pointer;
		/* Its ripple as a Framework7 button's, inside its round corners. */
		--f7-touch-ripple-color: rgba(var(--f7-theme-color-rgb), 0.25);
		position: relative;
		overflow: hidden;
		z-index: 0;
	}

	.mini-icon {
		width: 32px;
		height: 32px;
		border-radius: 8px;
	}

	.stop-room {
		flex: none;
	}

	.mini-stop {
		position: absolute;
		/* Before the bar's arrow. */
		right: calc(12px + 14px + 24px + 10px);
		top: 8px;
		height: 52px;
		display: flex;
		align-items: center;
		z-index: 1;
	}

	.mini-doing {
		flex: 1;
		min-width: 0;
	}

	.mini-doing :global(.working) {
		padding: 0;
	}

	.mini-name {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		text-align: start;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-weight: 600;
	}

	/* Inset all round, so it reads as a card on the chat: it ends where the
	   bar begins, and the chat's ground shows at its sides. */
	.sheet-room {
		position: absolute;
		inset: calc(var(--f7-safe-area-top, 0px) + 10px) 10px
			calc(
				var(--bottom-bar-height) + var(--working-height) +
					var(--mini-bar-height)
			);
		pointer-events: none;
	}

	.sheet {
		position: absolute;
		inset: 0;
		pointer-events: auto;
		display: flex;
		flex-direction: column;
		overflow: hidden;
		border-radius: 20px;
		background: var(--f7-page-bg-color);
		box-shadow: 0 2px 16px rgb(0 0 0 / 35%);
		/* Rounds the frame's corners in every webview. */
		isolation: isolate;
		/* Hidden, it has slid down under the bar it is put away in, fading as
		   it goes: whole, so its corners and shadow stay round. */
		transform: translateY(100%);
		opacity: 0;
		visibility: hidden;
		transition:
			transform 0.35s cubic-bezier(0.3, 0, 0.2, 1),
			opacity 0.35s cubic-bezier(0.6, 0, 1, 1),
			visibility 0s 0.35s;
	}

	.sheet.shown {
		transform: none;
		opacity: 1;
		visibility: visible;
		transition:
			transform 0.35s cubic-bezier(0.3, 0, 0.2, 1),
			opacity 0.35s cubic-bezier(0, 0, 0.4, 1);
	}

	@media (prefers-reduced-motion: reduce) {
		.sheet,
		.sheet.shown {
			transition: none;
		}
	}

	/* A little wider than a phone's screen. */
	:global(.page.tool-editor.side-by-side) {
		--chat-width: 440px;
	}

	.working {
		position: absolute;
		left: 0;
		right: 0;
		bottom: var(--bottom-bar-height);
	}

	.working-row {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 4px 16px 6px;
	}

	.working-lines {
		flex: 1;
		min-width: 0;
	}

	:global(.page.side-by-side) .chat,
	:global(.page.side-by-side) .working,
	:global(.page.side-by-side) .bar {
		right: auto;
		width: var(--chat-width);
	}

	/* A card on the editor's ground, as the tool was above the chat. */
	:global(.page.side-by-side) .sheet-room {
		inset: calc(var(--f7-safe-area-top, 0px) + 12px) 12px 12px
			calc(var(--chat-width) + 12px);
	}

	:global(.page.side-by-side) .sheet {
		border-radius: 24px;
		box-shadow: 0 2px 12px rgb(0 0 0 / 35%);
		transform: none;
		transition: none;
	}

	.tool {
		position: relative;
		flex: 1 1 0;
		min-height: 0;
	}

	/* Offsets alone don't stretch a frame. */
	.tool > :global(iframe) {
		position: absolute;
		top: 0;
		left: 0;
		height: 100%;
	}

	.dock {
		flex: 1 1 0;
		min-height: 0;
		display: flex;
		padding: 0 16px;
	}

	:global(.page.tool-editor) {
		--editor-ground-color: color-mix(
			in srgb,
			var(--f7-theme-color) 16%,
			var(--f7-page-bg-color)
		);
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

	/* Opaque: nothing behind it shows through while it grows. */
	:global(.md .page.tool-editor .messagebar textarea) {
		background-color: color-mix(
			in srgb,
			var(--f7-theme-color) 18%,
			var(--editor-ground-color)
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
