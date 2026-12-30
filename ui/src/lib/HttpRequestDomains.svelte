<script lang="ts">
	import { sentence } from './sentence';
	import type { DomainWithPurpose } from './tool-api';

	let { domains }: { domains: DomainWithPurpose[] } = $props();
</script>

<ul>
	{#each domains as { domain, purpose } (domain)}
		<li data-testid="http-request-domain">
			<strong>{sentence(purpose)}</strong>
			<span>{domain}</span>
		</li>
	{/each}
</ul>

<style>
	ul {
		margin: 12px 0;
		padding: 0;
		list-style: none;
		text-align: start;
	}

	li {
		padding: 10px 14px;
		border-radius: 12px;
		background: color-mix(in srgb, currentColor 7%, transparent);
		overflow-wrap: anywhere;
	}

	li + li {
		margin-block-start: 8px;
	}

	strong {
		display: block;
		font-weight: 600;
	}

	span {
		font-size: 13px;
		opacity: 0.7;
	}
</style>
