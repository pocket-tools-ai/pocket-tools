<script lang="ts">
	import { mdiCameraOutline } from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import {
		Block,
		BlockTitle,
		Button,
		List,
		ListInput,
		ListItem,
		Navbar,
		Page,
		Toggle,
		f7,
		theme,
	} from 'framework7-svelte';

	import MdiIcon from '../lib/MdiIcon.svelte';
	import { alertOnFailure } from '../lib/dialogs';
	import { m } from '../lib/paraglide/messages.js';
	import { queryClient } from '../lib/queries/client';
	import {
		identityPermissionsQuery,
		identityQuery,
		saveIdentity,
		saveIdentityPermission,
	} from '../lib/queries/identity';
	import { toolQueries } from '../lib/queries/tools';

	const AVATAR_PIXELS = 512;
	// As the identity tool's rules have it.
	const NAME_MAX_LENGTH = 40;

	const saved = queryClient.getQueryData(identityQuery().queryKey);
	// Then the app shows this before the launcher, and goes on by itself.
	const isFirstTime = saved?.name === '';

	let name = $state(saved?.name ?? '');
	let avatarUrl = $state(saved?.avatarUrl);
	let saving = $state(false);
	let photoInput: HTMLInputElement;

	const isChanged = $derived(
		name.trim() !== saved?.name || avatarUrl !== saved?.avatarUrl,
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
		if (url) avatarUrl = url;
		// Or choosing the same one again would not count as a change.
		photoInput.value = '';
	}

	const installed = createQuery(() => toolQueries.installed());
	const permissions = createQuery(() => identityPermissionsQuery());
	const toolsThatAsked = $derived(
		(permissions.data ?? []).map(({ toolId, permission }) => ({
			toolId,
			maySeeIt: permission === 'granted',
			tool: installed.data?.find(({ id }) => id === toolId),
		})),
	);
	/** The switches are drawn again when what one was moved to was not
	 * saved. */
	let timesNotSaved = $state(0);

	async function letToolSeeIt(toolId: string, maySeeIt: boolean) {
		const isSaved = await alertOnFailure(m.identity_save_failed(), async () => {
			await saveIdentityPermission(toolId, maySeeIt ? 'granted' : 'denied');
			return true;
		});
		if (!isSaved) timesNotSaved += 1;
	}

	async function save() {
		if (!canSave) return;
		saving = true;
		const isSaved = await alertOnFailure(m.identity_save_failed(), async () => {
			await saveIdentity({ name: name.trim(), avatarUrl });
			return true;
		});
		saving = false;
		if (isSaved && !isFirstTime) f7.views.main.router.back();
	}
</script>

<Page name="identity" data-testid="identity-page">
	<Navbar
		title={m.identity_title()}
		backLink={!isFirstTime}
		transparent={!theme.ios}
	/>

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
			<Button round onClick={() => (avatarUrl = undefined)}>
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
				(name = (event.target as HTMLInputElement).value)}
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

	{#if toolsThatAsked.length > 0}
		<BlockTitle>{m.identity_seen_by()}</BlockTitle>
		{#key timesNotSaved}
			<List insetIos strongIos dividersIos>
				{#each toolsThatAsked as { toolId, maySeeIt, tool } (toolId)}
					<ListItem title={tool?.name} data-testid="identity-seen-by">
						{#snippet media()}
							{#if tool?.iconUrl}<img
									class="tool-icon"
									src={tool.iconUrl}
									alt=""
								/>{/if}
						{/snippet}
						{#snippet after()}
							<Toggle
								checked={maySeeIt}
								onToggleChange={now => {
									if (now !== maySeeIt) letToolSeeIt(toolId, now);
								}}
							/>
						{/snippet}
					</ListItem>
				{/each}
			</List>
		{/key}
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

	.tool-icon {
		width: 28px;
		height: 28px;
		border-radius: 7px;
	}

	.avatar img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}
</style>
