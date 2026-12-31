<script lang="ts">
	import { Preloader } from 'framework7-svelte';
</script>

<div class="space-under-navbar" data-testid="page-loading">
	<Preloader />
</div>

<style>
	.space-under-navbar {
		position: absolute;
		inset: 0;
		padding-top: var(--f7-page-navbar-offset, 0px);
		display: grid;
		place-items: center;
	}
</style>
