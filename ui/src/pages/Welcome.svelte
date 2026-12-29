<script lang="ts">
	import {
		mdiPencilOutline,
		mdiShareVariantOutline,
		mdiToolboxOutline,
	} from '@mdi/js';
	import { Button, Page, f7 } from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import { m } from '../lib/paraglide/messages.js';

	const SCREENS = [
		{
			icon: mdiToolboxOutline,
			title: m.welcome_create_title,
			text: m.welcome_create_text,
		},
		{
			icon: mdiShareVariantOutline,
			title: m.welcome_share_title,
			text: m.welcome_share_text,
		},
		{
			icon: mdiPencilOutline,
			title: m.welcome_edit_title,
			text: m.welcome_edit_text,
		},
	];

	let screens = $state<HTMLElement>()!;
	let shown = $state(0);
	const isLast = $derived(shown === SCREENS.length - 1);

	function followSwipe() {
		shown = Math.round(screens.scrollLeft / screens.clientWidth);
	}

	function showNext() {
		screens.scrollTo({
			left: (shown + 1) * screens.clientWidth,
			behavior: 'smooth',
		});
	}
</script>

<!-- What the app is for, the first time it opens. Then it asks who the person
     is. -->
<Page name="welcome" pageContent={false} data-testid="welcome-page">
	<div class="welcome">
		<div class="screens" bind:this={screens} onscroll={followSwipe}>
			{#each SCREENS as { icon, title, text } (title)}
				<section>
					<div class="picture"><MdiIcon path={icon} size={88} /></div>
					<h1>{title()}</h1>
					<p>{text()}</p>
				</section>
			{/each}
		</div>

		<div class="dots" aria-hidden="true">
			{#each SCREENS as { title }, index (title)}
				<span class:shown={index === shown}></span>
			{/each}
		</div>

		<div class="next">
			{#if isLast}
				<Button
					fill
					round
					large
					onClick={() => f7.views.main.router.navigate('/identity/')}
					data-testid="welcome-start"
				>
					{m.welcome_start()}
				</Button>
			{:else}
				<Button fill round large onClick={showNext} data-testid="welcome-next">
					{m.welcome_next()}
				</Button>
			{/if}
		</div>
	</div>
</Page>

<style>
	.welcome {
		height: 100%;
		box-sizing: border-box;
		display: flex;
		flex-direction: column;
		padding-block: var(--f7-safe-area-top)
			calc(var(--f7-safe-area-bottom) + 24px);
	}

	.screens {
		flex: 1;
		min-height: 0;
		display: flex;
		overflow: auto hidden;
		scroll-snap-type: x mandatory;
		scrollbar-width: none;
	}

	.screens::-webkit-scrollbar {
		display: none;
	}

	section {
		flex: 0 0 100%;
		box-sizing: border-box;
		overflow-y: auto;
		scroll-snap-align: start;
		scroll-snap-stop: always;
		display: flex;
		flex-direction: column;
		align-items: center;
		padding: 24px 32px;
		text-align: center;
	}

	/* Not `justify-content`: with large text it puts the top out of reach. */
	section > :first-child {
		margin-top: auto;
	}

	section > :last-child {
		margin-bottom: auto;
	}

	.picture {
		flex-shrink: 0;
		display: grid;
		place-items: center;
		width: 168px;
		height: 168px;
		border-radius: 50%;
		background: rgb(from var(--f7-theme-color) r g b / 12%);
		color: var(--f7-theme-color);
	}

	h1 {
		max-width: 20ch;
		margin: 32px 0 0;
		font-size: 32px;
		line-height: 1.2;
	}

	p {
		max-width: 32ch;
		margin: 16px 0 0;
		font-size: 18px;
		line-height: 1.5;
	}

	.dots {
		display: flex;
		justify-content: center;
		gap: 8px;
		padding-block: 16px 24px;
	}

	.dots span {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: rgb(from var(--f7-theme-color) r g b / 25%);
	}

	.dots .shown {
		background: var(--f7-theme-color);
	}

	.next {
		width: 100%;
		max-width: 480px;
		box-sizing: border-box;
		margin-inline: auto;
		padding-inline: 24px;
	}
</style>
