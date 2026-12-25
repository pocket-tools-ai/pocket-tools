<script lang="ts">
	import { mdiClose } from '@mdi/js';
	import { Button } from 'framework7-svelte';

	import MdiIcon from './MdiIcon.svelte';
	import { commands } from './bindings';
	import { alertOnFailure } from './dialogs';
	import { m } from './paraglide/messages.js';
	import { type PageError, requestToFix } from './page-errors';
	import { showEditor } from './show-editor';

	/** Offers to have what went wrong in the tool's page fixed, in the tool
	 * editor: the author's fix is the tool's next version, anyone else's goes
	 * to the author. `onEditorOpened` hears once the editor opens for it. */
	let {
		toolId,
		errors,
		onEditorOpened,
	}: { toolId: string; errors: PageError[]; onEditorOpened?: () => void } =
		$props();

	let dismissed = $state(false);
	// One editor for one tap: a second would ask, and pay, twice.
	let openingEditor = $state(false);

	async function openEditorToFix() {
		if (openingEditor) return;
		openingEditor = true;
		try {
			const request = requestToFix(errors);
			const opened = await alertOnFailure(m.editor_open_failed(), () =>
				commands.openEditor(toolId),
			);
			if (!opened) return;
			onEditorOpened?.();
			await showEditor(opened, request);
		} finally {
			openingEditor = false;
		}
	}
</script>

{#if errors.length > 0 && !dismissed}
	<div class="fix-it" role="alert" data-testid="fix-it-bar">
		<span class="message">{m.tool_went_wrong()}</span>
		<Button
			fill
			small
			disabled={openingEditor}
			onClick={openEditorToFix}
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

	.message {
		flex: 1;
	}
</style>
