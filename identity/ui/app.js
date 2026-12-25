import { allLogsForTopic, blobUrl, createOperation, createSpace, getLog, listTopics, manifest, me, storeBlob } from './__api.js';

const { name: toolName } = await manifest();
document.title = toolName;

const AVATAR_PIXELS = 512;

// Private, so that nobody but this person can read it: other tools get to
// know through functions/identity, once the person lets them.
let space = (await listTopics()).find(({ kind, topicType }) => kind === 'space' && topicType === 'identity')?.id;

async function savedIdentity() {
	const myId = await me();
	const logs = space ? await allLogsForTopic(space) : [];
	const log = logs.find(({ author, length }) => author === myId && length > 0);
	if (!log) return { name: '', avatar: null };
	const [{ payload, blobs }] = await getLog(space, log.logId, log.length - 1, log.length);
	return { name: payload.name, avatar: blobs[0] ?? null };
}

/** The middle of the picture, as large as an avatar needs. */
async function squareJpeg(file) {
	const picture = await createImageBitmap(file);
	const side = Math.min(picture.width, picture.height);
	const canvas = document.createElement('canvas');
	canvas.width = canvas.height = AVATAR_PIXELS;
	canvas
		.getContext('2d')
		.drawImage(picture, (picture.width - side) / 2, (picture.height - side) / 2, side, side, 0, 0, AVATAR_PIXELS, AVATAR_PIXELS);
	return new Promise((resolve, reject) =>
		canvas.toBlob(blob => (blob ? resolve(blob) : reject(new Error('no picture came out'))), 'image/jpeg', 0.85),
	);
}

const toast = text => app.toast.show({ text, closeTimeout: 2500 });

async function Identity(props, { $h, $el, $ref, $theme }) {
	const saved = $ref(await savedIdentity());
	const nameAtOpening = saved.value.name;
	// The app shows this first of all, and goes on once it is saved.
	const isFirstTime = nameAtOpening === '';
	const name = $ref(nameAtOpening);
	// The picture just chosen, not yet kept: `{ jpeg, url }`.
	const chosen = $ref(null);
	const avatar = $ref(saved.value.avatar);
	const saving = $ref(false);

	const canSave = () => {
		const { name: savedName, avatar: savedAvatar } = saved.value;
		const isChanged = name.value.trim() !== savedName || chosen.value || avatar.value !== savedAvatar;
		return name.value.trim() !== '' && isChanged && !saving.value;
	};

	const choose = async ({ target }) => {
		const [file] = target.files;
		if (!file) return;
		try {
			const jpeg = await squareJpeg(file);
			if (chosen.value) URL.revokeObjectURL(chosen.value.url);
			chosen.value = { jpeg, url: URL.createObjectURL(jpeg) };
		} catch (error) {
			console.warn(error);
			toast('No s’ha pogut obrir aquesta foto');
		}
		// Or choosing the same one again would not count as a change.
		target.value = '';
	};

	const removePhoto = () => {
		chosen.value = null;
		avatar.value = null;
	};

	const save = async () => {
		if (!canSave()) return;
		saving.value = true;
		try {
			space ??= await createSpace('identity');
			const kept = chosen.value ? await storeBlob(chosen.value.jpeg, 'image/jpeg', { topic: space }) : avatar.value;
			const identity = { name: name.value.trim(), avatar: kept };
			await createOperation(space, 'set-identity', { name: identity.name }, { blobs: kept ? [kept] : [] });
			saved.value = identity;
			avatar.value = kept;
			chosen.value = null;
			if (!isFirstTime) toast('Desat');
		} catch (error) {
			console.warn(error);
			toast('No s’ha pogut desar');
		}
		saving.value = false;
	};

	return () => {
		const picture = chosen.value?.url ?? (avatar.value && blobUrl(avatar.value));
		return $h`
		<div class="page" data-name="identity">
			<div class="navbar">
				<div class="navbar-bg"></div>
				<div class="navbar-inner"><div class="title">${isFirstTime ? 'Hola! Com et dius?' : toolName}</div></div>
			</div>
			<div class="page-content">
				<div class="photo">
					<button type="button" class="avatar" id="photo" aria-label=${picture ? 'Canvia la foto' : 'Afegeix una foto'} @click=${() => $el.value[0].querySelector('#photo-file').click()}>
						${picture
							? $h`<img key=${picture} src=${picture} alt="" />`
							: $theme.ios
								? $h`<i key="none" class="icon f7-icons">camera</i>`
								: $h`<i key="none" class="icon material-icons">photo_camera</i>`}
					</button>
					<input type="file" id="photo-file" accept="image/*" hidden @change=${choose} />
					${picture && $h`<a href="#" class="button button-round" id="remove-photo" @click.prevent=${removePhoto}>Treu la foto</a>`}
				</div>
				<form class="list list-strong-ios inset-ios" @submit.prevent=${save}>
					<ul>
						<li class="item-content item-input">
							<div class="item-inner">
								<div class="item-title item-label">Nom</div>
								<div class="item-input-wrap">
									<input type="text" id="name" maxlength="40" autocomplete="name" placeholder="El teu nom" value=${nameAtOpening} @input=${({ target }) => (name.value = target.value)} />
								</div>
							</div>
						</li>
					</ul>
				</form>
				<div class="block-footer">Una eina només ho sabrà si li dones permís.</div>
				<div class="block">
					<a href="#" class=${`button button-fill button-round button-large ${canSave() ? '' : 'disabled'}`} id="save" @click.prevent=${save}>${isFirstTime ? 'Continua' : 'Desa'}</a>
				</div>
			</div>
		</div>`;
	};
}

const app = new Framework7({
	el: '#app',
	// The look chosen in the app, which it puts in the tool's address.
	theme: new URLSearchParams(location.search).get('theme') ?? 'auto',
	darkMode: 'auto',
	colors: { primary: '#1f2869' },
	navbar: { snapPageScrollToTransparentNavbar: false },
	routes: [{ path: '/', component: Identity }],
});

app.once('pageInit', () => document.getElementById('loading')?.remove());
