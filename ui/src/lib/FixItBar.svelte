<script lang="ts">
	import { mdiClose } from '@mdi/js';
	import { Button } from 'framework7-svelte';
	import { onDestroy } from 'svelte';

	import MdiIcon from './MdiIcon.svelte';
	import { commands } from './bindings';
	import { alertOnFailure } from './dialogs';
	import { m } from './paraglide/messages.js';
	import { type PageError, requestToFix } from './page-errors';
	import { openEditorToFix } from './show-editor';
	import { toolOfThisWindow } from './tool-window';

	let {
		toolId,
		errors,
		onAskedToFix,
	}: { toolId: string; errors: PageError[]; onAskedToFix: () => void } =
		$props();

	let dismissed = $state(false);
	// One editor for one tap: a second would ask, and pay, twice.
	let openingEditor = $state(false);

	let left = false;
	onDestroy(() => (left = true));

	async function askToFix() {
		if (openingEditor) return;
		openingEditor = true;
		const text = requestToFix(errors);
		try {
			if (toolOfThisWindow) await askInLauncher(text);
			else
				await openEditorToFix(
					toolId,
					{ text, onAnswered: onAskedToFix },
					() => !left,
				);
		} finally {
			openingEditor = false;
		}
	}

	async function askInLauncher(text: string) {
		const isAsked = await alertOnFailure(m.editor_open_failed(), async () => {
			await commands.fixToolInLauncher(toolId, text);
			return true;
		});
		if (isAsked) onAskedToFix();
	}
</script>

{#if errors.length > 0 && !dismissed}
	<div class="fix-it" role="alert" data-testid="fix-it-bar">
		<span class="what-happened">{m.tool_went_wrong()}</span>
		<Button
			fill
			small
			disabled={openingEditor}
			onClick={askToFix}
			data-testid="fix-it">{m.tool_fix_it()}</Button
		>
		<Button
			small
			onClick={() => (dismissed = true)}
			aria-label={m.tool_fix_it_dismiss()}
		>
			<MdiIcon path={mdiClose} size={18} />
		</Button>
	</div>
{/if}

<style>
	.fix-it {
		position: absolute;
		inset-inline: 12px;
		bottom: calc(12px + var(--f7-safe-area-bottom, 0px));
		z-index: 20;
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 8px 8px 8px 16px;
		border-radius: 16px;
		background: var(--f7-toast-bg-color, rgb(0 0 0 / 85%));
		color: var(--f7-toast-text-color, white);
		box-shadow: 0 4px 16px rgb(0 0 0 / 25%);
	}

	.what-happened {
		flex: 1;
	}
</style>
