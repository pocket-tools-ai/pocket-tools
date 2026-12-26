<script lang="ts">
	import { Toggle } from 'framework7-svelte';

	let {
		isGranted,
		disabled = false,
		save,
	}: {
		isGranted: boolean;
		disabled?: boolean;
		/** Says whether it was saved. */
		save: (isGranted: boolean) => Promise<boolean>;
	} = $props();

	let saving = $state(false);
	// A switch stays where it was moved to: it is drawn again when that was
	// not saved.
	let timesNotSaved = $state(0);

	async function change(now: boolean) {
		if (now === isGranted) return;
		saving = true;
		if (!(await save(now))) timesNotSaved += 1;
		saving = false;
	}
</script>

{#key timesNotSaved}
	<Toggle
		checked={isGranted}
		disabled={disabled || saving}
		onToggleChange={change}
	/>
{/key}
