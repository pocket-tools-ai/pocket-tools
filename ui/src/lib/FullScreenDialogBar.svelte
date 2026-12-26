<script lang="ts">
	import { mdiClose } from '@mdi/js';
	import { Button, Link, Navbar, f7, theme } from 'framework7-svelte';

	import MdiIcon from './MdiIcon.svelte';
	import { m } from './paraglide/messages.js';

	let {
		title,
		actionLabel,
		canAct,
		onAct,
		hasChanges,
		actionTestId,
	}: {
		title: string;
		/** What commits what is on the page, such as Save or Send. */
		actionLabel: string;
		canAct: boolean;
		onAct: () => void;
		hasChanges: boolean;
		actionTestId: string;
	} = $props();

	function closeAsking() {
		const leave = () => f7.views.main.router.back();
		if (!hasChanges) return leave();
		f7.dialog.confirm(m.discard_changes_confirm(), leave);
	}
</script>

<!-- Material 3's full-screen dialog: close at the left, which asks before
     losing what was changed, and the button that commits at the right, only
     once there is something to commit: greyed out, a filled one looks broken.
     iOS keeps its way back, and the bold word, grey until it can. -->
{#snippet close()}
	<Link
		iconOnly
		onclick={closeAsking}
		aria-label={m.editor_close()}
		data-back
		data-testid="close"
	>
		<MdiIcon path={mdiClose} />
	</Link>
{/snippet}

{#snippet action()}
	{#if theme.ios}
		<Link
			class="text-bold"
			disabled={!canAct}
			onClick={onAct}
			data-testid={actionTestId}
		>
			{actionLabel}
		</Link>
	{:else}
		<!-- Filled, as Google's own apps commit an edit, rather than the text
		     button Material 3 draws: it is what the page is for. -->
		<Button
			fill
			round
			small
			class="commit"
			disabled={!canAct}
			onClick={onAct}
			data-testid={actionTestId}
		>
			{actionLabel}
		</Button>
	{/if}
{/snippet}

<Navbar
	{title}
	backLink={theme.ios}
	transparent={!theme.ios}
	left={theme.ios ? undefined : close}
	right={theme.ios || hasChanges ? action : undefined}
/>

<style>
	/* Off the edge, as Material 3 keeps what trails in its top bar. */
	:global(.navbar .commit) {
		margin-inline-end: 12px;
		padding-inline: 16px;
	}
</style>
