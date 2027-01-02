/* global Framework7 */
// Photos on their way to an album, one at a time, whatever page is open.
import { mutate } from './__api.js';
import { redrawAlbums } from './albums.js';
import { takenAt } from './days.js';
import { toast } from './lib/screens.js';
import { smallerJpegOf, thumbnailJpegOf } from './pictures.js';

const uploadsByAlbum = new Map();

/** `{ files, done }`, `done` being how many are finished, or nothing if none is on its way. */
export const uploadTo = topicId => uploadsByAlbum.get(topicId);

async function addPhoto(topicId, file) {
	let picture;
	try {
		picture = await createImageBitmap(file);
	} catch (error) {
		console.warn(error);
		return 'unreadable';
	}
	try {
		const photo = await smallerJpegOf(picture);
		const thumbnail = await thumbnailJpegOf(picture);
		await mutate('add-photo', { album: topicId, taken: await takenAt(file), photo, thumbnail });
		return 'added';
	} catch (error) {
		console.warn(error);
		return 'failed';
	} finally {
		picture.close();
	}
}

export async function addPhotos(topicId, files) {
	if (files.length === 0) return;
	const current = uploadsByAlbum.get(topicId);
	if (current) {
		current.files.push(...files);
		return redrawAlbums();
	}
	const upload = { files: [...files], done: 0 };
	uploadsByAlbum.set(topicId, upload);
	const filesThat = { added: [], failed: [], unreadable: [] };
	for (; upload.done < upload.files.length; upload.done++) {
		redrawAlbums();
		const file = upload.files[upload.done];
		filesThat[await addPhoto(topicId, file)].push(file);
	}
	uploadsByAlbum.delete(topicId);
	redrawAlbums();
	if (filesThat.unreadable.length > 0) sayTheyCannotBeRead(filesThat.unreadable.length);
	if (filesThat.failed.length > 0) offerToTryAgain(topicId, filesThat.failed);
}

const sayTheyCannotBeRead = count => toast(count === 1 ? 'Una de les fotos no s’ha pogut obrir' : `${count} de les fotos no s’han pogut obrir`);

const offerToTryAgain = (topicId, files) =>
	Framework7.instance.dialog
		.create({
			title: files.length === 1 ? 'Una foto no s’ha afegit' : `${files.length} fotos no s’han afegit`,
			text: 'Vols tornar-ho a provar?',
			buttons: [
				{ text: 'Ara no' },
				{ text: 'Torna-hi', strong: true, onClick: () => addPhotos(topicId, files) },
			],
		})
		.open();
