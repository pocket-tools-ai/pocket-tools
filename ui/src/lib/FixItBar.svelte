<script lang="ts">
	import { mdiClose } from '@mdi/js';
	import { Button } from 'framework7-svelte';

	import MdiIcon from './MdiIcon.svelte';
	import { commands } from './bindings';
	import { alertOnFailure } from './dialogs';
	import { m } from './paraglide/messages.js';
	import { type PageError, fixRequest } from './page-errors';
	import { showEditor } from './show-editor';

	/** Offers to have what went wrong in the tool's page fixed, in the tool
	 * editor: the author's fix is the tool's next version, anyone else's goes
	 * to the author. */
	let { toolId, errors }: { toolId: string; errors: PageError[] } = $props();

	let dismissed = $state(false);

	async function fix() {
		const asked = fixRequest(errors);
		const opened = await alertOnFailure(m.editor_open_failed(), () =>
			commands.openEditor(toolId),
		);
		if (opened) showEditor(opened, asked);
	}
</script>

{#if errors.length > 0 && !dismissed}
	<div class="fix-it" role="alert" data-testid="fix-it-bar">
		<span class="said">{m.tool_went_wrong()}</span>
		<Button fill small onClick={fix} data-testid="fix-it"
			>{m.tool_fix_it()}</Button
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

	.said {
		flex: 1;
	}
</style>
