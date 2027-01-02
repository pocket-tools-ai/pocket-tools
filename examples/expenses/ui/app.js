import { manifest, readOnly } from './__api.js';
import { shownDay, today } from './days.js';
import { avatarOf, introduceMyself, myId, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import {
	confirmDestructive,
	confirmDiscard,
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
import { centsFrom, shownMoney, splitEqually, typedMoney } from './money.js';
import { inOrder, nameInList, nameWithoutTool, personByName, whatIsOwed, whatWasPaid, whoPaid } from './people.js';

const { name } = await manifest();
document.title = name;

// ---- What is owed, and what was spent ----

function byDay(entries) {
	const days = new Map();
	// The last one written goes first.
	for (const entry of [...entries].reverse()) days.set(entry.day, [...(days.get(entry.day) ?? []), entry]);
	return [...days].sort(([a], [b]) => b.localeCompare(a));
}

async function Overview(props, context) {
	const { $h, $f7, $theme } = context;
	const ledger = await follow(context, 'ledger');
	const debts = await follow(context, 'debts');
	const everyone = await follow(context, 'everyone');

	const askToSettle = (people, debt) => {
		const markAsPaid = () => write('add-payment', { ...debt, day: today() });
		$f7.dialog
			.create({
				title: 'Ja està pagat?',
				text: `${escaped(whatIsOwed(people, debt))}. Quedarà apuntat com a pagat.`,
				buttons: [{ text: 'Cancel·la' }, { text: 'Salda', onClick: markAsPaid }],
			})
			.open();
	};

	const askIfItIsMe = nameWritten =>
		$f7.dialog
			.create({
				title: `Ets ${escaped(nameWritten)}?`,
				text: 'Tot el que hi ha apuntat amb aquest nom serà teu. No es pot desfer.',
				buttons: [
					{ text: 'Cancel·la' },
					{ text: 'Soc jo', onClick: () => write('claim-name', { name: nameWritten }) },
				],
			})
			.open();

	const myBalance = balance => $h`
		<div class="block text-align-center" id="balance">
			${balance === 0 ? 'Estàs en paus' : balance < 0 ? 'Has de pagar' : 'T’han de pagar'}
			<strong>${shownMoney(Math.abs(balance))}</strong>
		</div>`;

	// Whoever was written down by name before having the tool. Last for those
	// already in some expense, who may have added one before saying it.
	const namesToClaim = names => $h`
		<div class="block-title">Ets algú d’aquests?</div>
		<div class="list list-strong inset list-dividers-ios"><ul id="names-to-claim">
			${names.map(nameWritten => $h`
				<li key=${nameWritten}><a href="#" class="list-button" @click.prevent=${() => askIfItIsMe(nameWritten)}>${nameWritten}</a></li>`)}
		</ul></div>`;

	const debtRow = (people, debt) => $h`
		<li key=${`${debt.from} ${debt.to}`}>
			<a href="#" class="item-link item-content no-chevron" @click.prevent=${() => askToSettle(people, debt)}>
				<div class="item-media">${avatarOf($h, people, debt.from)}</div>
				<div class="item-inner">
					<div class="item-title">${whatIsOwed(people, debt)}</div>
					<div class="item-after margin-left-half text-color-primary">Salda</div>
				</div>
			</a>
		</li>`;

	const entryRow = (people, entry) => $h`
		<li key=${entry.hash}>
			<a href=${`/entry/${entry.hash}/`} class="item-link item-content">
				<div class="item-media">${avatarOf($h, people, entry.isExpense ? entry.payer : entry.from)}</div>
				<div class="item-inner">
					<div class="item-title">
						${entry.isExpense ? entry.title : whatWasPaid(people, entry)}
						<div class="item-footer">${entry.isExpense ? whoPaid(people, entry.payer) : 'Pagament'}</div>
					</div>
					<div class="item-after">${shownMoney(entry.amount)}</div>
				</div>
			</a>
		</li>`;

	const overview = () => {
		const { entries } = ledger.value;
		const people = everyone.value;
		const { balances } = debts.value;
		const isMine = ({ from, to }) => from === myId || to === myId;
		const payments = [...debts.value.payments].sort((a, b) => isMine(b) - isMine(a));
		const isInSome = myId in balances;
		const hasClaimedOne = Object.values(ledger.value.owners).includes(myId);
		const names = Object.keys(balances).map(nameWithoutTool).filter(Boolean);
		const mayClaim = !readOnly && !hasClaimedOne && names.length > 0;
		return $h`
			<div key="overview">
				${isInSome && myBalance(balances[myId])}
				${!isInSome && mayClaim && namesToClaim(names)}
				${payments.length > 0 && $h`
					<div class="block-title">Per quedar en paus</div>
					<div class="list list-strong inset list-dividers-ios"><ul id="debts">${payments.map(debt => debtRow(people, debt))}</ul></div>`}
				<div id="entries">
					${byDay(entries).map(([day, ofDay]) => $h`
						<div key=${day}>
							<div class="block-title">${shownDay(day)}</div>
							<div class=${`list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul>${ofDay.map(entry => entryRow(people, entry))}</ul></div>
						</div>`)}
				</div>
				${isInSome && mayClaim && namesToClaim(names)}
			</div>`;
	};

	return () => $h`
		<div class="page" data-name="overview">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="/entry/new/" class="link icon-only" id="add-button" aria-label="Afegeix"><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="/entry/new/" id="add-button" aria-label="Afegeix"><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				${ledger.value.entries.length > 0
					? overview()
					: emptyScreen($h, { id: 'empty', iosIcon: 'money_euro_circle', mdIcon: 'receipt_long', text: readOnly ? 'Encara no hi ha cap despesa.' : 'Encara no hi ha cap despesa. Toca + per apuntar-hi la primera.' })}
			</div>
		</div>`;
}

// ---- One expense, or one payment ----

async function EntryDetails(props, context) {
	const { $h, $theme } = context;
	const ledger = await follow(context, 'ledger');
	const everyone = await follow(context, 'everyone');

	const askToRemove = (entry, title) =>
		confirmDestructive({
			title: 'Esborrar-ho?',
			text: `«${escaped(title)}» deixarà de comptar per a tothom.`,
			action: 'Esborra',
			onConfirm: async () => {
				if (await write('remove-entry', { entry: entry.hash })) leaveIfStillHere(context);
			},
		});

	const detail = (id, iosIcon, mdIcon, text) => $h`
		<li key=${id}>
			<div class="item-content">
				<div class="item-media">${$theme.ios ? $h`<i class="icon f7-icons">${iosIcon}</i>` : $h`<i class="icon material-icons">${mdIcon}</i>`}</div>
				<div class="item-inner"><div class="item-title" id=${id}>${text}</div></div>
			</div>
		</li>`;

	const share = (people, person, amount) => $h`
		<li key=${person}>
			<div class="item-content">
				<div class="item-media">${avatarOf($h, people, person)}</div>
				<div class="item-inner">
					<div class="item-title">${nameInList(people, person)}</div>
					<div class="item-after">${shownMoney(amount)}</div>
				</div>
			</div>
		</li>`;

	return () => {
		const entry = ledger.value.entries.find(({ hash }) => hash === props.entry);
		const people = everyone.value;
		const title = entry && (entry.isExpense ? entry.title : whatWasPaid(people, entry));
		const editAddress = entry?.isExpense && `/entry/${entry.hash}/edit/`;
		return $h`
		<div class="page" data-name="entry">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${title}</div>
					${entry &&
					!readOnly &&
					($theme.md || editAddress) &&
					$h`<div class="right">
						${editAddress &&
						($theme.ios
							? $h`<a href=${editAddress} class="link" id="entry-edit">Edita</a>`
							: $h`<a href=${editAddress} class="link icon-only" id="entry-edit" aria-label="Edita"><i class="icon material-icons">edit</i></a>`)}
						${$theme.md && $h`<a href="#" class="link icon-only" id="entry-remove" aria-label="Esborra" @click.prevent=${() => askToRemove(entry, title)}><i class="icon material-icons">delete</i></a>`}
					</div>`}
				</div>
			</div>
			<div class="page-content">
				${entry
					? $h`<div key="details">
						<div class="block-title block-title-large detail-title" id="entry-title">${title}</div>
						<div class="list list-strong inset list-dividers-ios"><ul>
							${detail('entry-amount', 'money_euro', 'euro', shownMoney(entry.amount))}
							${entry.isExpense && detail('entry-payer', 'person', 'person', whoPaid(people, entry.payer))}
							${detail('entry-day', 'calendar', 'event', shownDay(entry.day))}
						</ul></div>
						${entry.isExpense &&
						$h`<div class="block-title">Què toca a cadascú</div>
						<div class="list list-strong inset list-dividers-ios"><ul id="shares">
							${inOrder(people).filter(person => person in entry.shares).map(person => share(people, person, entry.shares[person]))}
						</ul></div>`}
						${$theme.ios &&
						!readOnly &&
						$h`<div class="list list-strong inset"><ul>
							<li><a href="#" class="list-button color-red" id="entry-remove" @click.prevent=${() => askToRemove(entry, title)}>Esborra</a></li>
						</ul></div>`}
					</div>`
					: emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Això ja no hi és: algú ho ha esborrat.' })}
			</div>
		</div>`;
	};
}

// ---- Adding and editing an expense: one popup, with its own address ----

const FIELDS = ['title', 'amount', 'payer', 'day', 'among'];

async function ExpensePopup(props, context) {
	const { $h, $f7, $f7router, $ref, $onBeforeUnmount } = context;
	const ledger = await follow(context, 'ledger');
	const everyone = await follow(context, 'everyone');
	const current = () => ledger.value.entries.find(({ hash, isExpense }) => isExpense && hash === props.entry);
	const removed = props.entry && !current();

	// Who takes part without the tool is only written with the expense.
	const namesAdded = $ref([]);
	const whoIs = person => ledger.value.owners[person] ?? person;
	const withThoseAdded = () => {
		const { me, profiles } = everyone.value;
		const added = namesAdded.value.map(nameAdded => [whoIs(personByName(nameAdded)), { name: nameAdded }]);
		return { me, profiles: { ...Object.fromEntries(added), ...profiles } };
	};

	// Worked out once: a redraw must never write over what is being typed.
	const { title, amount, payer, day, shares } = current() ?? { title: '', payer: myId, day: today(), shares: everyone.value.profiles };
	const atOpening = { title, amount: amount ? typedMoney(amount) : '', payer, day, among: Object.keys(shares).sort() };
	const draft = $ref(atOpening);
	const saving = $ref(false);
	const change = changes => (draft.value = { ...draft.value, ...changes });

	// Someone written by name may say who they are while this is open.
	const peopleNow = () => ({ payer: whoIs(draft.value.payer), among: [...new Set(draft.value.among.map(whoIs))].sort() });

	const fieldsChanged = () => FIELDS.filter(field => String(draft.value[field]) !== String(atOpening[field]));
	const amountProblem = () => draft.value.amount.trim() && !centsFrom(draft.value.amount) && 'Escriu un import, com ara 12,50';
	const canSave = () => {
		const { title, amount, day, among } = draft.value;
		return title.trim() && centsFrom(amount) && day && among.length > 0 && !saving.value;
	};

	const include = (person, isIncluded) => {
		const others = peopleNow().among.filter(other => other !== person);
		change({ among: isIncluded ? [...others, person].sort() : others });
	};

	const askForSomeone = () =>
		$f7.dialog.prompt('Per a qui no té aquesta eina.', 'Com es diu?', typed => {
			const nameAdded = typed.trim().replace(/\s+/g, ' ').slice(0, 40).trim();
			if (!nameAdded) return;
			const isSameName = ([, { name }]) => name.toLowerCase() === nameAdded.toLowerCase();
			const [alreadyHere] = Object.entries(withThoseAdded().profiles).find(isSameName) ?? [];
			if (!alreadyHere) namesAdded.value = [...namesAdded.value, nameAdded];
			include(alreadyHere ?? personByName(nameAdded), true);
		});

	// Once: cancelling while it is being saved asks for both, and the second
	// would close the page behind.
	let left = false;
	const leave = () => {
		if (!left) $f7router.back();
		left = true;
	};
	$onBeforeUnmount(() => (left = true));

	const writeExpense = async () => {
		const expense = { ...draft.value, ...peopleNow(), title: draft.value.title.trim(), amount: centsFrom(draft.value.amount) };
		// The others have to know who paid.
		if (!props.entry) return (await introduceMyself()) && write('write-expense', expense);
		const changes = Object.fromEntries(fieldsChanged().map(field => [field, expense[field]]));
		return write('edit-expense', { expense: props.entry, ...changes });
	};

	const save = async () => {
		if (!canSave()) return;
		if (props.entry && !current()) return toast('Algú ho ha esborrat mentre ho editaves');
		if (props.entry && fieldsChanged().length === 0) return leave();
		saving.value = true;
		const saved = await writeExpense();
		saving.value = false;
		if (saved) leave();
	};

	const cancel = () => {
		if (removed || fieldsChanged().length === 0) return leave();
		confirmDiscard(leave);
	};

	const field = (id, label, control, problem) => $h`
		<li class=${`item-content item-input ${problem ? 'item-input-with-error-message item-input-invalid' : ''}`}>
			<div class="item-inner">
				<div class="item-title item-label">${label}</div>
				<div class=${`item-input-wrap ${id === 'expense-payer' ? 'input-dropdown-wrap' : ''}`}>
					${control}
					${problem && $h`<div class="item-input-error-message">${problem}</div>`}
				</div>
			</div>
		</li>`;

	const form = () => {
		const people = withThoseAdded();
		const { among, payer } = peopleNow();
		const shareOf = new Map(splitEqually(centsFrom(draft.value.amount) ?? 0, among));
		return $h`
			<div key="form">
				<form class="list list-strong-ios inset-ios list-dividers-ios" @submit.prevent=${save}><ul>
					${field('expense-title', 'Què', $h`<input id="expense-title" type="text" maxlength="200" placeholder="Sopar" value=${atOpening.title} @input=${event => change({ title: event.target.value })} />`)}
					${field('expense-amount', 'Import, en euros', $h`<input id="expense-amount" type="text" inputmode="decimal" maxlength="20" placeholder="0,00" value=${atOpening.amount} @input=${event => change({ amount: event.target.value })} />`, amountProblem())}
					${field('expense-payer', 'Qui ha pagat', $h`
						<select id="expense-payer" @change=${event => change({ payer: event.target.value })}>
							${inOrder(people).map(person => $h`<option key=${person} value=${person} selected=${person === payer}>${nameInList(people, person)}</option>`)}
						</select>`)}
					${field('expense-day', 'Dia', $h`<input id="expense-day" type="date" value=${atOpening.day} @input=${event => change({ day: event.target.value })} />`)}
				</ul></form>
				<div class="block-title">Entre qui es reparteix</div>
				<div class="list list-strong-ios inset-ios list-dividers-ios"><ul id="among">
					${inOrder(people).map(person => $h`
						<li key=${person}>
							<label class="item-checkbox item-checkbox-icon-start item-content">
								<input type="checkbox" checked=${among.includes(person)} @change=${event => include(person, event.target.checked)} />
								<i class="icon icon-checkbox"></i>
								<div class="item-media">${avatarOf($h, people, person)}</div>
								<div class="item-inner">
									<div class="item-title">${nameInList(people, person)}</div>
									<div class="item-after">${shareOf.get(person) > 0 && shownMoney(shareOf.get(person))}</div>
								</div>
							</label>
						</li>`)}
					<li key="add-someone"><a href="#" class="list-button" id="add-someone" @click.prevent=${askForSomeone}>Afegeix algú</a></li>
				</ul></div>
				${among.length === 0 && $h`<div class="block-footer" id="nobody">Tria almenys una persona.</div>`}
			</div>`;
	};

	return () => $h`
		<div class="popup" id="expense-popup">
			<div class="view">
				<div class="page">
					<div class=${navbarClass}>
						<div class="navbar-bg"></div>
						<div class="navbar-inner">
							<div class="left">
								<a href="#" class="link" id="expense-cancel" aria-label="Cancel·la" @click.prevent=${cancel}>
									<span class="if-not-md">Cancel·la</span>
									<i class="icon material-icons md-only">close</i>
								</a>
							</div>
							<div class="title">${props.entry ? 'Edita' : 'Despesa nova'}</div>
							${!removed &&
							$h`<div class="right">
								<a href="#" class=${saveClass(canSave())} id="expense-save" @click.prevent=${save}><b>Desa</b></a>
							</div>`}
						</div>
					</div>
					<div class="page-content">
						${removed
							? emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Això ja no hi és: algú ho ha esborrat.' })
							: form()}
					</div>
				</div>
			</div>
		</div>`;
}

startApp({
	colors: { primary: '#6741d9' },
	routes: [
		{ path: '/', component: Overview },
		{ path: '/entry/new/', popup: { component: ExpensePopup } },
		{ path: '/entry/:entry/', component: EntryDetails },
		{ path: '/entry/:entry/edit/', popup: { component: ExpensePopup } },
	],
});

refreshMyProfile();
