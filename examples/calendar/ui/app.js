import { manifest, query, readOnly } from './__api.js';
import { dayOf, longDay, monthTitle, startOf, today } from './days.js';
import { bringInFromTheOriginal } from './lib/from-the-original.js';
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

const { name } = await manifest();
document.title = name;

// What lasts all day goes first.
const byStart = (a, b) => (a.start ?? '').localeCompare(b.start ?? '') || a.title.localeCompare(b.title);

function timesOf({ start, end }) {
	if (!start) return 'Tot el dia';
	return end && end >= start ? `${start} – ${end}` : start;
}

// ---- The month, and the events of the day picked in it ----

async function Month(props, context) {
	const { $h, $f7, $ref, $theme, $onMounted, $onBeforeUnmount } = context;
	const events = await follow(context, 'all-events');
	const picked = $ref(today());
	const month = $ref(picked.value.slice(0, 7));
	// Of the person's other tools. The first time, the app asks which may answer.
	const others = $ref([]);

	let stopFollowingOthers = () => {};
	let gone = false;
	$onBeforeUnmount(() => {
		gone = true;
		stopFollowingOthers();
	});
	async function followOthers() {
		// Only looking, there are no other tools.
		if (readOnly) return;
		const asked = month.value;
		await broughtIn;
		if (gone || asked !== month.value) return;
		stopFollowingOthers();
		// The person's own events are still all here if it fails.
		const ofMonth = query('events-of-others', { from: `${asked}-01`, to: `${asked}-31` }, { onError: console.warn });
		stopFollowingOthers = ofMonth.subscribe(events => (others.value = events));
	}

	const all = () => [...events.value, ...others.value];

	// Framework7's calendar draws itself: it is told what changed, here.
	let calendar;
	let marked = '';
	function markBusyDays() {
		const busy = [...new Set(all().map(event => event.day))].sort();
		if (!calendar || busy.join() === marked) return;
		marked = busy.join();
		calendar.params.events = busy.map(day => ({ date: startOf(day), color: 'var(--f7-theme-color)' }));
		calendar.update();
	}
	$onMounted(() => {
		calendar = $f7.calendar.create({
			locale: 'ca',
			containerEl: '#month',
			value: [startOf(picked.value)],
			toolbar: false,
			firstDay: 1,
			weekendDays: [],
		});
		// After it is made: it calls these while being made, too.
		calendar.on('change', (_calendar, [date]) => (picked.value = dayOf(date)));
		// What it passes is the month being left.
		calendar.on('monthYearChangeStart', ({ currentYear, currentMonth }) => {
			const shown = dayOf(new Date(currentYear, currentMonth, 1)).slice(0, 7);
			if (shown === month.value) return;
			month.value = shown;
			followOthers();
		});
		markBusyDays();
		followOthers();
	});
	context.$onUpdated(markBusyDays);
	$onBeforeUnmount(() => calendar?.destroy());

	const goToToday = () => {
		const date = new Date();
		calendar.setValue([startOf(today())]);
		calendar.setYearMonth(date.getFullYear(), date.getMonth());
	};

	const ownEvent = event => $h`
		<li key=${event.hash}>
			<a href=${`/event/${event.hash}/`} class="item-link item-content">
				<div class="item-inner">
					<div class="item-title">
						${event.title}
						<div class="item-footer">${timesOf(event)}</div>
					</div>
				</div>
			</a>
		</li>`;

	const othersEvent = (event, index) => $h`
		<li key=${`other-${index}`}>
			<div class="item-content">
				<div class="item-inner">
					<div class="item-title">
						${event.title}
						<div class="item-footer">${timesOf(event)}</div>
					</div>
					<div class="item-after">${event.from}</div>
				</div>
			</div>
		</li>`;

	return () => {
		const ofDay = list => list.filter(event => event.day === picked.value).sort(byStart);
		const own = ofDay(events.value);
		const fromOthers = ofDay(others.value);
		const newEvent = `/event/new/${picked.value}/`;
		return $h`
		<div class="page" data-name="month">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					${$theme.ios && $h`<div class="left"><a href="#" class="link" id="today" @click.prevent=${goToToday}>Avui</a></div>`}
					<div class="title">${name}</div>
					<div class="right">
						${$theme.md && $h`<a href="#" class="link icon-only" id="today" aria-label="Avui" @click.prevent=${goToToday}><i class="icon material-icons">today</i></a>`}
						${$theme.ios && $h`<a href=${newEvent} class="link icon-only" id="add-button" aria-label="Afegeix"><i class="icon f7-icons">plus</i></a>`}
					</div>
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href=${newEvent} id="add-button" aria-label="Afegeix"><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				<div class="display-flex justify-content-space-between align-items-center" id="month-bar">
					<a href="#" class="link icon-only" id="previous" aria-label="Mes anterior" @click.prevent=${() => calendar.prevMonth()}><i class="icon icon-prev"></i></a>
					<strong id="month-title">${monthTitle(month.value)}</strong>
					<a href="#" class="link icon-only" id="next" aria-label="Mes següent" @click.prevent=${() => calendar.nextMonth()}><i class="icon icon-next"></i></a>
				</div>
				<div id="month"></div>
				<div class="block-title" id="picked-day">${longDay(picked.value)}</div>
				${own.length + fromOthers.length > 0
					? $h`<div class=${`list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`}><ul id="events">${own.map(ownEvent)}${fromOthers.map(othersEvent)}</ul></div>`
					: $h`<div class="block text-align-center" id="empty">No hi ha res aquest dia.</div>`}
			</div>
		</div>`;
	};
}

// ---- One event ----

async function EventDetails(props, context) {
	const { $h, $theme } = context;
	const events = await follow(context, 'all-events');

	const askToRemove = event =>
		confirmDestructive({
			title: 'Esborrar-ho?',
			text: `«${escaped(event.title)}» desapareixerà per a tothom.`,
			action: 'Esborra',
			onConfirm: async () => {
				if (await write('remove-event', { event: event.hash })) leaveIfStillHere(context);
			},
		});

	const detail = (id, iosIcon, mdIcon, text) => $h`
		<li key=${id}>
			<div class="item-content">
				<div class="item-media">${$theme.ios ? $h`<i class="icon f7-icons">${iosIcon}</i>` : $h`<i class="icon material-icons">${mdIcon}</i>`}</div>
				<div class="item-inner"><div class="item-title" id=${id}>${text}</div></div>
			</div>
		</li>`;

	return () => {
		const event = events.value.find(({ hash }) => hash === props.event);
		return $h`
		<div class="page" data-name="event">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${event?.title}</div>
					${event &&
					!readOnly &&
					$h`<div class="right">
						${$theme.ios
							? $h`<a href=${`/event/${event.hash}/edit/`} class="link" id="event-edit">Edita</a>`
							: $h`<a href=${`/event/${event.hash}/edit/`} class="link icon-only" id="event-edit" aria-label="Edita"><i class="icon material-icons">edit</i></a>
								<a href="#" class="link icon-only" id="event-remove" aria-label="Esborra" @click.prevent=${() => askToRemove(event)}><i class="icon material-icons">delete</i></a>`}
					</div>`}
				</div>
			</div>
			<div class="page-content">
				${event
					? $h`<div key="details">
						<div class="block-title block-title-large detail-title" id="event-name">${event.title}</div>
						<div class="list list-strong inset list-dividers-ios"><ul>
							${detail('event-date', 'calendar', 'event', longDay(event.day))}
							${detail('event-times', 'clock', 'schedule', timesOf(event))}
						</ul></div>
						${$theme.ios &&
						!readOnly &&
						$h`<div class="list list-strong inset"><ul>
							<li><a href="#" class="list-button color-red" id="event-remove" @click.prevent=${() => askToRemove(event)}>Esborra</a></li>
						</ul></div>`}
					</div>`
					: emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Això ja no hi és: algú ho ha esborrat.' })}
			</div>
		</div>`;
	};
}

// ---- Adding and editing: one popup, with its own address ----

const FIELDS = ['title', 'day', 'start', 'end'];

async function EventPopup(props, context) {
	const { $h, $f7router, $ref, $onBeforeUnmount } = context;
	const events = await follow(context, 'all-events');
	const current = () => events.value.find(event => event.hash === props.event);
	const removed = props.event && !current();
	// Worked out once: a redraw must never write over what is being typed.
	const atOpening = { title: '', day: props.day ?? today(), start: '', end: '' };
	for (const field of FIELDS) atOpening[field] = current()?.[field] ?? atOpening[field];
	const typed = $ref({ ...atOpening });
	const saving = $ref(false);

	const changes = () => FIELDS.filter(field => typed.value[field].trim() !== atOpening[field]);
	const endProblem = () => {
		const { start, end } = typed.value;
		if (end && !start) return 'Digues també quan comença';
		return end && end < start ? 'No pot acabar abans de començar' : null;
	};
	const canSave = () => typed.value.title.trim() && typed.value.day && !endProblem() && !saving.value;

	// Once: cancelling while it is being saved asks for both, and the second
	// would close the page behind.
	let left = false;
	const leave = () => {
		if (!left) $f7router.back();
		left = true;
	};
	$onBeforeUnmount(() => (left = true));

	const save = async () => {
		if (!canSave()) return;
		if (props.event && !current()) return toast('Algú ho ha esborrat mentre ho editaves');
		if (props.event && changes().length === 0) return leave();
		saving.value = true;
		const valueOf = field => typed.value[field].trim();
		const saved = props.event
			? await write('edit-event', { event: props.event, ...Object.fromEntries(changes().map(field => [field, valueOf(field) || null])) })
			: await write('add-event', Object.fromEntries(FIELDS.filter(valueOf).map(field => [field, valueOf(field)])));
		saving.value = false;
		if (saved) leave();
	};

	const cancel = () => {
		if (removed || changes().length === 0) return leave();
		confirmDiscard(leave);
	};

	const field = (key, label, type, problem) => $h`
		<li class=${`item-content item-input ${problem ? 'item-input-with-error-message item-input-invalid' : ''}`}>
			<div class="item-inner">
				<div class="item-title item-label">${label}</div>
				<div class="item-input-wrap">
					<input id=${`event-${key}`} type=${type} maxlength="200" value=${atOpening[key]}
						@input=${event => (typed.value = { ...typed.value, [key]: event.target.value })} />
					${problem && $h`<div class="item-input-error-message">${problem}</div>`}
				</div>
			</div>
		</li>`;

	return () => $h`
		<div class="popup" id="event-popup">
			<div class="view">
				<div class="page">
					<div class=${navbarClass}>
						<div class="navbar-bg"></div>
						<div class="navbar-inner">
							<div class="left">
								<a href="#" class="link" id="event-cancel" aria-label="Cancel·la" @click.prevent=${cancel}>
									<span class="if-not-md">Cancel·la</span>
									<i class="icon material-icons md-only">close</i>
								</a>
							</div>
							<div class="title">${props.event ? 'Edita' : 'Acte nou'}</div>
							${!removed &&
							$h`<div class="right">
								<a href="#" class=${saveClass(canSave())} id="event-save" @click.prevent=${save}><b>Desa</b></a>
							</div>`}
						</div>
					</div>
					<div class="page-content">
						${removed
							? emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Això ja no hi és: algú ho ha esborrat.' })
							: $h`<form class="list list-strong-ios inset-ios list-dividers-ios" @submit.prevent=${save}>
								<ul>
									${field('title', 'Què', 'text')}
									${field('day', 'Dia', 'date')}
									${field('start', 'Comença', 'time')}
									${field('end', 'Acaba', 'time', endProblem())}
								</ul>
							</form>`}
					</div>
				</div>
			</div>
		</div>`;
}

// Before what the other tools have on each day, for the app asks one thing at a time.
const broughtIn = bringInFromTheOriginal();

const app = startApp({
	routes: [
		{ path: '/', component: Month },
		{ path: '/event/new/:day/', popup: { component: EventPopup } },
		{ path: '/event/:event/', component: EventDetails },
		{ path: '/event/:event/edit/', popup: { component: EventPopup } },
	],
});
