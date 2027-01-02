/* global Framework7 */
import { blobUrl } from './__api.js';
import { shownMoment } from './days.js';
import { myId, nameOf } from './lib/profiles.js';
import { confirmDestructive, theme, write } from './lib/screens.js';
import { loadAgainInAMoment } from './pictures.js';

const icon = (ios, md) => (theme === 'ios' ? `<i class="icon f7-icons">${ios}</i>` : `<i class="icon material-icons">${md}</i>`);

const navbar = () => `
	<div class="navbar">
		<div class="navbar-bg"></div>
		<div class="navbar-inner">
			<div class="left"><a href="#" class="link icon-only popup-close" data-popup=".photo-browser-popup" id="close-photo" aria-label="Tanca">${icon('xmark', 'arrow_back')}</a></div>
			<div class="title"><span id="photo-author"></span><span class="subtitle" id="photo-moment"></span></div>
			<div class="right"><a href="#" class="link icon-only" id="remove-photo" aria-label="Esborra">${icon('trash', 'delete')}</a></div>
		</div>
	</div>`;

let isOpen = false;

/** Framework7's photo browser on the photos of an album, over whatever page is open. */
export function openPhoto(topicId, photos, position, people) {
	// Tapped twice, it is one.
	if (isOpen) return;
	isOpen = true;
	const viewer = Framework7.instance.photoBrowser.create({
		photos: photos.map(({ photo }) => ({ url: blobUrl(photo) })),
		toolbar: false,
		renderNavbar: navbar,
		on: { open: prepare, slideChange: sayWhose },
	});
	const shown = () => photos[viewer.activeIndex];

	function sayWhose() {
		const { author, taken } = shown();
		const part = name => viewer.el.querySelector(name);
		part('#photo-author').textContent = author === myId ? 'Tu' : nameOf(people, author);
		part('#photo-moment').textContent = shownMoment(taken);
		// It keeps its place, or an iPhone's title would not be in the middle.
		part('.right').style.visibility = author === myId ? '' : 'hidden';
		Framework7.instance.navbar.size(part('.navbar'));
	}

	function prepare() {
		viewer.el.addEventListener('error', ({ target }) => loadAgainInAMoment(target, photos[target.closest('.swiper-slide').dataset.swiperSlideIndex].photo), true);
		viewer.el.addEventListener('load', ({ target }) => (target.style.visibility = ''), true);
		viewer.el.querySelector('#remove-photo').addEventListener('click', askToRemove);
		sayWhose();
	}

	function askToRemove(event) {
		event.preventDefault();
		const { hash } = shown();
		confirmDestructive({
			title: 'Esborrar la foto?',
			text: 'Ningú de l’àlbum la podrà tornar a veure.',
			action: 'Esborra',
			onConfirm: async () => {
				if (await write('remove-photo', { album: topicId, photo: hash })) viewer.close();
			},
		});
	}

	viewer.on('closed', () => {
		isOpen = false;
		viewer.destroy();
	});
	viewer.open(position);
}
