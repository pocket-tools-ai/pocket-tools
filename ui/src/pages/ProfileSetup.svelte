<script lang="ts">
	import { Block, Button, List, ListInput, Page } from 'framework7-svelte';

	import { backend } from '../lib/backend';
	import { onInputValue } from '../lib/input';
	import { m } from '../lib/paraglide/messages.js';

	let {
		f7router,
	}: { f7router: { navigate: (url: string, options?: object) => void } } =
		$props();

	let name = $state('');
	let avatarBlobHash = $state<string | undefined>(undefined);
	let photoInput: HTMLInputElement;

	async function storePhoto() {
		const photo = photoInput.files?.[0];
		if (photo === undefined) return;
		avatarBlobHash = await backend.putBlob(
			new Uint8Array(await photo.arrayBuffer()),
		);
	}

	async function saveProfile() {
		await backend.saveProfile({ name: name.trim(), avatarBlobHash });
		f7router.navigate('/', { clearPreviousHistory: true });
	}
</script>

<Page name="profile" data-testid="profile-page">
	<Block class="intro">
		<h1>{m.profile_title()}</h1>
		<p>{m.profile_intro()}</p>
	</Block>

	<div class="photo">
		<button
			type="button"
			class="avatar"
			data-testid="profile-photo"
			onclick={() => photoInput.click()}
			aria-label={avatarBlobHash === undefined
				? m.profile_photo_add()
				: m.profile_photo_change()}
		>
			{#if avatarBlobHash !== undefined}
				<img src={backend.blobUrl(avatarBlobHash)} alt="" />
			{:else}
				<span>{name.trim().charAt(0).toUpperCase() || '+'}</span>
			{/if}
		</button>
		<input
			bind:this={photoInput}
			type="file"
			accept="image/*"
			hidden
			onchange={storePhoto}
		/>
	</div>

	<List strongIos insetIos>
		<ListInput
			label={m.profile_name_label()}
			type="text"
			placeholder={m.profile_name_placeholder()}
			value={name}
			oninput={onInputValue(value => (name = value))}
			inputId="profile-name"
		/>
	</List>

	<Block>
		<Button
			large
			fill
			disabled={name.trim().length === 0}
			onclick={saveProfile}
			data-testid="profile-continue"
		>
			{m.profile_continue()}
		</Button>
	</Block>
</Page>

<style>
	:global(.intro) {
		text-align: center;
	}

	.photo {
		display: flex;
		justify-content: center;
	}

	.avatar {
		width: 112px;
		height: 112px;
		border-radius: 50%;
		border: 0;
		padding: 0;
		overflow: hidden;
		background: var(--f7-theme-color);
		color: #fff;
		font-size: 44px;
	}

	.avatar img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
</style>
