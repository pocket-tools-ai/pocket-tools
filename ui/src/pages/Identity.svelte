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
		f7,
		theme,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import PageLoading from '../lib/PageLoading.svelte';
	import { aboveKeyboard } from '../lib/above-keyboard';
	import { middleSquareAsJpegUrl } from '../lib/avatar-photo';
	import { alertOnFailure, doneOrAlert } from '../lib/dialogs';
	import { messageOf } from '../lib/errors';
	import { m } from '../lib/paraglide/messages.js';
	import {
		NAME_MAX_LENGTH,
		identityQueries,
		saveIdentity,
	} from '../lib/queries/identity';

	const savedName = createQuery(() => identityQueries.name());
	const savedAvatarUrl = createQuery(() => identityQueries.avatarUrl());
	// Shown before the tabs, which App goes on to by itself. Later the photo
	// and the name change one by one in the settings.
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
		const isSaved = await doneOrAlert(m.identity_save_failed(), () =>
			saveIdentity({ name: name.trim(), chosenAvatarUrl }),
		);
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

	<div class="column">
		{#if savedName.isPending}
			<PageLoading />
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

			<div class="actions" use:aboveKeyboard>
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
			</div>
		{/if}
	</div>
</Page>

<style>
	.column {
		max-width: 480px;
		margin-inline: auto;
		min-height: 100%;
		display: flex;
		flex-direction: column;
		box-sizing: border-box;
		padding-bottom: var(--keyboard-safe-bottom, 0px);
	}

	.actions {
		margin-top: auto;
	}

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
		/* Or Framework7's touch ripple escapes the circle and spreads over the page. */
		position: relative;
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
