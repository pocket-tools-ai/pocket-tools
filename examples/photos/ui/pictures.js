import { blobUrl } from './__api.js';
import { theme } from './lib/screens.js';

const LONGEST_SIDE = 1600;
const THUMBNAIL_SIDE = 400;

function jpegOf(picture, { left, top, width, height }, { width: shownWidth, height: shownHeight }, quality) {
	const canvas = Object.assign(document.createElement('canvas'), { width: shownWidth, height: shownHeight });
	const pen = canvas.getContext('2d');
	pen.imageSmoothingQuality = 'high';
	// A JPEG has no transparency, and would show it black.
	pen.fillStyle = '#fff';
	pen.fillRect(0, 0, shownWidth, shownHeight);
	pen.drawImage(picture, left, top, width, height, 0, 0, shownWidth, shownHeight);
	return new Promise((resolve, reject) =>
		canvas.toBlob(blob => (blob ? resolve(blob) : reject(new Error('no JPEG'))), 'image/jpeg', quality),
	);
}

/** A photo from the camera is many times larger than any phone shows it. */
export function smallerJpegOf(picture) {
	const { width, height } = picture;
	const scale = Math.min(1, LONGEST_SIDE / Math.max(width, height));
	const shown = { width: Math.max(1, Math.round(width * scale)), height: Math.max(1, Math.round(height * scale)) };
	return jpegOf(picture, { left: 0, top: 0, width, height }, shown, 0.82);
}

/** The middle of it, square, as the grids show it. */
export function thumbnailJpegOf(picture) {
	const { width, height } = picture;
	const side = Math.min(width, height);
	const shownSide = Math.min(side, THUMBNAIL_SIDE);
	return jpegOf(picture, { left: (width - side) / 2, top: (height - side) / 2, width: side, height: side }, { width: shownSide, height: shownSide }, 0.72);
}

// A picture arrives after the operation that names it. Not seen meanwhile, or
// the browser may show it as broken.
export function loadAgainInAMoment(image, hash) {
	image.style.visibility = 'hidden';
	setTimeout(() => image.isConnected && (image.src = blobUrl(hash)), 2000);
}

const showLoaded = ({ target }) => (target.style.visibility = '');

/** A photo's thumbnail over an icon, which shows until it is here, and if there is none. */
export const thumbnailOf = ($h, hash) => $h`
	<div class="thumbnail display-flex align-items-center justify-content-center">
		${theme === 'ios' ? $h`<i class="icon f7-icons">photo</i>` : $h`<i class="icon material-icons">photo</i>`}
		${hash && $h`<img key=${hash} src=${blobUrl(hash)} alt="" loading="lazy" @load=${showLoaded} @error=${({ target }) => loadAgainInAMoment(target, hash)} />`}
	</div>`;
