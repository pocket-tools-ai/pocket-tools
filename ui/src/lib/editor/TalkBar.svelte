<script lang="ts">
	import { mdiKeyboardOutline } from '@mdi/js';
	import { Link, Toolbar, ToolbarPane } from 'framework7-svelte';

	import MdiIcon from '../MdiIcon.svelte';
	import VoiceOrb from '../VoiceOrb.svelte';
	import { m } from '../paraglide/messages.js';
	import FinishButton from './FinishButton.svelte';
	import QuitButton from './QuitButton.svelte';
	import type { Conversation } from './conversation.svelte';
	import type { EditorExit } from './editor-exit';
	import type { LiveTalk } from './live-talk.svelte';

	let {
		talk,
		conversation,
		editorExit,
		isOnTour,
		ontype,
	}: {
		talk: LiveTalk;
		conversation: Conversation;
		editorExit: EditorExit;
		/** Its buttons are being shown, before the talk begins: they look as they
		 * will while it goes on. */
		isOnTour: boolean;
		ontype(): void;
	} = $props();

	const busy = $derived(conversation.isBusy);

	const isPaused = $derived(talk.talkState === 'paused');
	const orbState = $derived(isOnTour ? 'listening' : talk.orbState);
	const isConnecting = $derived(orbState === 'connecting');
	const talkStateShown = $derived(
		{
			connecting: m.editor_voice_connecting(),
			listening: m.editor_voice_listening(),
			paused: m.editor_voice_paused(),
			speaking: m.editor_voice_speaking(),
		}[orbState],
	);
</script>

<Toolbar bottom class="talking">
	<ToolbarPane><QuitButton {editorExit} disabled={busy} /></ToolbarPane>
	<!-- By hand: ToolbarPane drops its own class when given one. -->
	<div class="toolbar-pane switch">
		<button
			type="button"
			class={isPaused ? 'pause paused' : 'pause'}
			onclick={() => (isPaused ? talk.goOn() : talk.pause())}
			disabled={isConnecting}
			aria-label={isConnecting
				? talkStateShown
				: `${talkStateShown}. ${isPaused ? m.editor_go_on() : m.editor_pause()}`}
			data-testid={isPaused ? 'editor-go-on' : 'editor-pause'}
		>
			<VoiceOrb voice={talk.voice} {orbState} />
			<span class="state">{talkStateShown}</span>
		</button>
		<Link
			iconOnly
			onclick={ontype}
			aria-label={m.editor_type_instead()}
			data-testid="editor-end-talk"
		>
			<MdiIcon path={mdiKeyboardOutline} />
		</Link>
	</div>
	<ToolbarPane>
		<FinishButton {editorExit} disabled={busy} />
	</ToolbarPane>
</Toolbar>

<style>
	/* In the middle of the screen, however wide the panes on either side. */
	.switch {
		position: absolute;
		top: 50%;
		left: 50%;
		transform: translate(-50%, -50%);
	}

	:global(.switched) .switch {
		animation: switch-returns 0.2s ease-out;
	}

	@keyframes -global-switch-returns {
		from {
			opacity: 0;
			transform: translate(-50%, -50%) scaleX(2);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		:global(.switched) .switch {
			animation: none;
		}
	}

	.pause {
		display: flex;
		align-items: center;
		gap: 10px;
		/* Of one width in every state, so nothing around it moves. Framework7
		   stretches every button across its row. */
		width: 138px;
		height: 48px;
		border: 0;
		border-radius: 24px;
		padding: 0 8px 0 4px;
		background: none;
		color: var(--f7-text-color);
		font: inherit;
		text-align: start;
		cursor: pointer;
	}

	.pause.paused {
		justify-content: center;
		gap: 8px;
		padding: 0;
		background: var(--f7-theme-color);
		color: #fff;
	}

	.state {
		font-size: 16px;
		font-weight: 600;
		white-space: nowrap;
	}
</style>
