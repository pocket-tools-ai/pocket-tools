<script lang="ts">
	import {
		mdiClose,
		mdiContentSave,
		mdiKeyboardOutline,
		mdiPause,
	} from '@mdi/js';
	import { Button } from 'framework7-svelte';
	import { fade } from 'svelte/transition';

	import MdiIcon from '../MdiIcon.svelte';
	import { m } from '../paraglide/messages.js';

	let { onstart }: { onstart(): void } = $props();

	// In the order the bar at the bottom has them, from left to right.
	const BUTTONS = [
		{
			icon: mdiClose,
			where: m.editor_welcome_at_left,
			does: m.editor_welcome_close,
		},
		{
			icon: mdiPause,
			where: m.editor_welcome_in_middle,
			does: m.editor_welcome_pause,
		},
		{
			icon: mdiKeyboardOutline,
			where: m.editor_welcome_in_middle,
			does: m.editor_welcome_type,
		},
		{
			icon: mdiContentSave,
			where: m.editor_welcome_at_right,
			does: m.editor_welcome_save,
		},
	];
</script>

<!-- The first time in the editor, before it begins to listen. -->
<div
	class="welcome"
	role="dialog"
	aria-modal="true"
	aria-labelledby="editor-welcome-title"
	data-testid="editor-welcome"
	out:fade={{ duration: 200 }}
>
	<div class="content">
		<h1 id="editor-welcome-title">{m.editor_welcome_title()}</h1>
		<p>{m.editor_welcome_text()}</p>
		<h2>{m.editor_welcome_buttons()}</h2>
		<ul>
			{#each BUTTONS as { icon, where, does } (icon)}
				<li>
					<span class="button-look"><MdiIcon path={icon} /></span>
					<span>
						<strong>{does()}</strong>
						<small>{where()}</small>
					</span>
				</li>
			{/each}
		</ul>
	</div>
	<div class="start">
		<Button
			fill
			round
			large
			onClick={onstart}
			data-testid="editor-welcome-start"
		>
			{m.editor_welcome_start()}
		</Button>
	</div>
</div>

<style>
	.welcome {
		position: absolute;
		inset: 0;
		z-index: 10;
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		padding-block: var(--f7-safe-area-top, 0px)
			calc(var(--f7-safe-area-bottom, 0px) + 24px);
		background: var(--editor-ground-color);
		color: var(--f7-text-color);
	}

	.content {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		width: 100%;
		max-width: 480px;
		box-sizing: border-box;
		margin-inline: auto;
		padding: 32px 24px 16px;
	}

	h1 {
		margin: 0;
		font-size: 28px;
		line-height: 1.2;
	}

	h2 {
		margin: 32px 0 0;
		font-size: 18px;
	}

	p {
		margin: 16px 0 0;
		font-size: 18px;
		line-height: 1.5;
	}

	ul {
		margin: 16px 0 0;
		padding: 0;
		list-style: none;
		display: grid;
		gap: 16px;
	}

	li {
		display: flex;
		align-items: center;
		gap: 16px;
	}

	.button-look {
		flex: none;
		display: grid;
		place-items: center;
		width: 48px;
		height: 48px;
		border-radius: 50%;
		background: color-mix(in srgb, var(--f7-theme-color) 18%, transparent);
	}

	strong,
	small {
		display: block;
		line-height: 1.35;
	}

	strong {
		font-size: 17px;
		font-weight: 600;
	}

	small {
		font-size: 15px;
		opacity: 0.75;
	}

	.start {
		width: 100%;
		max-width: 480px;
		box-sizing: border-box;
		margin-inline: auto;
		padding: 16px 24px 0;
	}
</style>
