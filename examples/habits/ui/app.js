import { manifest, readOnly } from './__api.js';
import { WEEKDAYS, daysAfter, longDay, today, weekdayOf } from './days.js';
import { dayButtons } from './day-buttons.js';
import { HabitPage } from './habit-page.js';
import { allHabits, habitWith, isPlannedOn, isWeekdayPlanned, markOrUnmark, redrawWithHabits } from './habits.js';
import { bringInFromTheOriginal } from './lib/from-the-original.js';
import { emptyScreen, firstNavbarClass, startApp } from './lib/screens.js';
import { NewHabit } from './new-habit.js';
import { daysText, streaksOf } from './progress.js';

const { name } = await manifest();
document.title = name;

function plannedText(habit) {
	const planned = WEEKDAYS.filter(({ weekday }) => isWeekdayPlanned(habit, weekday, today()));
	return planned.length === 7 ? 'Cada dia' : planned.map(({ short }) => short).join(', ');
}

function Today(props, context) {
	const { $h, $theme } = context;
	redrawWithHabits(context);

	const checkIcon = isDone =>
		$theme.ios
			? $h`<i class="icon f7-icons" key=${String(isDone)}>${isDone ? 'checkmark_circle_fill' : 'circle'}</i>`
			: $h`<i class="icon material-icons" key=${String(isDone)}>${isDone ? 'check_circle' : 'radio_button_unchecked'}</i>`;

	const streak = ({ current }) =>
		current > 0 &&
		$h`<div class="item-after">
			${$theme.ios ? $h`<i class="icon f7-icons text-color-orange">flame_fill</i>` : $h`<i class="icon material-icons text-color-orange">local_fire_department</i>`}
			${daysText(current)}
		</div>`;

	const lastSevenDays = habit =>
		[-7, -6, -5, -4, -3, -2, -1].map(count => {
			const day = daysAfter(today(), count);
			return {
				key: day,
				text: WEEKDAYS[weekdayOf(day) - 1].short,
				label: `${habit.name}, ${longDay(day)}`,
				isOn: habit.doneDays.has(day),
				isFaint: !isPlannedOn(habit, day),
			};
		});

	const card = habit => {
		// The day on the screen, even if midnight comes before the tap.
		const day = today();
		const isDone = habit.doneDays.has(day);
		return $h`
		<div class="card habit" key=${habit.hash} data-habit=${habit.hash}>
			<div class="list"><ul><li class="item-content">
				<a href="#" role="button" class="link item-media check" aria-label=${`${habit.name}, avui`} aria-pressed=${String(isDone)} @click.prevent=${() => markOrUnmark(habit, day)}>${checkIcon(isDone)}</a>
				<a href=${`/habit/${habit.hash}/`} class="item-inner open-habit">
					<div class="item-title">
						${habit.name}
						<div class="item-footer">${plannedText(habit)}</div>
					</div>
					${streak(streaksOf(habit))}
				</a>
			</li></ul></div>
			${dayButtons($h, lastSevenDays(habit), tapped => markOrUnmark(habitWith(habit.hash), tapped))}
		</div>`;
	};

	const section = (id, title, habits) =>
		habits.length > 0 && $h`<div key=${id} id=${id}><div class="block-title">${title}</div>${habits.map(card)}</div>`;

	const archivedSection = habits =>
		habits.length > 0 &&
		$h`<div key="archived">
			<div class="block-title">Arxivats</div>
			<div class=${`list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul id="archived">
				${habits.map(habit => $h`<li key=${habit.hash}><a href=${`/habit/${habit.hash}/`} class="item-link item-content"><div class="item-inner"><div class="item-title">${habit.name}</div></div></a></li>`)}
			</ul></div>
		</div>`;

	const sections = () => {
		const active = allHabits().filter(habit => !habit.isArchived);
		const ofToday = active.filter(habit => isPlannedOn(habit, today()));
		const doneToday = ofToday.filter(habit => habit.doneDays.has(today()));
		return [
			section('today', `Avui · ${doneToday.length} de ${ofToday.length}`, ofToday),
			section('other-days', 'Altres dies', active.filter(habit => !ofToday.includes(habit))),
			archivedSection(allHabits().filter(habit => habit.isArchived)),
		];
	};

	return () => $h`
		<div class="page" data-name="today">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="/new/" class="link icon-only" id="add-button" aria-label="Afegeix"><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="/new/" id="add-button" aria-label="Afegeix"><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				${allHabits().length > 0
					? sections()
					: emptyScreen($h, { id: 'empty', iosIcon: 'checkmark_circle', mdIcon: 'task_alt', text: readOnly ? 'Els hàbits són privats: per tenir els teus cal l’app.' : 'Encara no tens cap hàbit. Toca + per afegir el primer.' })}
			</div>
		</div>`;
}

startApp({
	colors: { primary: '#0b8a63' },
	// The habits are private: a link to one would open nothing for anyone else.
	routesMeanTheSameToAll: false,
	routes: [
		{ path: '/', component: Today },
		{ path: '/new/', popup: { component: NewHabit } },
		{ path: '/habit/:habit/', component: HabitPage },
	],
});

bringInFromTheOriginal();
