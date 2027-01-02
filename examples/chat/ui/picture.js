import { toast } from './lib/screens.js';

const SIDE = 320;

// Rejects if the file is no picture this device can read.
async function squareJpegOf(file) {
	const picture = await createImageBitmap(file);
	const side = Math.min(picture.width, picture.height);
	const canvas = Object.assign(document.createElement('canvas'), { width: SIDE, height: SIDE });
	const pen = canvas.getContext('2d');
	// A JPEG has no transparency, and would show it black.
	pen.fillStyle = '#fff';
	pen.fillRect(0, 0, SIDE, SIDE);
	pen.drawImage(picture, (picture.width - side) / 2, (picture.height - side) / 2, side, side, 0, 0, SIDE, SIDE);
	picture.close();
	return new Promise(resolve => canvas.toBlob(resolve, 'image/jpeg', 0.85));
}

const addressOf = blob =>
	new Promise(resolve => {
		const reader = new FileReader();
		reader.onload = () => resolve(reader.result);
		reader.readAsDataURL(blob);
	});

/** The picture chosen in a file input, `{ blob, url }`, or nothing if none was, or it cannot be read, which it says. */
export async function choosePicture(input) {
	const [file] = input.files;
	// Choosing the same one again is a change too.
	input.value = '';
	if (!file) return null;
	try {
		const blob = await squareJpegOf(file);
		return { blob, url: await addressOf(blob) };
	} catch (error) {
		console.warn(error);
		toast('No s’ha pogut obrir aquesta imatge');
		return null;
	}
}
