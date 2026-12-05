<script lang="ts">
	import {
		mdiKeyboardOutline,
		mdiMicrophone,
		mdiMicrophoneOff,
		mdiSend,
	} from '@mdi/js';
	import { Button, Navbar, Page } from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import ToolFrame from '../lib/ToolFrame.svelte';
	import { backend } from '../lib/context';
	import { m } from '../lib/paraglide/messages.js';
	import { useSignal } from '../lib/use-signal';
	import { Conversation } from '../lib/voice/conversation.svelte';

	let {
		f7router,
		f7route,
	}: {
		f7router: { navigate: (url: string, options?: object) => void };
		f7route: { params: { toolId: string } };
	} = $props();

	const toolId = $derived(f7route.params.toolId);
	const tool = useSignal(() =>
		backend.tools.value.find(tool => tool.id === toolId),
	);

	// Leaving by any route (the button, the back gesture) ends the session.
	$effect(() => () => {
		backend.endEditingSession(toolId);
	});

	let changing = $state(false);
	let reloadCount = $state(0);
	let said = $state('');
	let typing = $state(false);
	let typedRequest = $state('');

	/** Resolves with what the coding agent says it changed. */
	async function applyChange(request: string): Promise<string> {
		if (changing) throw new Error(m.obrador_busy());
		changing = true;
		try {
			const whatChanged = await backend.requestChange(toolId, request);
			reloadCount += 1;
			return whatChanged;
		} finally {
			changing = false;
		}
	}

	async function requestChange(request: string) {
		said = m.obrador_working();
		try {
			said = await applyChange(request);
		} catch (error) {
			said = String(error);
		}
	}

	const conversation = new Conversation(applyChange);

	// Hands-free: the conversation starts with the obrador and ends with it.
	$effect(() => {
		conversation.start();
		return () => conversation.stop();
	});

	// Typing is the way in when there is no voice.
	$effect(() => {
		if (conversation.unavailable) typing = true;
	});

	function sendTypedRequest(event: SubmitEvent) {
		event.preventDefault();
		const request = typedRequest.trim();
		if (request.length === 0) return;
		typedRequest = '';
		requestChange(request);
	}
</script>

<Page name="obrador" data-testid="obrador-page" class="obrador-page">
	<Navbar title={$tool?.name ?? ''}>
		{#snippet left()}
			<Button
				onclick={() => f7router.navigate('/', { clearPreviousHistory: true })}
				data-testid="obrador-leave"
			>
				{m.obrador_leave()}
			</Button>
		{/snippet}
	</Navbar>

	<div class="workshop">
		<div class="phone" class:changing data-testid="obrador-phone">
			<ToolFrame {toolId} {reloadCount} preview />
		</div>

		<p class="said" data-testid="obrador-said" aria-live="polite">
			{said || conversation.status}
		</p>

		{#if typing}
			<form class="typed" onsubmit={sendTypedRequest}>
				<input
					type="text"
					placeholder={m.obrador_text_placeholder()}
					bind:value={typedRequest}
					data-testid="obrador-text"
				/>
				<button
					type="submit"
					aria-label={m.obrador_send()}
					data-testid="obrador-send"
				>
					<MdiIcon path={mdiSend} />
				</button>
			</form>
		{/if}

		<div class="controls">
			<button
				type="button"
				class="talk"
				class:muted={conversation.muted}
				class:speaking={conversation.state === 'speaking'}
				disabled={conversation.state === 'closed' ||
					conversation.state === 'connecting'}
				aria-label={conversation.muted ? m.obrador_unmute() : m.obrador_mute()}
				aria-pressed={conversation.muted}
				onclick={() => conversation.toggleMute()}
				data-testid="obrador-mute"
			>
				<MdiIcon
					path={conversation.muted ? mdiMicrophoneOff : mdiMicrophone}
					size={32}
				/>
			</button>
			<button
				type="button"
				class="type-instead"
				aria-label={m.obrador_type_instead()}
				aria-pressed={typing}
				onclick={() => (typing = !typing)}
				data-testid="obrador-type-instead"
			>
				<MdiIcon path={mdiKeyboardOutline} />
			</button>
		</div>
	</div>
</Page>

<style>
	.workshop {
		height: 100%;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 12px;
		padding: 16px 24px calc(16px + env(safe-area-inset-bottom));
		box-sizing: border-box;
	}

	.phone {
		flex: 1;
		min-height: 0;
		width: 100%;
		max-width: 420px;
		border-radius: 28px;
		border: 6px solid color-mix(in srgb, currentColor 80%, transparent);
		overflow: hidden;
		position: relative;
	}

	.phone.changing::after {
		content: '';
		position: absolute;
		inset: 0;
		background: linear-gradient(
			100deg,
			rgb(127 127 127 / 12%) 30%,
			rgb(255 255 255 / 40%) 50%,
			rgb(127 127 127 / 12%) 70%
		);
		background-size: 300% 100%;
		animation: shimmer 1.6s linear infinite;
	}

	@keyframes shimmer {
		from {
			background-position: 100% 0;
		}
		to {
			background-position: -100% 0;
		}
	}

	.said {
		margin: 0;
		min-height: 1.4em;
		text-align: center;
	}

	.typed {
		display: flex;
		gap: 8px;
		width: 100%;
		max-width: 420px;
	}

	.typed input {
		flex: 1;
		padding: 10px 14px;
		border-radius: 20px;
		border: 1px solid color-mix(in srgb, currentColor 30%, transparent);
	}

	.typed button,
	.type-instead {
		width: 44px;
		height: 44px;
		border-radius: 50%;
		border: 0;
		background: color-mix(in srgb, currentColor 12%, transparent);
		color: inherit;
		display: grid;
		place-items: center;
	}

	.controls {
		display: flex;
		align-items: center;
		gap: 16px;
	}

	.talk.muted {
		background: color-mix(in srgb, currentColor 25%, transparent);
	}

	.talk.speaking {
		box-shadow: 0 0 0 8px
			color-mix(in srgb, var(--f7-theme-color) 30%, transparent);
	}

	.talk:disabled {
		opacity: 0.4;
	}

	.talk {
		transition: box-shadow 0.2s;
		width: 72px;
		height: 72px;
		border-radius: 50%;
		border: 0;
		background: var(--f7-theme-color);
		color: #fff;
		display: grid;
		place-items: center;
	}
</style>
