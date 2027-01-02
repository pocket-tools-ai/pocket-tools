import { albumOf, redrawWithAlbums } from './albums.js';
import { dayOf, shownDay, shownMoment } from './days.js';
import { editableName } from './editable-name.js';
import { myId, nameOf } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { detailNavbarClass, emptyScreen, write } from './lib/screens.js';
import { openPhoto } from './photo-viewer.js';
import { thumbnailOf } from './pictures.js';
import { addPhotos, uploadTo } from './uploads.js';

/** The photos of each day, the newest first, as they come. */
function byDay(photos) {
	const days = new Set(photos.map(({ taken }) => dayOf(taken)));
	return [...days].map(day => photos.filter(({ taken }) => dayOf(taken) === day));
}

export async function AlbumPage(props, context) {
	const { $h, $el, $theme } = context;
	const topicId = decodeURIComponent(props.topicId);
	const people = await follow(context, 'people');
	redrawWithAlbums(context);

	const { rememberTyped, saveTyped, saveOnEnter } = editableName(context, {
		field: '#album-name',
		nameNow: () => albumOf(topicId)?.name,
		saveName: name => write('rename-album', { album: topicId, name }),
	});

	const choosePhotos = () => $el.value[0].querySelector('#photos-input').click();
	const takePhoto = () => $el.value[0].querySelector('#camera-input').click();
	const addChosen = ({ target }) => {
		const files = [...target.files];
		// Choosing the same ones again is a change too.
		target.value = '';
		addPhotos(topicId, files);
	};

	const whoseAndWhen = ({ author, taken }) => `${author === myId ? 'Tu' : nameOf(people.value, author)}, ${shownMoment(taken)}`;

	const photoTile = (photo, photos) => $h`
		<a href="#" class="photo" key=${photo.hash} aria-label=${whoseAndWhen(photo)} @click.prevent=${() => openPhoto(topicId, photos, photos.indexOf(photo), people.value)}>
			${thumbnailOf($h, photo.thumbnail)}
		</a>`;

	const progress = ({ files, done }) => $h`
		<div class="block" id="uploading" key="uploading" role="status">
			<div class="display-flex justify-content-space-between margin-bottom-half">
				<span>S’estan afegint les fotos</span>
				<span>${done + 1} de ${files.length}</span>
			</div>
			<div class="progressbar"><span style=${{ transform: `translate3d(${(100 * done) / files.length - 100}%, 0, 0)` }}></span></div>
			<div class="margin-top-half secondary-text">Mantén l’eina oberta fins que acabi.</div>
		</div>`;

	// An iPhone asks by itself whether to take a photo or choose some; Android has to be told.
	const addWithFab = () => $h`
		<div class="fab-backdrop" key="fab-backdrop"></div>
		<div class="fab fab-right-bottom" key="fab">
			<a href="#" id="add-photos" aria-label="Afegeix fotos"><i class="icon material-icons">add</i><i class="icon material-icons">close</i></a>
			<div class="fab-buttons fab-buttons-top">
				<a href="#" class="fab-label-button fab-close" id="choose-photos" @click.prevent=${choosePhotos}><i class="icon material-icons">photo_library</i><span class="fab-label">Tria fotos</span></a>
				<a href="#" class="fab-label-button fab-close" id="take-photo" @click.prevent=${takePhoto}><i class="icon material-icons">photo_camera</i><span class="fab-label">Fes una foto</span></a>
			</div>
		</div>`;

	const contents = album => $h`
		<div class="block-title block-title-large detail-title input" key="name">
			<textarea class="resizable" id="album-name" rows="1" maxlength="60" enterkeyhint="done" aria-label="Nom de l’àlbum"
				@input=${rememberTyped} @keydown=${saveOnEnter} @blur=${saveTyped}></textarea>
		</div>
		${uploadTo(topicId) && progress(uploadTo(topicId))}
		${byDay(album.photos).map(
			photos => $h`
				<div key=${dayOf(photos[0].taken)}>
					<div class="block-title">${shownDay(photos[0].taken)}</div>
					<div class="grid grid-cols-3 grid-gap photos">${photos.map(photo => photoTile(photo, album.photos))}</div>
				</div>`,
		)}
		${album.photos.length === 0 &&
		!uploadTo(topicId) &&
		emptyScreen($h, { id: 'no-photos', iosIcon: 'photo_on_rectangle', mdIcon: 'add_photo_alternate', text: 'Encara no hi ha cap foto. Toca + per afegir les primeres.' })}`;

	return () => {
		const album = albumOf(topicId);
		return $h`
		<div class="page" data-name="album">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${album?.name}</div>
					${album &&
					$h`<div class="right">
						<a href=${`/album/${encodeURIComponent(topicId)}/people/`} class="link icon-only" id="open-people" aria-label="Qui hi és">
							${$theme.ios ? $h`<i class="icon f7-icons">person_2</i>` : $h`<i class="icon material-icons">group</i>`}
						</a>
						${$theme.ios && $h`<a href="#" class="link icon-only" id="add-photos" aria-label="Afegeix fotos" @click.prevent=${choosePhotos}><i class="icon f7-icons">plus</i></a>`}
					</div>`}
				</div>
			</div>
			${album && $theme.md && addWithFab()}
			<div class="page-content">
				<input type="file" id="photos-input" accept="image/*" multiple hidden @change=${addChosen} />
				<input type="file" id="camera-input" accept="image/*" capture="environment" hidden @change=${addChosen} />
				${album ? contents(album) : emptyScreen($h, { id: 'not-in', iosIcon: 'lock', mdIcon: 'lock_outline', text: 'No ets en aquest àlbum. Només el veuen les persones que hi són.' })}
			</div>
		</div>`;
	};
}
