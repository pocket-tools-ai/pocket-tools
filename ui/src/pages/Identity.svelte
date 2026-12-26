<script lang="ts">
	import { mdiCameraOutline } from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Block,
		Button,
		List,
		ListInput,
		Navbar,
		Page,
		Preloader,
		f7,
		theme,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import { alertOnFailure } from '../lib/dialogs';
	import { messageOf } from '../lib/errors';
	import { m } from '../lib/paraglide/messages.js';
	import {
		identityAvatarUrlQuery,
		identityNameQuery,
		saveIdentity,
	} from '../lib/queries/identity';

	const AVATAR_PIXELS = 512;
	// As the identity tool's rules have it.
	const NAME_MAX_LENGTH = 40;

	const savedName = createQuery(() => identityNameQuery());
	const savedAvatarUrl = createQuery(() => identityAvatarUrlQuery());
	// Then the app shows this before the launcher, and goes on by itself.
	const isFirstTime = savedName.data === '';

	let typedName = $state<string>();
	/** Null once they take it away. */
	let chosenAvatarUrl = $state<string | null>();
	const name = $derived(typedName ?? savedName.data ?? '');
	const avatarUrl = $derived(
		chosenAvatarUrl === undefined ? savedAvatarUrl.data : chosenAvatarUrl,
	);
	let saving = $state(false);
	let photoInput = $state<HTMLInputElement>()!;

	const isChanged = $derived(
		name.trim() !== savedName.data || chosenAvatarUrl !== undefined,
	);
	const canSave = $derived(name.trim() !== '' && isChanged && !saving);

	async function middleSquareAsJpegUrl(photo: File) {
		const picture = await createImageBitmap(photo);
		const side = Math.min(picture.width, picture.height);
		const left = (picture.width - side) / 2;
		const top = (picture.height - side) / 2;
		const canvas = document.createElement('canvas');
		canvas.width = canvas.height = AVATAR_PIXELS;
		canvas
			.getContext('2d')!
			.drawImage(
				picture,
				left,
				top,
				side,
				side,
				0,
				0,
				AVATAR_PIXELS,
				AVATAR_PIXELS,
			);
		return canvas.toDataURL('image/jpeg', 0.85);
	}

	async function choosePhoto() {
		const photo = photoInput.files?.[0];
		if (!photo) return;
		const url = await alertOnFailure(m.identity_photo_failed(), () =>
			middleSquareAsJpegUrl(photo),
		);
		if (url) chosenAvatarUrl = url;
		// Or choosing the same one again would not count as a change.
		photoInput.value = '';
	}

	async function save() {
		if (!canSave) return;
		saving = true;
		const isSaved = await alertOnFailure(m.identity_save_failed(), async () => {
			await saveIdentity({ name: name.trim(), chosenAvatarUrl });
			return true;
		});
		saving = false;
		const { router } = f7.views.main;
		// They may have left while it was being saved.
		const isStillHere = router.currentRoute.path === '/identity/';
		if (isSaved && !isFirstTime && isStillHere) router.back();
	}
</script>

<Page name="identity" data-testid="identity-page">
	<Navbar
		title={m.identity_title()}
		backLink={!isFirstTime}
		transparent={!theme.ios}
	/>

	{#if savedName.isPending}
		<Block class="text-align-center"><Preloader /></Block>
	{:else if savedName.isError}
		<Block data-testid="identity-read-failed">
			<p>{m.identity_read_failed({ why: messageOf(savedName.error) })}</p>
			<Button round large onClick={() => savedName.refetch()}>
				{m.account_try_again()}
			</Button>
		</Block>
	{:else}
		<Block class="photo">
			<button
				type="button"
				class="avatar"
				aria-label={avatarUrl
					? m.identity_photo_change()
					: m.identity_photo_add()}
				onclick={() => photoInput.click()}
			>
				{#if avatarUrl}
					<img src={avatarUrl} alt="" data-testid="identity-avatar" />
				{:else}
					<MdiIcon path={mdiCameraOutline} size={48} />
				{/if}
			</button>
			<input
				bind:this={photoInput}
				type="file"
				accept="image/*"
				hidden
				data-testid="identity-photo-file"
				onchange={choosePhoto}
			/>
			{#if avatarUrl}
				<Button round onClick={() => (chosenAvatarUrl = null)}>
					{m.identity_photo_remove()}
				</Button>
			{/if}
		</Block>

		<List
			form
			strongIos
			insetIos
			onSubmit={(event: SubmitEvent) => {
				event.preventDefault();
				save();
			}}
		>
			<ListInput
				type="text"
				name="name"
				label={m.identity_name()}
				placeholder={m.identity_name_placeholder()}
				autocomplete="name"
				maxlength={NAME_MAX_LENGTH}
				value={name}
				onInput={(event: Event) =>
					(typedName = (event.target as HTMLInputElement).value)}
			/>
		</List>

		<Block>
			<Button
				fill
				round
				large
				disabled={!canSave}
				onClick={save}
				data-testid="identity-save"
			>
				{isFirstTime ? m.identity_continue() : m.identity_save()}
			</Button>
		</Block>
	{/if}
</Page>

<style>
	:global(.photo) {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 8px;
	}

	.avatar {
		width: 128px;
		height: 128px;
		border: 0;
		border-radius: 50%;
		padding: 0;
		overflow: hidden;
		display: grid;
		place-items: center;
		background: rgb(from var(--f7-theme-color) r g b / 14%);
		color: var(--f7-theme-color);
	}

	.avatar img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
</style>
