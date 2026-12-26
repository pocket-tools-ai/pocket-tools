<script lang="ts">
	import {
		mdiAccountOutline,
		mdiChartDonut,
		mdiHelpCircleOutline,
		mdiShieldCheckOutline,
	} from '@mdi/js';
	import { createQuery } from '@tanstack/svelte-query';
	import { List, ListItem, f7 } from 'framework7-svelte';

	import MdiIcon from '../../lib/MdiIcon.svelte';
	import { middleSquareAsJpegUrl } from '../../lib/avatar-photo';
	import { commands } from '../../lib/bindings';
	import { alertOnFailure } from '../../lib/dialogs';
	import { m } from '../../lib/paraglide/messages.js';
	import { identityQueries, saveIdentity } from '../../lib/queries/identity';

	const identityName = createQuery(() => identityQueries.name());
	const avatarUrl = createQuery(() => identityQueries.avatarUrl());
	const name = $derived(identityName.data ?? '');
	let photoInput = $state<HTMLInputElement>()!;

	// Saved as soon as it is chosen, as Android saves a setting.
	function savePhoto(chosenAvatarUrl: string | null) {
		return alertOnFailure(m.identity_save_failed(), () =>
			saveIdentity({ name, chosenAvatarUrl }),
		);
	}

	function offerPhotoChoices() {
		if (!avatarUrl.data) return photoInput.click();
		f7.actions
			.create({
				on: { closed: sheet => sheet.destroy() },
				buttons: [
					[
						{
							text: m.identity_photo_change(),
							onClick: () => photoInput.click(),
						},
						{
							text: m.identity_photo_remove(),
							color: 'red',
							onClick: () => savePhoto(null),
						},
					],
					[{ text: m.cancel() }],
				],
			})
			.open();
	}

	async function choosePhoto() {
		const photo = photoInput.files?.[0];
		// Or choosing the same one again would not count as a change.
		photoInput.value = '';
		if (!photo) return;
		const url = await alertOnFailure(m.identity_photo_failed(), () =>
			middleSquareAsJpegUrl(photo),
		);
		if (url) await savePhoto(url);
	}

	// Help is only where to send feedback, which goes where error reports
	// do: a build without a place for them has nothing to offer there.
	let hasHelp = $state(false);
	commands.canSendErrorReports().then(can => (hasHelp = can));
</script>

<!-- Who the person is heads the settings, as in WhatsApp: the photo changes when
     tapped, and the name opens its own page. -->
<div class="profile">
	<button
		type="button"
		class="avatar"
		aria-label={avatarUrl.data
			? m.identity_photo_change()
			: m.identity_photo_add()}
		onclick={offerPhotoChoices}
		data-testid="profile-photo"
	>
		{#if avatarUrl.data}
			<img src={avatarUrl.data} alt="" data-testid="avatar" />
		{:else}
			<MdiIcon path={mdiAccountOutline} size={64} />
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
	<button
		type="button"
		class="name"
		aria-label={m.identity_name()}
		onclick={() => f7.views.main.router.navigate('/profile/name/')}
		data-testid="profile-name"
	>
		{name}
	</button>
</div>

<List insetIos strongIos>
	<ListItem
		link="/permissions/"
		title={m.bridged_calls_title()}
		footer={m.permissions_summary()}
		data-testid="settings-permissions"
	>
		{#snippet media()}<MdiIcon path={mdiShieldCheckOutline} />{/snippet}
	</ListItem>
	<ListItem
		link="/usage/"
		title={m.usage_title()}
		footer={m.usage_summary()}
		data-testid="settings-usage"
	>
		{#snippet media()}<MdiIcon path={mdiChartDonut} />{/snippet}
	</ListItem>
	{#if hasHelp}
		<ListItem
			link="/help/"
			title={m.help_title()}
			footer={m.feedback_title()}
			data-testid="settings-help"
		>
			{#snippet media()}<MdiIcon path={mdiHelpCircleOutline} />{/snippet}
		</ListItem>
	{/if}
</List>

<style>
	.profile {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 16px;
		padding: 24px var(--f7-block-padding-horizontal) 8px;
	}

	.avatar {
		width: 128px;
		height: 128px;
		border: 0;
		padding: 0;
		/* Or Framework7's touch ripple escapes the circle. */
		position: relative;
		border-radius: 50%;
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

	.name {
		border: 0;
		/* Or Framework7's touch ripple spreads over the page. */
		position: relative;
		overflow: hidden;
		padding: 4px 12px;
		border-radius: 8px;
		background: none;
		color: inherit;
		font-family: inherit;
		font-size: 28px;
		text-align: center;
		overflow-wrap: anywhere;
	}
</style>
