import { shortDay } from './days.js';
import { habitWith, redrawWithHabits } from './habits.js';
import { daysText, lastWeeks } from './progress.js';

const WEEKS = 8;

/** On how many days of each of the last weeks it was done. `props.habit` is its hash. */
export function WeeksChart(props, context) {
	const { $h, $f7, $el, $onMounted, $onUpdated, $onBeforeUnmount } = context;
	redrawWithHabits(context);

	const chartOf = habit => {
		const weeks = lastWeeks(habit, WEEKS);
		return {
			datasets: [
				{ color: 'var(--f7-theme-color)', values: weeks.map(({ daysDone }) => daysDone) },
				// The rest of the week over it, so that the height is always seven days.
				{ color: 'rgba(var(--f7-theme-color-rgb), 0.15)', values: weeks.map(({ daysDone }) => 7 - daysDone) },
			],
			axisLabels: weeks.map(({ monday }) => shortDay(monday)),
			formatTooltip: ({ index }) => `Setmana del ${shortDay(weeks[index].monday)}: ${daysText(weeks[index].daysDone)}`,
		};
	};

	// Framework7's chart draws itself: it is told what changed, here.
	let chart;
	$onMounted(() => {
		chart = $f7.areaChart.create({ el: $el.value[0], height: 200, axis: true, maxAxisLabels: 4, tooltip: true, ...chartOf(habitWith(props.habit)) });
	});
	$onUpdated(() => {
		const habit = habitWith(props.habit);
		if (habit) chart.update(chartOf(habit));
	});
	$onBeforeUnmount(() => chart?.destroy());

	return () => $h`<div class="area-chart" id="weeks-chart"></div>`;
}
