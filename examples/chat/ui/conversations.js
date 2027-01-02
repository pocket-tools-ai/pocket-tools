import { blobUrl, get, mutate, query } from './__api.js';
import { avatarOf, myId, nameOf } from './lib/profiles.js';
import { escaped, sayItWasNotSaved, theme, toast, write } from './lib/screens.js';

// ---- One conversation ----

const PAGE = 30;

function sayItCouldNotBeRead(error) {
	console.warn(error);
	toast('No s’ha pogut llegir la conversa');
}

/**
 * Calls `onChange` with who is in a conversation, its newest messages and what
 * it is called, once all of it is read. `older()` reads a page more.
 */
export function followConversation(topicId, onChange) {
	let newest;
	let group;
	const tell = () => {
		if (newest && group) onChange({ topicId, ...newest, ...group, isGroup: group.isGroup || newest.members.length > 2 });
	};
	const stopGroup = query('group-of', { conversation: topicId }, { onError: sayItCouldNotBeRead }).subscribe(now => {
		group = now;
		tell();
	});

	let count = 0;
	let stopNewest = () => {};
	// What was followed before goes on until the new one has answered.
	const readMore = () =>
		new Promise(resolve => {
			count += PAGE;
			const stopBefore = stopNewest;
			const onError = error => {
				sayItCouldNotBeRead(error);
				resolve();
			};
			stopNewest = query('newest-of', { conversation: topicId, count }, { onError }).subscribe(now => {
				stopBefore();
				newest = now;
				tell();
				resolve();
			});
		});
	readMore();
	return {
		older: readMore,
		close() {
			stopGroup();
			stopNewest();
		},
	};
}

// ---- All of them ----

const conversations = new Map();
let showConversations = () => {};

/** Calls `show` with every conversation, by topic, whenever one changes. */
export function onConversationsChanged(show) {
	showConversations = () => show(new Map(conversations));
	showConversations();
}

/** Whoever starts or joins one calls this. */
export async function listConversations() {
	for (const topicId of await get(query('my-conversations'))) {
		if (conversations.has(topicId)) continue;
		conversations.set(topicId, null);
		followConversation(topicId, conversation => {
			conversations.set(topicId, conversation);
			showConversations();
		});
	}
}

/** Being invited is enough to be in: whoever wrote it added this device. Follows those that come, for as long as the tool is open. */
export function joinThoseInvitedTo() {
	query('my-conversations').subscribe(() => listConversations().catch(console.warn));
	const tried = new Set();
	query('invites').subscribe(invites => {
		for (const conversation of invites.filter(one => !tried.has(one))) {
			tried.add(conversation);
			// Anyone can write an invite to nowhere, and nobody here asked for it.
			mutate('join-conversation', { conversation }).catch(console.warn);
		}
	});
}

export const conversationWith = person =>
	[...conversations.values()].find(one => one?.isIn && !one.isGroup && one.members.length === 2 && one.members.some(({ member }) => member === person));

// Adds each of them, and says who could not be: what others need to add someone
// runs out if that person does not open the tool for long. One by one, so that
// one who cannot be added does not keep the others out. Resolves with how many were.
async function addPeople(conversation, chosen, { people, access, tells = false }) {
	const left = [];
	for (const person of chosen) {
		await mutate('add-person', { conversation, person, access, tells }).catch(error => {
			console.warn(error);
			left.push(person);
		});
	}
	if (left.length > 0) toast(`No s’ha pogut afegir ${escaped(left.map(person => nameOf(people, person)).join(', '))}. ${left.length > 1 ? 'Que obrin' : 'Que obri'} l’eina, i torna-ho a provar.`);
	return chosen.length - left.length;
}

/** Resolves with the topic of a new conversation, or nothing if nobody could be added to it. `group` is what it is called and looks like, for more than two. */
export async function startConversation(chosen, { people, access = 'write', group }) {
	try {
		const conversation = await mutate('start-conversation');
		if ((await addPeople(conversation, chosen, { people, access })) === 0) return null;
		// The conversation is there even if this fails, and its page can name it.
		if (group) await write('start-group', { conversation, name: group.name, picture: group.picture });
		await listConversations();
		return conversation;
	} catch (error) {
		sayItWasNotSaved(error);
		return null;
	}
}

// ---- Who is in a group ----

/** Resolves with whether they are out. */
export const takeOut = (conversation, person) => write('take-out', { conversation, person });

export const addToConversation = (conversation, chosen, options) => addPeople(conversation, chosen, { ...options, tells: true });

// ---- What it is called and looks like ----

export function titleOf(people, { name, members, isGroup }) {
	if (name) return name;
	const others = members.filter(({ member }) => member !== myId);
	return others.map(({ member }) => nameOf(people, member)).join(', ') || (isGroup && members.length === 0 ? 'Grup' : 'Només tu');
}

/** A group's own picture, or the icon of one. */
export const groupPictureOf = ($h, picture) => $h`
	<span class="avatar display-inline-flex align-items-center justify-content-center flex-shrink-0 bg-color-primary" key=${`picture-${picture}`}>
		${theme === 'ios' ? $h`<i class="icon f7-icons">person_2_fill</i>` : $h`<i class="icon material-icons">group</i>`}
		${picture && $h`<img src=${picture} alt="" @error=${loadAgainInAMoment} />`}
	</span>`;

// A picture arrives after the operation that names it.
function loadAgainInAMoment({ target }) {
	setTimeout(() => {
		if (target.isConnected) target.src = target.src;
	}, 2000);
}

export function pictureOf($h, people, { isGroup, picture, members }) {
	if (isGroup) return groupPictureOf($h, picture && blobUrl(picture));
	return avatarOf($h, people, members.find(({ member }) => member !== myId)?.member ?? myId);
}

const CHANGES = {
	added: { byMe: 'Has afegit', of: 'ha afegit', ofMe: 't’ha afegit' },
	removed: { byMe: 'Has tret', of: 'ha tret', ofMe: 't’ha tret' },
};

/** What an operation about the group says happened, in a line of the conversation. */
export function sentenceOf(people, { type, author, payload }) {
	const mine = author === myId;
	const who = nameOf(people, author);
	if (type === 'start-group') return `${mine ? 'Has' : `${who} ha`} creat el grup${payload.name ? ` «${payload.name.trim()}»` : ''}`;
	if (type === 'edit-group') return `${mine ? 'Has' : `${who} ha`} canviat ${payload.name ? `el nom a «${payload.name.trim()}»` : 'la foto del grup'}`;
	if (payload.change === 'left') return mine ? 'Has sortit' : `${who} ha sortit`;
	const { byMe, of, ofMe } = CHANGES[payload.change];
	if (payload.member === myId) return `${who} ${ofMe}`;
	return `${mine ? byMe : `${who} ${of}`} ${nameOf(people, payload.member)}`;
}
