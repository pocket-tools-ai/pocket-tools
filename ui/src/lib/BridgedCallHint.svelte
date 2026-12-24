<script lang="ts">
	import type { BridgedCallPermissions } from './bindings';
	import { m } from './paraglide/messages.js';
	import { getLocale } from './paraglide/runtime.js';

	// What letting these tools answer a call means for the person.

	let {
		permissions,
		targetNames,
	}: { permissions: BridgedCallPermissions; targetNames: string[] } = $props();

	const names = $derived({
		caller: permissions.callerName,
		target: new Intl.ListFormat(getLocale()).format(targetNames),
	});
</script>

{#if !permissions.readOnly}
	{m.bridged_call_writes_hint()}
	{#if targetNames.length > 0}{m.bridged_call_writes_shares_hint(names)}{/if}
{:else if targetNames.length > 0}
	{m.bridged_call_reads_hint(names)}
{/if}
{#if permissions.destructive}{m.bridged_call_changes_hint()}{/if}
