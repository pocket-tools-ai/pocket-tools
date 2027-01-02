import { quantityFrom, quantityToType } from './amounts.js';
import { follow } from './lib/queries.js';
import { confirmDiscard, navbarClass, saveClass, toast, write } from './lib/screens.js';
import { goneScreen } from './gone-screen.js';
import { pictureOf, smallerPicture } from './pictures.js';
import { servingsRow } from './servings.js';

const NEW_RECIPE = { title: '', servings: 4, ingredients: [], steps: [] };
const MOST_ROWS = 50;

let rowsMade = 0;
const withKey = row => ({ key: `row-${rowsMade++}`, ...row });
const EMPTY_ROWS = { ingredients: { quantity: '', unit: '', name: '' }, steps: { text: '' } };

const typedFrom = ({ title, servings, picture, ingredients, steps }) => ({
	title,
	servings,
	picture,
	ingredients: ingredients.map(({ name, quantity, unit = '' }) => withKey({ quantity: quantityToType(quantity), unit, name })),
	steps: steps.map(text => withKey({ text })),
});

const isEmptyRow = ({ key, ...typed }) => Object.values(typed).every(text => !text.trim());

function problemOf(ingredient) {
	if (Number.isNaN(quantityFrom(ingredient.quantity))) return 'La quantitat ha de ser un número, com 1,5';
	return !ingredient.name.trim() && !isEmptyRow(ingredient) ? 'Digues quin ingredient és' : null;
}

/** What was typed, as a mutation takes it. Rows left empty are none. */
function enteredFrom({ title, servings, picture, ingredients, steps }) {
	const ingredientFrom = ({ name, quantity, unit }) => ({
		name: name.trim(),
		...(quantity.trim() && { quantity: quantityFrom(quantity) }),
		...(unit.trim() && { unit: unit.trim() }),
	});
	return {
		title: title.trim(),
		servings,
		picture,
		ingredients: ingredients.filter(row => !isEmptyRow(row)).map(ingredientFrom),
		steps: steps.filter(row => !isEmptyRow(row)).map(({ text }) => text.trim()),
	};
}

/** Adding a recipe and changing one: one popup, with its own address. */
export async function RecipeForm(props, context) {
	const { $h, $f7, $f7router, $el, $on, $ref, $theme, $tick, $onBeforeUnmount } = context;
	const recipes = await follow(context, 'all-recipes');
	const current = () => recipes.value.find(({ hash }) => hash === props.recipe);
	const removed = props.recipe && !current();
	const typed = $ref(typedFrom(current() ?? NEW_RECIPE));
	const atOpening = enteredFrom(typed.value);
	const isSaving = $ref(false);
	const isReadingPicture = $ref(false);
	const listBeingSorted = $ref(null);

	const change = (field, value) => (typed.value = { ...typed.value, [field]: value });
	const changeRow = (field, key, part, value) =>
		change(field, typed.value[field].map(row => (row.key === key ? { ...row, [part]: value } : row)));
	const removeRow = (field, key) => change(field, typed.value[field].filter(row => row.key !== key));

	// Where it goes on being typed: an empty last row is used before making another.
	const addRow = field => {
		const rows = typed.value[field];
		if (rows.length >= MOST_ROWS) return toast(`N’hi caben ${MOST_ROWS}`);
		const last = rows.at(-1);
		const row = last && isEmptyRow(last) ? last : withKey(EMPTY_ROWS[field]);
		if (row !== last) change(field, [...rows, row]);
		$tick(() => $el.value[0].querySelector(`#${row.key} .written-first`)?.focus());
	};
	const addRowOnEnter = (field, event) => {
		if (event.key !== 'Enter' || event.isComposing) return;
		event.preventDefault();
		addRow(field);
	};
	const moveRow = (field, { from, to }) => {
		const rows = [...typed.value[field]];
		rows.splice(to, 0, ...rows.splice(from, 1));
		change(field, rows);
	};

	const readPicture = async ({ target }) => {
		const [file] = target.files;
		if (!file) return;
		isReadingPicture.value = true;
		try {
			change('picture', await smallerPicture(file));
		} catch (error) {
			console.warn(error);
			toast('No s’ha pogut obrir aquesta foto');
		}
		// Choosing the same one again is a change too.
		target.value = '';
		isReadingPicture.value = false;
	};

	// Framework7 fits a field to its text only as it is typed.
	$on('popupOpen', () => $el.value.find('textarea').each(field => $f7.input.resizeTextarea(field)));

	const changedFields = () => {
		const entered = enteredFrom(typed.value);
		return Object.keys(entered).filter(field => JSON.stringify(entered[field]) !== JSON.stringify(atOpening[field]));
	};
	const canSave = () =>
		typed.value.title.trim() && !typed.value.ingredients.some(problemOf) && !isReadingPicture.value && !isSaving.value;

	// Once: cancelling while it is being saved asks for both, and the second
	// would close the page behind.
	let left = false;
	const leave = () => {
		if (!left) $f7router.back();
		left = true;
	};
	$onBeforeUnmount(() => (left = true));

	const editRecipe = (entered, fields) => {
		// The quantities are for so many people: one without the other would say something else.
		const together = ['servings', 'ingredients'];
		const written = together.some(field => fields.includes(field)) ? new Set([...fields, ...together]) : fields;
		const changes = Object.fromEntries([...written].map(field => [field, entered[field]]));
		const withoutPicture = fields.includes('picture') && !entered.picture;
		return write('edit-recipe', { recipe: props.recipe, ...changes, ...(withoutPicture && { withoutPicture }) });
	};

	const save = async () => {
		if (!canSave()) return;
		if (props.recipe && !current()) return toast('Algú l’ha esborrat mentre l’editaves');
		const fields = changedFields();
		if (props.recipe && fields.length === 0) return leave();
		isSaving.value = true;
		const entered = enteredFrom(typed.value);
		const saved = await (props.recipe ? editRecipe(entered, fields) : write('write-recipe', entered));
		isSaving.value = false;
		if (saved) leave();
	};

	const cancel = () => {
		if (removed || changedFields().length === 0) return leave();
		confirmDiscard(leave);
	};

	// ---- What it draws ----

	const pictureFields = () => $h`
		${typed.value.picture && $h`<div class="block" key="picture">${pictureOf($h, typed.value.picture)}</div>`}
		<div class="list list-strong-ios inset-ios list-dividers-ios" key="picture-buttons">
			<ul>
				<li>
					<label class=${`list-button ${isReadingPicture.value ? 'disabled' : ''}`}>
						${typed.value.picture ? 'Canvia la foto' : 'Afegeix una foto'}
						<input type="file" accept="image/*" id="picture-file" hidden @change=${readPicture} />
					</label>
				</li>
				${typed.value.picture && $h`<li key="remove"><a href="#" class="list-button color-red" id="picture-remove" @click.prevent=${() => change('picture', undefined)}>Treu la foto</a></li>`}
			</ul>
		</div>`;

	const rowEnd = (field, { key }, label) =>
		listBeingSorted.value === field
			? $h`<span key="sorting"></span>`
			: $h`<a href="#" key="remove" class="link icon-only remove-row" aria-label=${label} @click.prevent=${() => removeRow(field, key)}>
				${$theme.ios ? $h`<i class="icon f7-icons text-color-red">minus_circle_fill</i>` : $h`<i class="icon material-icons">close</i>`}
			</a>`;

	const ingredientInput = (row, part, placeholder) => $h`
		<input type="text" value=${row[part]} placeholder=${placeholder} aria-label=${placeholder} autocomplete="off"
			class=${part === 'name' ? 'written-first' : ''} inputmode=${part === 'quantity' ? 'decimal' : 'text'} maxlength=${part === 'name' ? 100 : 20}
			enterkeyhint="next" @keydown=${event => addRowOnEnter('ingredients', event)}
			@input=${event => changeRow('ingredients', row.key, part, event.target.value)} />`;

	const ingredientRow = row => {
		const problem = problemOf(row);
		return $h`
			<li key=${row.key} id=${row.key} class=${`item-content item-input ${problem ? 'item-input-with-error-message item-input-invalid' : ''}`}>
				<div class="item-inner">
					<div class="item-input-wrap ingredient-inputs">
						${ingredientInput(row, 'name', 'Ingredient')}
						${rowEnd('ingredients', row, 'Treu l’ingredient')}
						${ingredientInput(row, 'quantity', 'Quantitat')}
						${ingredientInput(row, 'unit', 'Unitat')}
						${problem && $h`<div class="item-input-error-message">${problem}</div>`}
					</div>
				</div>
				<div class="sortable-handler"></div>
			</li>`;
	};

	const stepRow = (row, index) => $h`
		<li key=${row.key} id=${row.key} class="item-content item-input">
			<div class="item-media">${index + 1}</div>
			<div class="item-inner">
				<div class="item-input-wrap step-inputs">
					<textarea class="resizable written-first" rows="1" maxlength="1000" value=${row.text} placeholder="Què s’ha de fer" aria-label=${`Pas ${index + 1}`}
						@input=${event => changeRow('steps', row.key, 'text', event.target.value)}></textarea>
					${rowEnd('steps', row, 'Treu el pas')}
				</div>
			</div>
			<div class="sortable-handler"></div>
		</li>`;

	const sortableRows = ({ field, title, addText, rowOf }) => {
		const rows = typed.value[field];
		const isSorting = listBeingSorted.value === field;
		return $h`
			<div class="block-title display-flex justify-content-space-between align-items-center title-with-link">
				<span>${title}</span>
				${rows.length > 1 && $h`<a href="#" class="link" id=${`sort-${field}`} @click.prevent=${() => (listBeingSorted.value = isSorting ? null : field)}>${isSorting ? 'Fet' : 'Ordena'}</a>`}
			</div>
			<div class=${`list list-strong-ios inset-ios list-dividers-ios sortable ${isSorting ? 'sortable-enabled' : ''}`} data-sortable-move-elements="false">
				<ul id=${`${field}-rows`} @sortable:sort=${event => moveRow(field, event.detail)}>
					${rows.map(rowOf)}
					<li key="add" class="no-sorting"><a href="#" class="list-button" id=${`add-${field}`} @click.prevent=${() => addRow(field)}>${addText}</a></li>
				</ul>
			</div>`;
	};

	const form = () => $h`
		<div key="form">
			<div class="list list-strong-ios inset-ios list-dividers-ios">
				<ul>
					<li class="item-content item-input">
						<div class="item-inner">
							<div class="item-title item-label">Nom</div>
							<div class="item-input-wrap"><input id="recipe-title" type="text" maxlength="100" value=${atOpening.title} placeholder="Truita de patates" @input=${event => change('title', event.target.value)} /></div>
						</div>
					</li>
					${servingsRow($h, typed.value.servings, servings => change('servings', servings))}
				</ul>
			</div>
			${pictureFields()}
			${sortableRows({ field: 'ingredients', title: 'Ingredients', addText: 'Afegeix un ingredient', rowOf: ingredientRow })}
			${sortableRows({ field: 'steps', title: 'Preparació', addText: 'Afegeix un pas', rowOf: stepRow })}
		</div>`;

	return () => $h`
		<div class="popup" id="recipe-form">
			<div class="view">
				<div class="page">
					<div class=${navbarClass}>
						<div class="navbar-bg"></div>
						<div class="navbar-inner">
							<div class="left">
								<a href="#" class="link" id="recipe-cancel" aria-label="Cancel·la" @click.prevent=${cancel}>
									<span class="if-not-md">Cancel·la</span>
									<i class="icon material-icons md-only">close</i>
								</a>
							</div>
							<div class="title">${props.recipe ? 'Edita' : 'Recepta nova'}</div>
							${!removed && $h`<div class="right"><a href="#" class=${saveClass(canSave())} id="recipe-save" @click.prevent=${save}><b>Desa</b></a></div>`}
						</div>
					</div>
					<div class="page-content">
						${removed ? goneScreen($h) : form()}
					</div>
				</div>
			</div>
		</div>`;
}
