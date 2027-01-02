import { dayOf, monthTitle, startOf, today } from './days.js';
import { habitWith, markOrUnmark, redrawWithHabits } from './habits.js';

/** A month with the days it was done, which a tap marks or unmarks. `props.habit` is its hash. */
export function HabitMonth(props, context) {
	const { $h, $f7, $el, $ref, $onMounted, $onUpdated, $onBeforeUnmount } = context;
	redrawWithHabits(context);
	const month = $ref(today().slice(0, 7));

	// Framework7's calendar draws itself: it is told what changed, here.
	let calendar;
	let drawn;
	const showDoneDays = () => {
		const habit = habitWith(props.habit);
		if (!calendar || !habit) return;
		const doneDays = [...habit.doneDays].sort();
		const toDraw = [today(), ...doneDays].join();
		if (toDraw === drawn) return;
		drawn = toDraw;
		calendar.params.maxDate = startOf(today());
		calendar.setValue(doneDays.map(startOf));
		calendar.update();
	};

	const markTapped = async (_calendar, _element, year, monthIndex, date) => {
		const day = dayOf(new Date(year, monthIndex, date));
		if (await markOrUnmark(habitWith(props.habit), day)) return;
		// The calendar has already changed it by itself.
		drawn = null;
		showDoneDays();
	};

	$onMounted(() => {
		calendar = $f7.calendar.create({
			locale: 'ca',
			containerEl: $el.value.find('.month-days')[0],
			multiple: true,
			toolbar: false,
			firstDay: 1,
			weekendDays: [],
			maxDate: startOf(today()),
		});
		calendar.on('dayClick', markTapped);
		// What it passes is the month being left.
		calendar.on('monthYearChangeStart', ({ currentYear, currentMonth }) => {
			month.value = dayOf(new Date(currentYear, currentMonth, 1)).slice(0, 7);
		});
		showDoneDays();
	});
	$onUpdated(showDoneDays);
	$onBeforeUnmount(() => calendar?.destroy());

	return () => $h`
		<div id="habit-month">
			<div class="display-flex justify-content-space-between align-items-center padding-horizontal">
				<a href="#" class="link icon-only" id="previous" aria-label="Mes anterior" @click.prevent=${() => calendar.prevMonth()}><i class="icon icon-prev"></i></a>
				<strong id="month-title">${monthTitle(month.value)}</strong>
				<a href="#" class=${`link icon-only ${month.value >= today().slice(0, 7) ? 'disabled' : ''}`} id="next" aria-label="Mes següent" @click.prevent=${() => calendar.nextMonth()}><i class="icon icon-next"></i></a>
			</div>
			<div class="month-days"></div>
		</div>`;
}
