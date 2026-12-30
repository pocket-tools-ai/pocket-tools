<script lang="ts">
	import {
		mdiAccountPlusOutline,
		mdiPencilOutline,
		mdiToolboxOutline,
	} from '@mdi/js';
	import { Button, Page, f7 } from 'framework7-svelte';

	import logo from '../../../src-tauri/app-icon.svg';
	import MdiIcon from '../lib/MdiIcon.svelte';
	import { m } from '../lib/paraglide/messages.js';

	const WHAT_IT_DOES = [
		{
			icon: mdiToolboxOutline,
			title: m.welcome_create_title,
			text: m.welcome_create_text,
		},
		{
			icon: mdiAccountPlusOutline,
			title: m.welcome_invite_title,
			text: m.welcome_invite_text,
		},
		{
			icon: mdiPencilOutline,
			title: m.welcome_edit_title,
			text: m.welcome_edit_text,
		},
	];

	const SCREEN_COUNT = 1 + WHAT_IT_DOES.length;

	let screens = $state<HTMLElement>()!;
	let shown = $state(0);
	const isLast = $derived(shown === SCREEN_COUNT - 1);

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

<!-- The first time the app opens: what it is, and what it does. Then it asks who
     the person is. -->
<Page name="welcome" pageContent={false} data-testid="welcome-page">
	<div class="welcome">
		<div class="screens" bind:this={screens} onscroll={followSwipe}>
			<section data-testid="welcome-presentation">
				<img class="logo" src={logo} alt="" />
				<h1 class="name">{m.app_name()}</h1>
				<!-- As the website says it. -->
				<p class="tagline">{m.welcome_tagline()}</p>
			</section>
			{#each WHAT_IT_DOES as { icon, title, text } (title)}
				<section>
					<div class="picture"><MdiIcon path={icon} size={88} /></div>
					<h1>{title()}</h1>
					<p>{text()}</p>
				</section>
			{/each}
		</div>

		<div class="dots" aria-hidden="true">
			{#each { length: SCREEN_COUNT }, index}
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
		background: color-mix(in srgb, var(--f7-text-color) 10%, transparent);
		color: var(--f7-text-color);
	}

	h1,
	p {
		text-wrap: balance;
	}

	.logo {
		flex-shrink: 0;
		width: 144px;
		height: 144px;
		border-radius: 32px;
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

	.name {
		font-size: 38px;
	}

	.tagline {
		font-size: 22px;
		line-height: 1.35;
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
		background: color-mix(in srgb, var(--f7-text-color) 25%, transparent);
	}

	.dots .shown {
		background: var(--f7-text-color);
	}

	.next {
		width: 100%;
		max-width: 480px;
		box-sizing: border-box;
		margin-inline: auto;
		padding-inline: 24px;
	}
</style>
