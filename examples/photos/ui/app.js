import { manifest, readOnly } from './__api.js';
import { AlbumPage } from './album-page.js';
import { joinThoseInvitedTo, redrawWithAlbums, shownAlbums } from './albums.js';
import { emptyScreen, firstNavbarClass, startApp } from './lib/screens.js';
import { PeoplePage } from './people-page.js';
import { AddPeople, NewAlbum } from './people-popup.js';
import { letOthersAddMe } from './people.js';
import { thumbnailOf } from './pictures.js';

const { name } = await manifest();
document.title = name;

function Albums(props, context) {
	const { $h, $theme } = context;
	redrawWithAlbums(context);

	const howMany = ({ length }) => (length === 0 ? 'Cap foto' : length === 1 ? '1 foto' : `${length} fotos`);

	const albumTile = ({ album, name: albumName, photos }) => $h`
		<a href=${`/album/${encodeURIComponent(album)}/`} class="album" key=${album}>
			${thumbnailOf($h, photos[0]?.thumbnail)}
			<div class="album-name margin-top-half">${albumName}</div>
			<div class="secondary-text">${howMany(photos)}</div>
		</a>`;

	const noAlbums = readOnly
		? 'Els àlbums són privats: només els veuen, amb l’app, les persones que hi són.'
		: 'Encara no tens cap àlbum. Toca + i comparteix fotos amb qui vulguis.';

	return () => $h`
		<div class="page" data-name="albums">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="/new/" class="link icon-only" id="add-button" aria-label="Àlbum nou"><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="/new/" id="add-button" aria-label="Àlbum nou"><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				${shownAlbums().length > 0
					? $h`<div class="block"><div class="grid grid-cols-2 grid-gap" id="albums">${shownAlbums().map(albumTile)}</div></div>`
					: emptyScreen($h, { id: 'empty', iosIcon: 'photo_on_rectangle', mdIcon: 'photo_library', text: noAlbums })}
			</div>
		</div>`;
}

startApp({
	colors: { primary: '#c2255c' },
	routes: [
		{ path: '/', component: Albums },
		{ path: '/new/', popup: { component: NewAlbum } },
		{ path: '/album/:topicId/', component: AlbumPage },
		{ path: '/album/:topicId/people/', component: PeoplePage },
		{ path: '/album/:topicId/people/add/', popup: { component: AddPeople } },
	],
});

if (!readOnly) {
	joinThoseInvitedTo();
	// On opening, since only who has said who they are can be added.
	letOthersAddMe();
}
