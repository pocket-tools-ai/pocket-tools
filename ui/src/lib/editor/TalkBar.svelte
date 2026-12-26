<script lang="ts">
	import { mdiKeyboardOutline, mdiStop } from '@mdi/js';
	import { Link, Toolbar, ToolbarPane } from 'framework7-svelte';

	import MdiIcon from '../MdiIcon.svelte';
	import VoiceOrb from '../VoiceOrb.svelte';
	import { m } from '../paraglide/messages.js';
	import FinishButton from './FinishButton.svelte';
	import QuitButton from './QuitButton.svelte';
	import TurningArc from './TurningArc.svelte';
	import type { Conversation } from './conversation.svelte';
	import type { Finishing } from './finishing';
	import type { LiveTalk } from './live-talk.svelte';

	let {
		talk,
		conversation,
		finishing,
		busy,
		ontype,
	}: {
		talk: LiveTalk;
		conversation: Conversation;
		finishing: Finishing;
		/** A request runs, or the draft is being handed in. */
		busy: boolean;
		ontype(): void;
	} = $props();

	const changing = $derived(conversation.running === 'change');

	const orbLabel = $derived(
		{
			connecting: m.editor_voice_connecting(),
			listening: m.editor_voice_listening(),
			muted: m.editor_voice_muted(),
			speaking: m.editor_voice_speaking(),
			working: m.editor_voice_working(),
		}[talk.orbState],
	);
</script>

<Toolbar bottom class="talking">
	<ToolbarPane><QuitButton {finishing} disabled={busy} /></ToolbarPane>
	<!-- The switch: the circle, the one microphone, which mutes when
	     touched, and the keyboard beside it. A pane as the others, by
	     hand: ToolbarPane drops its own class when given one. -->
	<div class="toolbar-pane switch">
		<!-- While a change runs it stops it, its arc turning around a stop
		     square. -->
		<button
			type="button"
			class="mic"
			class:stopping={changing}
			onclick={() => (changing ? conversation.stop() : talk.toggleMute())}
			disabled={talk.talkState === 'connecting'}
			aria-label={changing
				? m.editor_stop()
				: talk.talkState === 'muted'
					? m.editor_unmute()
					: m.editor_mute()}
			data-testid={changing ? 'editor-stop' : 'editor-mute'}
		>
			<VoiceOrb voice={talk.voice} orbState={talk.orbState} label={orbLabel} />
			{#if changing}
				<span class="stop-icon"><MdiIcon path={mdiStop} /></span>
				<TurningArc />
			{/if}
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
	<ToolbarPane><FinishButton {finishing} disabled={busy} /></ToolbarPane>
</Toolbar>

<style>
	/* In the middle of the screen, however wide the panes on either side. */
	.switch {
		position: absolute;
		top: 50%;
		left: 50%;
		transform: translate(-50%, -50%);
	}

	/* Once the person switches, the switch comes back where the text box
	   was: not as the editor opens. */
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

	/* As big as the other buttons, the circle in it a little smaller. */
	.mic {
		position: relative;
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

	/* The stop square in the mic's place, while a change runs. */
	.mic.stopping :global(.orb) {
		visibility: hidden;
	}

	.stop-icon {
		position: absolute;
		inset: 0;
		display: grid;
		place-items: center;
	}
</style>
