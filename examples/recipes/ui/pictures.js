import { blobUrl } from './__api.js';
import { theme } from './lib/screens.js';

const LONGEST_SIDE = 1280;

/** A photo from the camera is many times larger than any phone shows it. Rejects if it is no picture the device can read. */
export async function smallerPicture(file) {
	const photo = await createImageBitmap(file);
	const scale = Math.min(1, LONGEST_SIDE / Math.max(photo.width, photo.height));
	const canvas = document.createElement('canvas');
	canvas.width = Math.round(photo.width * scale);
	canvas.height = Math.round(photo.height * scale);
	const pen = canvas.getContext('2d');
	// A JPEG has no transparency, and would show it black.
	pen.fillStyle = '#fff';
	pen.fillRect(0, 0, canvas.width, canvas.height);
	pen.drawImage(photo, 0, 0, canvas.width, canvas.height);
	photo.close();
	return new Promise((resolve, reject) =>
		canvas.toBlob(blob => (blob ? resolve(blob) : reject(new Error('no JPEG'))), 'image/jpeg', 0.8),
	);
}

// One just chosen has no hash until the recipe is saved.
const addresses = new WeakMap();
function addressOf(picture) {
	if (typeof picture === 'string') return blobUrl(picture);
	if (!addresses.has(picture)) addresses.set(picture, URL.createObjectURL(picture));
	return addresses.get(picture);
}

// A picture arrives after the operation that names it. Hidden meanwhile, or the
// browser shows it as broken.
function loadAgainInAMoment(image, picture) {
	image.hidden = true;
	setTimeout(() => image.isConnected && (image.src = addressOf(picture)), 2000);
}

/** A recipe's picture, by its hash or the one just chosen, over an icon, which shows until there is one. */
export const pictureOf = ($h, picture) => $h`
	<div class="picture display-flex align-items-center justify-content-center">
		${theme === 'ios' ? $h`<i class="icon f7-icons">photo</i>` : $h`<i class="icon material-icons">restaurant</i>`}
		${picture && $h`<img key=${addressOf(picture)} src=${addressOf(picture)} alt="" @load=${({ target }) => (target.hidden = false)} @error=${({ target }) => loadAgainInAMoment(target, picture)} />`}
	</div>`;
