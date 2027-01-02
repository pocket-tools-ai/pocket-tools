import { mutate, query } from './__api.js';
import { sayItWasNotSaved, write } from './lib/screens.js';

// ---- All of them, for as long as the tool is open ----

let albums = [];
const redraws = new Set();
export const redrawAlbums = () => redraws.forEach(redraw => redraw());

/** For a component that shows albums. */
export function redrawWithAlbums({ $update, $onMounted, $onBeforeUnmount }) {
	$onMounted(() => {
		redraws.add($update);
		// Something may have come while it was being drawn.
		$update();
	});
	$onBeforeUnmount(() => redraws.delete($update));
}

await new Promise((resolve, reject) => {
	const onError = error => {
		console.error(error);
		reject(error);
	};
	query('all-albums', {}, { onError }).subscribe(given => {
		albums = given;
		redrawAlbums();
		resolve();
	});
});

export const shownAlbums = () => albums;

/** Nothing if the person is not in it. */
export const albumOf = topicId => albums.find(({ album }) => album === topicId);

const whenHere = topicId =>
	new Promise(resolve => {
		const look = () => {
			if (!albumOf(topicId)) return;
			redraws.delete(look);
			resolve();
		};
		redraws.add(look);
		look();
	});

/** Being invited is enough to be in: whoever wrote it adds this device. */
export function joinThoseInvitedTo() {
	const tried = new Set();
	query('invites').subscribe(invites => {
		for (const album of invites.filter(one => !tried.has(one))) {
			tried.add(album);
			// Anyone can write an invite to nowhere, and nobody here asked for it.
			mutate('join-album', { album }).catch(console.warn);
		}
	});
}

// ---- Who is in ----

/** Gives back who could not be added: what others need to add someone runs out if they do not open the tool for long. */
export async function addPeople(album, chosen) {
	const left = [];
	// One by one, so that one who cannot be added does not keep the others out.
	for (const person of chosen) {
		await mutate('add-person', { album, person }).catch(error => {
			console.warn(error);
			left.push(person);
		});
	}
	return left;
}

/** Resolves with its topic and who could not be added, or nothing if it could not be started, which it says. */
export async function startAlbum(name, chosen) {
	try {
		const topicId = await mutate('start-album', { name });
		await whenHere(topicId);
		return { topicId, left: await addPeople(topicId, chosen) };
	} catch (error) {
		sayItWasNotSaved(error);
		return null;
	}
}

/** Resolves with whether they are out. */
export const leaveAlbum = album => write('leave-album', { album });
