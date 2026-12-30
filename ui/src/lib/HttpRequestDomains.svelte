<script lang="ts">
	import { List, ListItem } from 'framework7-svelte';

	let {
		domains,
		onChoose,
	}: {
		domains: string[];
		onChoose: (domains: string[]) => void;
	} = $props();

	// svelte-ignore state_referenced_locally
	let chosen = $state([...domains]);

	function toggle(domain: string) {
		chosen = chosen.includes(domain)
			? chosen.filter(other => other !== domain)
			: [...chosen, domain];
		onChoose($state.snapshot(chosen));
	}
</script>

<List dividersIos>
	{#each domains as domain (domain)}
		<ListItem
			checkbox
			name="domain"
			title={domain}
			checked={chosen.includes(domain)}
			onChange={() => toggle(domain)}
			data-testid="http-request-domain"
		/>
	{/each}
</List>
