import { addToConversation, conversationWith, followConversation, groupPictureOf, startConversation } from './conversations.js';
import { avatarOf, myId, nameOf } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, navbarClass, saveClass } from './lib/screens.js';
import { choosePicture } from './picture.js';

/** Choosing people: for a new conversation, which with more than one is a group and is asked its name next, or to add to one. */
export async function PeoplePopup(props, context) {
	const { $h, $f7, $f7router, $ref, $onBeforeUnmount } = context;
	const existing = props.topicId && decodeURIComponent(props.topicId);
	const bundles = await follow(context, 'bundles');
	const people = await follow(context, 'people');
	const chosen = $ref([]);
	const conversation = $ref(null);
	const adding = $ref(false);
	const isNaming = $ref(false);
	const picture = $ref(null);
	let name = '';
	let areAdmins = false;
	const { close } = existing ? followConversation(existing, now => (conversation.value = now)) : { close() {} };

	let gone = false;
	$onBeforeUnmount(() => {
		gone = true;
		close();
	});

	const toggle = member =>
		(chosen.value = chosen.value.includes(member) ? chosen.value.filter(one => one !== member) : [...chosen.value, member]);

	const isNewGroup = () => !existing && chosen.value.length > 1;
	const options = () => ({ people: people.value, access: areAdmins ? 'manage' : 'write' });

	// The button that creates it takes the place of the one touched: a double tap must not reach it.
	const askForItsName = () => {
		isNaming.value = true;
		adding.value = true;
		setTimeout(() => !gone && (adding.value = false), 400);
	};

	const goOn = async () => {
		if (chosen.value.length === 0 || adding.value || (existing && !conversation.value)) return;
		if (isNewGroup() && !isNaming.value) return askForItsName();
		adding.value = true;
		if (existing) {
			await addToConversation(existing, chosen.value, options());
			if (!gone) $f7router.back();
		} else {
			const group = isNewGroup() && { name: name.trim(), picture: picture.value?.blob };
			const already = !group && conversationWith(chosen.value[0]);
			const topicId = already?.topicId ?? (await startConversation(chosen.value, { ...options(), group }));
			if (topicId && !gone) {
				// In place of this popup, so that going back is to the list.
				$f7router.back();
				$f7.once('popupClosed', () => $f7.views.main.router.navigate(`/conversation/${encodeURIComponent(topicId)}/`));
			}
		}
		adding.value = false;
	};

	const adminsToggle = () => $h`
		<li>
			<label class="item-content">
				<div class="item-inner">
					<div class="item-title">
						Fes-los administradors
						<div class="item-footer">Podran afegir i treure gent. Després no es pot canviar.</div>
					</div>
					<div class="item-after">
						<span class="toggle"><input type="checkbox" id="are-admins" checked=${areAdmins} @change=${({ target }) => (areAdmins = target.checked)} /><span class="toggle-icon"></span></span>
					</div>
				</div>
			</label>
		</li>`;

	const choosing = () => {
		if (existing && conversation.value && !conversation.value.isIn) {
			return emptyScreen($h, { id: 'not-in', iosIcon: 'person_crop_circle_badge_xmark', mdIcon: 'person_off', text: 'No ets en aquesta conversa.' });
		}
		const inIt = new Set(conversation.value?.members.map(({ member }) => member));
		const others = Object.keys(bundles.value).filter(member => member !== myId && !inIt.has(member));
		if (others.length === 0) {
			return emptyScreen($h, { id: 'nobody', iosIcon: 'person_2', mdIcon: 'group', text: `${existing ? 'No hi ha ningú més per afegir.' : 'Encara no hi ha ningú més.'} Comparteix l’eina amb qui vulguis, i sortirà aquí quan l’obri.` });
		}
		return $h`
			<div class="list list-strong-ios inset-ios list-dividers-ios"><ul id="people">
				${others.map(
					member => $h`<li key=${member}>
						<label class="item-checkbox item-checkbox-icon-start item-content">
							<input type="checkbox" checked=${chosen.value.includes(member)} @change=${() => toggle(member)} />
							<i class="icon icon-checkbox"></i>
							<div class="item-media">${avatarOf($h, people.value, member)}</div>
							<div class="item-inner"><div class="item-title">${nameOf(people.value, member)}</div></div>
						</label>
					</li>`,
				)}
			</ul></div>
			${existing && $h`<div class="list list-strong-ios inset-ios"><ul>${adminsToggle()}</ul></div>`}`;
	};

	const naming = () => $h`
		<div class="block text-align-center margin-bottom-half">
			<label class="group-picture" id="group-picture">
				${groupPictureOf($h, picture.value?.url)}
				<span class="button">${picture.value ? 'Canvia la foto' : 'Afegeix una foto'}</span>
				<input type="file" accept="image/*" hidden @change=${async ({ target }) => (picture.value = (await choosePicture(target)) ?? picture.value)} />
			</label>
		</div>
		<form class="list margin-top list-strong-ios inset-ios list-dividers-ios" @submit.prevent=${goOn}><ul>
			<li class="item-content item-input"><div class="item-inner">
				<div class="item-title item-label">Nom del grup</div>
				<div class="item-input-wrap"><input type="text" id="group-name" maxlength="60" enterkeyhint="done" placeholder="Opcional" value=${name} @input=${({ target }) => (name = target.value)} /></div>
			</div></li>
			${adminsToggle()}
		</ul></form>
		<div class="block-title">Amb qui</div>
		<div class="list list-strong-ios inset-ios list-dividers-ios"><ul>
			${chosen.value.map(
				member => $h`<li class="item-content" key=${member}>
					<div class="item-media">${avatarOf($h, people.value, member)}</div>
					<div class="item-inner"><div class="item-title">${nameOf(people.value, member)}</div></div>
				</li>`,
			)}
		</ul></div>`;

	const titleNow = () => (isNaming.value ? 'Grup nou' : existing ? 'Afegeix gent' : 'Amb qui?');
	const actionNow = () => (existing ? 'Afegeix' : isNaming.value ? 'Crea' : isNewGroup() ? 'Següent' : 'Comença');

	return () => $h`
		<div class="popup" id="people-popup">
			<div class="view"><div class="page">
				<div class=${navbarClass}>
					<div class="navbar-bg"></div>
					<div class="navbar-inner">
						<div class="left">
							${isNaming.value
								? $h`<a href="#" class="link icon-only" id="choose-again" key="choose-again" aria-label="Enrere" @click.prevent=${() => (isNaming.value = false)}><i class="icon icon-back"></i></a>`
								: $h`<a href="#" class="link popup-close" key="close" aria-label="Cancel·la">
									<span class="if-not-md">Cancel·la</span>
									<i class="icon material-icons md-only">close</i>
								</a>`}
						</div>
						<div class="title">${titleNow()}</div>
						<div class="right">
							<a href="#" class=${saveClass(chosen.value.length > 0 && !adding.value)} id="people-add" @click.prevent=${goOn}>
								<b>${actionNow()}</b>
							</a>
						</div>
					</div>
				</div>
				<div class="page-content" key=${isNaming.value ? 'naming' : 'choosing'}>${isNaming.value ? naming() : choosing()}</div>
			</div></div>
		</div>`;
}
