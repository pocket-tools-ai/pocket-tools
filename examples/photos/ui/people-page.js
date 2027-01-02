import { albumOf, leaveAlbum, redrawWithAlbums } from './albums.js';
import { avatarOf, myId, nameOf } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { confirmDestructive, emptyScreen, navbarClass } from './lib/screens.js';

/** Who is in an album, adding someone, and the way out. */
export async function PeoplePage(props, context) {
	const { $h, $f7router, $ref, $theme } = context;
	const topicId = decodeURIComponent(props.topicId);
	const people = await follow(context, 'people');
	const leaving = $ref(false);
	redrawWithAlbums(context);

	const leave = async () => {
		if (leaving.value || !albumOf(topicId)) return;
		leaving.value = true;
		const isOut = await leaveAlbum(topicId);
		leaving.value = false;
		// To the first page: the album is behind this one.
		if (isOut) $f7router.back('/', { force: true });
	};

	const askToLeave = () =>
		confirmDestructive({
			title: 'Sortir de l’àlbum?',
			text:
				albumOf(topicId).members.length > 1
					? 'Ja no en veuràs les fotos. Les que hi has afegit s’hi quedaran.'
					: 'Només hi ets tu: ningú no en podrà tornar a veure les fotos.',
			action: 'Surt',
			onConfirm: leave,
		});

	const icon = (ios, md) => ($theme.ios ? $h`<i class="icon f7-icons">${ios}</i>` : $h`<i class="icon material-icons">${md}</i>`);
	const nameShown = member => (member === myId ? 'Tu' : nameOf(people.value, member));
	const meFirst = members =>
		[...members].sort((a, b) => (b === myId) - (a === myId) || nameShown(a).localeCompare(nameShown(b), 'ca'));

	const whoIsIn = ({ members }) => $h`
		<div class="list list-strong inset list-dividers-ios no-chevron"><ul id="members">
			<li key="add">
				<a href=${`/album/${encodeURIComponent(topicId)}/people/add/`} class="item-link item-content" id="add-someone">
					<div class="item-media"><span class="avatar display-inline-flex align-items-center justify-content-center bg-color-primary">${icon('plus', 'person_add')}</span></div>
					<div class="item-inner"><div class="item-title">Afegeix gent</div></div>
				</a>
			</li>
			${meFirst(members).map(
				member => $h`<li class="item-content" key=${member}>
					<div class="item-media">${avatarOf($h, people.value, member)}</div>
					<div class="item-inner"><div class="item-title">${nameShown(member)}</div></div>
				</li>`,
			)}
		</ul></div>
		<div class="block-footer">Tothom qui hi és veu totes les fotos, en pot afegir i pot afegir més gent.</div>
		<div class="list list-strong inset"><ul>
			<li><a href="#" class=${`list-button color-red ${leaving.value ? 'disabled' : ''}`} id="leave" @click.prevent=${askToLeave}>Surt de l’àlbum</a></li>
		</ul></div>`;

	return () => {
		const album = albumOf(topicId);
		return $h`
		<div class="page" data-name="people">
			<div class=${navbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">Qui hi és</div>
				</div>
			</div>
			<div class="page-content">
				${album ? whoIsIn(album) : emptyScreen($h, { id: 'not-in', iosIcon: 'lock', mdIcon: 'lock_outline', text: 'No ets en aquest àlbum. Només el veuen les persones que hi són.' })}
			</div>
		</div>`;
	};
}
