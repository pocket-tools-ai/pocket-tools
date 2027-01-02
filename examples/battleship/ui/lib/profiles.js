/* global Framework7 */
import { blobUrl, get, mutate, query, readOnly } from '../__api.js';

// `people` is what `queries/people/` gives: `{ me, profiles }`.

/** The id of whoever is looking, `null` without the app. */
export const { me: myId } = await get(query('people'));

// Anyone can take any name: two people with the same one are told apart by
// how their id begins.
export function nameOf({ me, profiles }, person) {
	if (person === me) return 'tu';
	const name = profiles[person]?.name;
	if (!name) return 'algú';
	const isShared = Object.entries(profiles).some(([other, profile]) => other !== person && profile.name === name);
	return isShared ? `${name} (${person.slice(0, 4)})` : name;
}

function initialsOf(name) {
	const words = name.split(/\s+/).filter(Boolean);
	const ends = words.length > 1 ? [words[0], words.at(-1)] : words;
	return ends.map(word => [...word][0]).join('').toUpperCase();
}

function colorOf(person) {
	let hue = 0;
	for (const character of person) hue = (hue * 31 + character.charCodeAt()) % 360;
	return `hsl(${hue} 45% 38%)`;
}

// A picture arrives after the operation that names it.
function loadAgainInAMoment({ target }) {
	const address = target.src;
	setTimeout(() => {
		if (target.isConnected && target.src === address) target.src = address;
	}, 2000);
}

/** Someone's picture, over their initials on a colour of their own, which show until there is one. */
export function avatarOf($h, { profiles }, person) {
	const { name = '', avatar } = profiles[person] ?? {};
	return $h`
		<span class="avatar display-inline-flex align-items-center justify-content-center flex-shrink-0" key=${`avatar-${person}`} style=${{ backgroundColor: colorOf(person) }} aria-hidden="true">
			${initialsOf(name) || '?'}
			${avatar && $h`<img key=${avatar} src=${blobUrl(avatar)} alt="" @error=${loadAgainInAMoment} />`}
		</span>`;
}

// ---- The person's own ----

async function hasProfile() {
	const { me, profiles } = await get(query('people'));
	return me in profiles;
}

const askForMyName = () =>
	new Promise(resolve => {
		Framework7.instance.dialog.prompt(
			'És el que veuran els altres.',
			'Com et dius?',
			value => resolve(value.trim()),
			() => resolve(''),
		);
	});

function failed(error) {
	console.warn(error);
	Framework7.instance.toast.show({ text: 'No s’ha pogut desar el teu perfil', closeTimeout: 2500 });
}

/**
 * For what cannot be done without others knowing who it is. Whoever has no
 * profile yet is asked for it: from the app, or writing a name if they do not
 * allow that. Resolves with whether there is one.
 */
export async function introduceMyself() {
	if (readOnly) return false;
	try {
		if ((await hasProfile()) || (await mutate('introduce-me'))) return true;
		const name = await askForMyName();
		return name !== '' && (await mutate('introduce-me', { name }));
	} catch (error) {
		failed(error);
		return false;
	}
}

let introduction;
/** For what can be done without: whoever says no is not asked again until the tool is opened again. */
export const offerToIntroduceMyself = () => (introduction ??= introduceMyself());

/** Copies again what the app says, for whoever has a profile here. Call it each time the tool opens. */
export async function refreshMyProfile() {
	if (readOnly) return;
	try {
		if (await hasProfile()) await mutate('introduce-me');
	} catch (error) {
		// Nobody asked for it, and the next time it is tried again.
		console.warn(error);
	}
}
