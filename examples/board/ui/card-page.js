import { offerApp, readOnly } from './__api.js';
import { editCard, findCard, moveCard, placeIn } from './board.js';
import { isPast } from './days.js';
import { editInPlace } from './edited-in-place.js';
import { avatarOf, myId, nameOf, offerToIntroduceMyself } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { confirmDestructive, detailNavbarClass, emptyScreen, escaped, leaveIfStillHere, write } from './lib/screens.js';
import { openMenu } from './menu.js';

// Everything is changed where it is read.
export async function Card(props, context) {
	const { $h, $theme } = context;
	const columns = await follow(context, 'columns');
	const people = await follow(context, 'people');
	const cardNow = () => findCard(columns.value, props.card);

	const { rememberTyped, saveOnChange, leaveOnEnter } = editInPlace(context, {
		savedText: field => cardNow() && (cardNow()[field] ?? ''),
		save: async (field, text) => {
			if (field === 'person' && text === myId) await offerToIntroduceMyself();
			return cardNow() !== undefined && editCard(cardNow(), { [field]: text || null });
		},
	});

	const setDone = async ({ target }) => {
		await editCard(cardNow(), { done: target.checked });
		// Refused or overtaken, the redraw sees no change and leaves the switch.
		target.checked = cardNow()?.done ?? false;
	};

	const openMoves = ({ target }) => {
		if (readOnly) return offerApp();
		const card = cardNow();
		const { cards } = columns.value.find(({ id }) => id === card.column);
		const move = (column, { isToTop = false } = {}) => {
			const now = cardNow();
			const cardsNow = columns.value.find(({ id }) => id === column)?.cards;
			if (!now || !cardsNow) return;
			const before = isToTop ? cardsNow.find(({ hash }) => hash !== now.hash)?.hash : undefined;
			moveCard(now, placeIn(columns.value, column, { before, moving: now.hash }));
		};
		openMenu(target.closest('li').querySelector('.item-after'), 'Mou a…', [
			...(cards[0] !== card ? [{ text: 'A dalt de tot', icons: ['arrow_up_to_line', 'vertical_align_top'], onClick: () => move(card.column, { isToTop: true }) }] : []),
			...(cards.at(-1) !== card ? [{ text: 'A baix de tot', icons: ['arrow_down_to_line', 'vertical_align_bottom'], onClick: () => move(card.column) }] : []),
			...columns.value
				.filter(({ id }) => id !== card.column)
				.map(({ id, name }) => ({ text: escaped(name), icons: ['arrow_right', 'arrow_forward'], onClick: () => move(id) })),
		]);
	};

	const askToRemove = card =>
		confirmDestructive({
			title: 'Esborrar-la?',
			text: `«${escaped(card.title)}» desapareixerà per a tothom.`,
			action: 'Esborra',
			onConfirm: async () => {
				if (await write('remove-card', { card: card.hash })) leaveIfStillHere(context);
			},
		});

	// Who has it may not have said who they are.
	const assignable = ({ person }) => [...new Set([myId, ...Object.keys(people.value.profiles), person])].filter(Boolean);
	const inCapital = text => text[0].toUpperCase() + text.slice(1);

	const row = (title, value) => $h`
		<div class="item-content"><div class="item-inner">
			<div class="item-title">${title}</div>
			<div class="item-after align-items-center">${value}</div>
		</div></div>`;

	const details = card => $h`
		<div key="details">
			<div class="block-title block-title-large detail-title input" id="card-title">
				${readOnly
					? card.title
					: $h`<textarea class="resizable" name="title" rows="1" maxlength="200" required enterkeyhint="done" aria-label="Títol"
						@input=${rememberTyped} @keydown=${leaveOnEnter} @change=${saveOnChange}></textarea>`}
			</div>
			<div class=${`list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul>
				<li>${row('Feta', $h`<label class="toggle"><input type="checkbox" id="card-done" aria-label="Feta" checked=${card.done} @change=${setDone} /><span class="toggle-icon"></span></label>`)}</li>
				<li>
					<a href="#" class="item-link" id="card-move" @click.prevent=${openMoves}>
						${row('Columna', columns.value.find(({ id }) => id === card.column).name)}
					</a>
				</li>
				<li>${row('Qui ho fa', $h`
					${card.person && avatarOf($h, people.value, card.person)}
					<div class="input"><select name="person" aria-label="Qui ho fa" disabled=${readOnly} @input=${rememberTyped} @change=${saveOnChange}>
						<option value="">Ningú</option>
						${assignable(card).map(person => $h`<option key=${person} value=${person}>${inCapital(nameOf(people.value, person))}</option>`)}
					</select></div>`)}</li>
				<li>${row('Data límit', $h`
					<div class="input"><input type="date" name="due" class=${card.due && !card.done && isPast(card.due) ? 'text-color-red' : ''} min="2000-01-01" max="2099-12-31" aria-label="Data límit" disabled=${readOnly} @input=${rememberTyped} @change=${saveOnChange} /></div>`)}</li>
			</ul></div>
			<div class="block-title">Notes</div>
			<div class="list list-strong inset"><ul>
				<li class="item-content item-input"><div class="item-inner"><div class="item-input-wrap">
					<textarea class="resizable" name="notes" maxlength="5000" placeholder="Detalls, mides, telèfons…" aria-label="Notes" readonly=${readOnly} @input=${rememberTyped} @change=${saveOnChange}></textarea>
				</div></div></li>
			</ul></div>
		</div>`;

	return () => {
		const card = cardNow();
		return $h`
		<div class="page" data-name="card">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${card?.title}</div>
					${card &&
					!readOnly &&
					$h`<div class="right">
						<a href="#" class="link icon-only" id="card-remove" aria-label="Esborra" @click.prevent=${() => askToRemove(card)}>
							${$theme.ios ? $h`<i class="icon f7-icons">trash</i>` : $h`<i class="icon material-icons">delete</i>`}
						</a>
					</div>`}
				</div>
			</div>
			<div class="page-content">
				${card ? details(card) : emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Aquesta targeta ja no hi és: algú l’ha esborrada.' })}
			</div>
		</div>`;
	};
}
