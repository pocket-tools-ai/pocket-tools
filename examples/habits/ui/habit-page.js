import { WEEKDAYS, today } from './days.js';
import { dayButtons } from './day-buttons.js';
import { HabitMonth } from './habit-month.js';
import { changeHabit, habitWith, isWeekdayPlanned, redrawWithHabits } from './habits.js';
import { confirmDestructive, detailNavbarClass, emptyScreen, escaped, leaveIfStillHere, toast } from './lib/screens.js';
import { daysText, streaksOf } from './progress.js';
import { WeeksChart } from './weeks-chart.js';

export function HabitPage(props, context) {
	const { $h, $f7, $el, $on, $theme, $onMounted, $onUpdated } = context;
	redrawWithHabits(context);
	const habitNow = () => habitWith(props.habit);

	// Touching the name is enough to change it, and leaving it saves it. The field
	// is filled here and not as it is drawn, so that no redraw writes over what is
	// being typed.
	const nameField = () => $el.value?.[0]?.querySelector('#habit-name');
	let isNameUnsaved = false;
	const showName = () => {
		const field = nameField();
		if (!field || !habitNow()) return;
		if (!isNameUnsaved && field.value !== habitNow().name) field.value = habitNow().name;
		$f7.input.resizeTextarea(field);
	};
	$onMounted(showName);
	$onUpdated(showName);

	// Pasted, it may come in several lines.
	const nameIn = field => field.value.trim().replace(/\s+/g, ' ');
	const rememberNameIsUnsaved = () => (isNameUnsaved = true);
	const saveName = async () => {
		const field = nameField();
		const habit = habitNow();
		if (!field || !habit || !isNameUnsaved) return;
		const typed = nameIn(field);
		if (!typed || typed === habit.name) {
			isNameUnsaved = false;
			return showName();
		}
		if (!(await changeHabit(habit, 'edit-habit', { name: typed })) || nameIn(field) !== typed) return;
		// The habit may not have it yet: from here on, what comes back fills it.
		isNameUnsaved = false;
		field.value = typed;
	};
	const leaveOnEnter = event => {
		if (event.key !== 'Enter' || event.isComposing) return;
		event.preventDefault();
		event.target.blur();
	};
	// Going back may take the field away before it loses the focus.
	$on('pageBeforeOut', saveName);

	const planOrUnplan = weekday => {
		const habit = habitNow();
		const planned = WEEKDAYS.filter(one => isWeekdayPlanned(habit, one.weekday, today()));
		const isPlanned = planned.some(one => one.weekday === weekday);
		if (isPlanned && planned.length === 1) return toast('Cal almenys un dia');
		changeHabit(habit, 'plan-weekday', { weekday, planned: !isPlanned, from: today() });
	};

	const archiveOrBringBack = async habit => {
		if (await changeHabit(habit, 'edit-habit', { archived: !habit.isArchived })) leaveIfStillHere(context);
	};
	const askToRemove = habit =>
		confirmDestructive({
			title: 'Esborrar l’hàbit?',
			text: `Es perdran tots els dies de «${escaped(habit.name)}».`,
			action: 'Esborra',
			onConfirm: async () => {
				if (await changeHabit(habit, 'remove-habit')) leaveIfStillHere(context);
			},
		});

	const streak = (id, title, days) => $h`
		<li><div class="item-content"><div class="item-inner">
			<div class="item-title">${title}</div>
			<div class="item-after" id=${id}>${daysText(days)}</div>
		</div></div></li>`;

	const details = habit => {
		const { current, best } = streaksOf(habit);
		return $h`
		<div key="details">
			<div class="block-title block-title-large detail-title input">
				<textarea class="resizable" id="habit-name" rows="1" maxlength="100" enterkeyhint="done" aria-label="Nom de l’hàbit"
					@input=${rememberNameIsUnsaved} @keydown=${leaveOnEnter} @blur=${saveName}></textarea>
			</div>
			<div class="list list-strong inset list-dividers-ios"><ul>
				${streak('current-streak', 'Ratxa actual', current)}
				${streak('best-streak', 'Millor ratxa', best)}
			</ul></div>
			<${HabitMonth} habit=${habit.hash} />
			<div class="block-title">Dies per setmana</div>
			<div class="card"><div class="card-content card-content-padding"><${WeeksChart} habit=${habit.hash} /></div></div>
			<div class="block-title">Quins dies</div>
			<div class="card" id="weekdays">
				${dayButtons($h, WEEKDAYS.map(({ weekday, short, name }) => ({ key: weekday, text: short, label: name, isOn: isWeekdayPlanned(habit, weekday, today()) })), planOrUnplan)}
			</div>
			${$theme.ios &&
			$h`<div class="list list-strong inset list-dividers-ios"><ul>
				<li><a href="#" class="list-button" id="habit-archive" @click.prevent=${() => archiveOrBringBack(habit)}>${habit.isArchived ? 'Desarxiva' : 'Arxiva'}</a></li>
				<li><a href="#" class="list-button color-red" id="habit-remove" @click.prevent=${() => askToRemove(habit)}>Esborra</a></li>
			</ul></div>`}
		</div>`;
	};

	return () => {
		const habit = habitNow();
		return $h`
		<div class="page" data-name="habit">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${habit?.name}</div>
					${habit &&
					$theme.md &&
					$h`<div class="right">
						<a href="#" class="link icon-only" id="habit-archive" aria-label=${habit.isArchived ? 'Desarxiva' : 'Arxiva'} @click.prevent=${() => archiveOrBringBack(habit)}>
							<i class="icon material-icons">${habit.isArchived ? 'unarchive' : 'archive'}</i>
						</a>
						<a href="#" class="link icon-only" id="habit-remove" aria-label="Esborra" @click.prevent=${() => askToRemove(habit)}><i class="icon material-icons">delete</i></a>
					</div>`}
				</div>
			</div>
			<div class="page-content">
				${habit ? details(habit) : emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Aquest hàbit ja no hi és: l’has esborrat.' })}
			</div>
		</div>`;
	};
}
