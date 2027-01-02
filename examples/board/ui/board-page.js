import { offerApp, readOnly } from './__api.js';
import { cardsIn, findCard, moveCard, placeIn, withCardAt } from './board.js';
import { carryCards } from './carrying.js';
import { isPast, shownDay } from './days.js';
import { editInPlace } from './edited-in-place.js';
import { avatarOf, myId, nameOf, offerToIntroduceMyself } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, escaped, firstNavbarClass, write } from './lib/screens.js';
import { openMenu } from './menu.js';
import { oneLineForm } from './one-line-form.js';

export async function Board({ name }, context) {
	const { $h, $el, $f7, $f7router, $ref, $theme, $onMounted, $onUpdated, $onBeforeUnmount } = context;
	const columns = await follow(context, 'columns');
	const people = await follow(context, 'people');

	// ---- Carrying a card ----

	const carried = $ref(null); // { card, column, before }, where it would go if let go
	const dropped = $ref(null); // { card, place }, until it comes back through the query

	const shownColumns = () => {
		if (!dropped.value) return columns.value;
		const card = findCard(columns.value, dropped.value.card.hash);
		const isOnItsWay = card && card.lastMove === dropped.value.card.lastMove;
		return isOnItsWay ? withCardAt(columns.value, card, dropped.value.place) : columns.value;
	};

	const isCarriedStillThere = () => findCard(columns.value, carried.value.card) !== undefined;
	const isWhereItWas = ({ card, column, before }) => {
		const cards = cardsIn(shownColumns(), column);
		const index = cards.findIndex(({ hash }) => hash === card);
		return index !== -1 && cards[index + 1]?.hash === before;
	};

	const drop = async () => {
		const { card: hash, column, before } = carried.value;
		const stays = isWhereItWas(carried.value);
		carried.value = null;
		if (stays) return;
		const card = findCard(columns.value, hash);
		const move = { card, place: placeIn(shownColumns(), column, { before, moving: hash }) };
		dropped.value = move;
		if (!(await moveCard(card, move.place)) && dropped.value === move) dropped.value = null;
	};

	let carrying;
	$onMounted(() => {
		carrying = carryCards($el.value[0].querySelector('#columns'), {
			onCarried: (card, { column, before }) => {
				const { value } = carried;
				if (value?.card !== card || value.column !== column || value.before !== before) carried.value = { card, column, before };
			},
			onDropped: drop,
			onPutBack: () => (carried.value = null),
		});
	});
	$onUpdated(() => {
		// Someone has removed it meanwhile.
		if (carried.value && !isCarriedStillThere()) carrying.putBack();
	});
	$onBeforeUnmount(() => carrying?.stop());

	// ---- Columns ----

	const { rememberTyped, saveOnChange, leaveOnEnter } = editInPlace(context, {
		savedText: id => columns.value.find(column => column.id === id)?.name,
		save: (id, text) => write('rename-column', { column: id, name: text }),
	});

	const askToRemove = column => {
		const others = columns.value.filter(({ id }) => id !== column.id);
		const options = others.map(({ id, name }) => `<option value="${id}">${escaped(name)}</option>`).join('');
		const dialog = $f7.dialog.create({
			title: `Esborrar «${escaped(column.name)}»?`,
			...(column.cards.length > 0 && {
				text: 'Les seves targetes passaran a:',
				content: `<div class="dialog-input-field input input-dropdown margin-top"><select class="dialog-input" aria-label="Columna">${options}</select></div>`,
			}),
			buttons: [
				{ text: 'Cancel·la' },
				{
					text: 'Esborra',
					color: 'red',
					onClick: () => {
						const chosen = dialog.el.querySelector('select')?.value;
						const other = columns.value.find(({ id }) => id === chosen) ?? columns.value.find(({ id }) => id !== column.id);
						if (other) write('remove-column', { column: column.id, cardsTo: other.id });
					},
				},
			],
		});
		dialog.open();
	};

	const addCardTo = column => $f7router.navigate(`/card/new/${column.id}/`);

	const openColumnMenu = ({ target }, column) => {
		if (readOnly) return offerApp();
		openMenu(target.closest('a'), escaped(column.name), [
			{ text: 'Afegeix una targeta', icons: ['plus', 'add'], onClick: () => addCardTo(column) },
			...(columns.value.length > 1 ? [{ text: 'Esborra la columna', color: 'red', icons: ['trash', 'delete'], onClick: () => askToRemove(column) }] : []),
		]);
	};

	const addCardToColumnInView = () => {
		const board = $el.value[0].querySelector('#columns');
		const distanceFromStart = ({ id }) => Math.abs(board.querySelector(`[data-column="${id}"]`).offsetLeft - board.scrollLeft);
		addCardTo(columns.value.reduce((nearest, column) => (distanceFromStart(column) < distanceFromStart(nearest) ? column : nearest)));
	};

	// ---- What it draws ----

	const icon = (ios, md) => ($theme.ios ? $h`<i class="icon f7-icons">${ios}</i>` : $h`<i class="icon material-icons">${md}</i>`);

	const dueDay = ({ due, done }) => $h`
		<span class=${!done && isPast(due) ? 'text-color-red' : ''}>${icon('calendar', 'event')}${shownDay(due)}</span>`;

	const cardLink = card => $h`
		<a href=${`/card/${card.hash}/`} class=${`card card-outline-md ${carried.value?.card === card.hash ? 'display-none' : ''}`} key=${card.hash} data-card=${card.hash} draggable="false">
			<div class="card-content card-content-padding">
				${card.title}
				${(card.done || card.due || card.notes || card.person) &&
				$h`<div class="card-details display-flex align-items-center margin-top-half">
					${card.done && $h`<span class="text-color-primary">${icon('checkmark_circle_fill', 'check_circle')}Feta</span>`}
					${card.due && dueDay(card)}
					${card.notes && $h`<span role="img" aria-label="Té notes">${icon('text_alignleft', 'notes')}</span>`}
					${card.person && $h`<span class="card-person" role="img" aria-label=${card.person === myId ? 'Ho fas tu' : `Ho fa ${nameOf(people.value, card.person)}`}>${avatarOf($h, people.value, card.person)}</span>`}
				</div>`}
			</div>
		</a>`;

	const whyEmpty = () => {
		if (readOnly) return 'Cap targeta.';
		if (columns.value.every(({ cards }) => cards.length === 0)) return 'Toca + per afegir-hi una targeta.';
		return 'Mantén premuda una targeta per portar-la aquí.';
	};

	const cardsOf = ({ id, cards }) => {
		const landing = carried.value?.column === id && isCarriedStillThere() && $h`<div class="landing" key="landing"></div>`;
		if (cards.length === 0 && !landing) return emptyScreen($h, { id: `empty-${id}`, iosIcon: 'rectangle_on_rectangle', mdIcon: 'view_agenda', text: whyEmpty() });
		const links = cards.map(cardLink);
		if (landing) {
			const index = cards.findIndex(({ hash }) => hash === carried.value.before);
			links.splice(index === -1 ? links.length : index, 0, landing);
		}
		return links;
	};

	const columnSection = column => $h`
		<section class="column display-flex flex-direction-column" key=${column.id} data-column=${column.id}>
			<div class="column-title display-flex align-items-center">
				<div class="block-title block-title-medium detail-title no-margin no-padding">
					${readOnly
						? column.name
						: $h`<textarea class="resizable" name=${column.id} rows="1" maxlength="40" required enterkeyhint="done" aria-label="Nom de la columna"
							@input=${rememberTyped} @keydown=${leaveOnEnter} @change=${saveOnChange}></textarea>`}
				</div>
				<span class="badge">${column.cards.length}</span>
				<a href="#" class="link icon-only" aria-label=${`Opcions de ${column.name}`} @click.prevent=${event => openColumnMenu(event, column)}>${icon('ellipsis', 'more_vert')}</a>
			</div>
			<div class="column-cards" data-cards>${cardsOf(column)}</div>
		</section>`;

	return () => $h`
		<div class="page" data-name="board">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="#" class="link icon-only" id="add-button" aria-label="Afegeix una targeta" @click.prevent=${addCardToColumnInView}><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="#" id="add-button" aria-label="Afegeix una targeta" @click.prevent=${addCardToColumnInView}><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content board-content">
				<div class="columns display-flex padding-horizontal" id="columns">
					${shownColumns().map(columnSection)}
					${!readOnly && $h`<div class="column" key="add-column"><a href="/column/new/" class="button button-large button-round button-tonal" id="add-column">Afegeix una columna</a></div>`}
				</div>
			</div>
		</div>`;
}

export async function NewCard(props, context) {
	const columns = await follow(context, 'columns');
	const column = () => columns.value.find(({ id }) => id === props.column) ?? columns.value[0];
	return oneLineForm(context, {
		id: 'new-card',
		title: 'Targeta nova',
		example: 'Trucar al lampista',
		label: () => `A «${column().name}»`,
		maxlength: 200,
		save: async title => {
			await offerToIntroduceMyself();
			return write('add-card', { title, ...placeIn(columns.value, column().id) });
		},
	});
}

export const NewColumn = (props, context) =>
	oneLineForm(context, {
		id: 'new-column',
		title: 'Columna nova',
		label: () => 'Nom',
		example: 'Per comprar',
		maxlength: 40,
		save: text => write('add-column', { name: text }),
	});
