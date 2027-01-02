import { get, manifest, mutate, query, readOnly } from './__api.js';
import { amountText, ingredientsFor } from './amounts.js';
import { atHomeOf } from './at-home.js';
import { goneScreen } from './gone-screen.js';
import { bringInFromTheOriginal } from './lib/from-the-original.js';
import { follow } from './lib/queries.js';
import {
	confirmDestructive,
	detailNavbarClass,
	emptyScreen,
	escaped,
	firstNavbarClass,
	leaveIfStillHere,
	navbarClass,
	saveClass,
	startApp,
	toast,
	write,
} from './lib/screens.js';
import { pictureOf } from './pictures.js';
import { RecipeForm } from './recipe-form.js';
import { byTitle, hasInTitleOrIngredients, peopleText } from './recipes.js';
import { servingsRow } from './servings.js';

const { name } = await manifest();
document.title = name;

// ---- All the recipes ----

async function RecipeList(props, context) {
	const { $h, $ref, $theme } = context;
	const recipes = await follow(context, 'all-recipes');
	const searched = $ref('');

	const recipeRow = recipe => $h`
		<li key=${recipe.hash}>
			<a href=${`/recipe/${recipe.hash}/`} class="item-link item-content">
				<div class="item-media">${pictureOf($h, recipe.picture)}</div>
				<div class="item-inner">
					<div class="item-title-row"><div class="item-title">${recipe.title}</div></div>
					<div class="item-subtitle">${peopleText(recipe.servings)}</div>
					<div class="item-text">${recipe.ingredients.map(ingredient => ingredient.name).join(', ')}</div>
				</div>
			</a>
		</li>`;

	const emptyBook = () =>
		emptyScreen($h, { id: 'empty', iosIcon: 'book', mdIcon: 'menu_book', text: readOnly ? 'Encara no hi ha cap recepta.' : 'Encara no hi ha cap recepta. Toca + per escriure la primera.' });

	const foundRecipes = () => {
		const found = recipes.value.filter(recipe => hasInTitleOrIngredients(recipe, searched.value)).sort(byTitle);
		return found.length > 0
			? $h`<div key="recipes" class=${`list media-list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul id="recipes">${found.map(recipeRow)}</ul></div>`
			: emptyScreen($h, { id: 'not-found', iosIcon: 'search', mdIcon: 'search', text: `Cap recepta no té «${searched.value}».` });
	};

	return () => $h`
		<div class="page" data-name="recipes">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="/recipe/new/" class="link icon-only" id="add-button" aria-label="Afegeix"><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="/recipe/new/" id="add-button" aria-label="Afegeix"><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				<!-- Always there, for Framework7 starts it as the page opens. -->
				<div class=${`padding-horizontal ${recipes.value.length > 0 ? '' : 'display-none'}`}>
					<form class="searchbar searchbar-inline searchbar-init" data-custom-search="true" data-backdrop="false"
						@submit.prevent=${() => {}} @searchbar:search=${event => (searched.value = event.detail.query)}>
						<div class="searchbar-inner">
							<div class="searchbar-input-wrap">
								<input type="search" id="search" placeholder="Recepta o ingredient" aria-label="Cerca" />
								<i class="searchbar-icon"></i>
								<span class="input-clear-button"></span>
							</div>
						</div>
					</form>
				</div>
				${recipes.value.length > 0 ? foundRecipes() : emptyBook()}
			</div>
		</div>`;
}

// ---- One recipe ----

async function Recipe(props, context) {
	const { $h, $ref, $theme } = context;
	const recipes = await follow(context, 'all-recipes');
	// Only on this screen: the recipe stays for as many as it was written.
	const chosenServings = $ref(null);
	const atHome = $ref(null);
	const isAsking = $ref(false);

	const askAtHome = async () => {
		isAsking.value = true;
		try {
			const answer = await get(query('at-home'));
			if (answer.tools.length > 0) atHome.value = answer;
			else toast('Cap altra eina no ha dit què tens a casa');
		} catch (error) {
			console.warn(error);
			toast('No s’ha pogut saber què tens a casa');
		}
		isAsking.value = false;
	};

	const askToRemove = recipe =>
		confirmDestructive({
			title: 'Esborrar la recepta?',
			text: `«${escaped(recipe.title)}» desapareixerà per a tothom.`,
			action: 'Esborra',
			onConfirm: async () => {
				if (await write('remove-recipe', { recipe: recipe.hash })) leaveIfStillHere(context);
			},
		});

	const markOf = isEnough =>
		$theme.ios
			? $h`<i class=${`icon f7-icons ${isEnough ? 'text-color-green' : ''}`} aria-label=${isEnough ? 'En tens' : 'Falta'}>${isEnough ? 'checkmark_circle_fill' : 'cart'}</i>`
			: $h`<i class=${`icon material-icons ${isEnough ? 'text-color-green' : ''}`} aria-label=${isEnough ? 'En tens' : 'Falta'}>${isEnough ? 'check_circle' : 'shopping_cart'}</i>`;

	const ingredientRow = (ingredient, index) => {
		const found = atHome.value && atHomeOf(ingredient, atHome.value.items);
		return $h`
			<li key=${`ingredient-${index}`}>
				<div class="item-content">
					${atHome.value && $h`<div class="item-media">${markOf(found?.isEnough)}</div>`}
					<div class="item-inner">
						<div class="item-title">
							${ingredient.name}
							${found && $h`<div class="item-footer">${found.isEnough ? 'A casa:' : 'A casa només:'} ${found.text}</div>`}
						</div>
						<div class="item-after">${amountText(ingredient)}</div>
					</div>
				</div>
			</li>`;
	};

	const stepRow = (step, index) => $h`
		<li key=${`step-${index}`}>
			<div class="item-content">
				<div class="item-media align-self-flex-start text-color-primary"><b>${index + 1}</b></div>
				<div class="item-inner"><div class="item-title align-self-flex-start typed">${step}</div></div>
			</div>
		</li>`;

	const otherTools = (recipe, servings) => {
		const shopping = { href: `/recipe/${recipe.hash}/shopping/`, props: { servings, athome: atHome.value } };
		return $theme.ios
			? $h`<div class="list list-strong inset list-dividers-ios"><ul>
				<li><a href="#" class=${`list-button ${isAsking.value ? 'disabled' : ''}`} id="ask-at-home" @click.prevent=${askAtHome}>Què tinc a casa?</a></li>
				<li><a href=${shopping.href} routeProps=${shopping.props} class="list-button" id="shop">Afegeix a la compra</a></li>
			</ul></div>`
			: $h`<div class="block grid grid-cols-2 grid-gap">
				<a href="#" class=${`button button-tonal button-round ${isAsking.value ? 'disabled' : ''}`} id="ask-at-home" @click.prevent=${askAtHome}>Què tinc a casa?</a>
				<a href=${shopping.href} routeProps=${shopping.props} class="button button-tonal button-round" id="shop">Afegeix a la compra</a>
			</div>`;
	};

	const details = recipe => {
		const servings = chosenServings.value ?? recipe.servings;
		return $h`<div key="details">
			<div class="block-title block-title-large detail-title" id="recipe-name">${recipe.title}</div>
			${recipe.picture && $h`<div class="block">${pictureOf($h, recipe.picture)}</div>`}
			<div class="list list-strong inset"><ul>${servingsRow($h, servings, chosen => (chosenServings.value = chosen))}</ul></div>
			${recipe.ingredients.length > 0 &&
			$h`<div class="block-title">Ingredients</div>
			<div class="list list-strong inset list-dividers-ios"><ul id="ingredients">${ingredientsFor(servings, recipe).map(ingredientRow)}</ul></div>
			${atHome.value && $h`<div class="block-footer padding-horizontal" id="at-home-from">Segons ${atHome.value.tools.join(', ')}</div>`}
			${!readOnly && otherTools(recipe, servings)}`}
			${recipe.steps.length > 0 &&
			$h`<div class="block-title">Preparació</div>
			<div class="list list-strong inset list-dividers-ios"><ul id="steps">${recipe.steps.map(stepRow)}</ul></div>`}
			${$theme.ios &&
			!readOnly &&
			$h`<div class="list list-strong inset"><ul>
				<li><a href="#" class="list-button color-red" id="recipe-remove" @click.prevent=${() => askToRemove(recipe)}>Esborra la recepta</a></li>
			</ul></div>`}
		</div>`;
	};

	return () => {
		const recipe = recipes.value.find(({ hash }) => hash === props.recipe);
		return $h`
		<div class="page" data-name="recipe">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${recipe?.title}</div>
					${recipe &&
					!readOnly &&
					$h`<div class="right">
						${$theme.ios
							? $h`<a href=${`/recipe/${recipe.hash}/edit/`} class="link" id="recipe-edit">Edita</a>`
							: $h`<a href=${`/recipe/${recipe.hash}/edit/`} class="link icon-only" id="recipe-edit" aria-label="Edita"><i class="icon material-icons">edit</i></a>
								<a href="#" class="link icon-only" id="recipe-remove" aria-label="Esborra" @click.prevent=${() => askToRemove(recipe)}><i class="icon material-icons">delete</i></a>`}
					</div>`}
				</div>
			</div>
			<div class="page-content">${recipe ? details(recipe) : goneScreen($h)}</div>
		</div>`;
	};
}

// ---- What of it to add to the shopping list, in another tool ----

async function Shopping(props, context) {
	const { $h, $f7router, $ref, $theme, $onBeforeUnmount } = context;
	const recipes = await follow(context, 'all-recipes');
	const recipe = recipes.value.find(({ hash }) => hash === props.recipe);
	// Its link opens it with neither.
	const { servings = recipe?.servings, athome: atHome } = props;
	// As they were on opening: what is ticked must not become something else if someone edits the recipe.
	const ingredients = recipe ? ingredientsFor(servings, recipe) : [];
	const isMissing = ingredient => !atHome || !atHomeOf(ingredient, atHome.items)?.isEnough;
	const chosen = $ref(ingredients.filter(isMissing));
	const isAdding = $ref(false);
	const canAdd = () => chosen.value.length > 0 && !isAdding.value;

	let left = false;
	const leave = () => {
		if (!left) $f7router.back();
		left = true;
	};
	$onBeforeUnmount(() => (left = true));

	const choose = (ingredient, isChosen) =>
		(chosen.value = ingredients.filter(one => (one === ingredient ? isChosen : chosen.value.includes(one))));

	const add = async () => {
		if (!canAdd()) return;
		isAdding.value = true;
		try {
			await mutate('add-to-shopping-list', { ingredients: chosen.value.map(one => [one.name, amountText(one)].filter(Boolean).join(', ')) });
			toast('Afegit a la compra');
			leave();
		} catch (error) {
			console.warn(error);
			toast('No s’ha pogut afegir a cap llista');
		}
		isAdding.value = false;
	};

	const ingredientRow = (ingredient, index) => $h`
		<li key=${`ingredient-${index}`}>
			<label class="item-checkbox item-checkbox-icon-start item-content">
				<input type="checkbox" checked=${chosen.value.includes(ingredient)} @change=${event => choose(ingredient, event.target.checked)} />
				<i class="icon icon-checkbox"></i>
				<div class="item-inner">
					<div class="item-title">${ingredient.name}</div>
					<div class="item-after">${amountText(ingredient)}</div>
				</div>
			</label>
		</li>`;

	return () => $h`
		<div class="popup" id="shopping">
			<div class="view">
				<div class="page">
					<div class=${navbarClass}>
						<div class="navbar-bg"></div>
						<div class="navbar-inner">
							<div class="left">
								<a href="#" class="link" id="shopping-cancel" aria-label="Cancel·la" @click.prevent=${leave}>
									${$theme.ios ? 'Cancel·la' : $h`<i class="icon material-icons">close</i>`}
								</a>
							</div>
							<div class="title">Compra</div>
							${recipe && $h`<div class="right"><a href="#" class=${saveClass(canAdd())} id="shopping-add" @click.prevent=${add}><b>Afegeix</b></a></div>`}
						</div>
					</div>
					<div class="page-content">
						${recipe
							? $h`<div key="chosen">
								<div class="block-title">Per a ${peopleText(servings)}</div>
								<div class="list list-strong-ios inset-ios list-dividers-ios"><ul>${ingredients.map(ingredientRow)}</ul></div>
							</div>`
							: goneScreen($h)}
					</div>
				</div>
			</div>
		</div>`;
}

startApp({
	colors: { primary: '#d9480f' },
	routes: [
		{ path: '/', component: RecipeList },
		{ path: '/recipe/new/', popup: { component: RecipeForm } },
		{ path: '/recipe/:recipe/', component: Recipe },
		{ path: '/recipe/:recipe/edit/', popup: { component: RecipeForm } },
		{ path: '/recipe/:recipe/shopping/', popup: { component: Shopping } },
	],
});

bringInFromTheOriginal();
