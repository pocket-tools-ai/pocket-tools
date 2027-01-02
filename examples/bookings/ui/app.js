import { manifest, mutate, offerApp, readOnly } from './__api.js';
import { slotKey, withSlots } from './bookings.js';
import { capitalized, daysAfter, longDay, monthTitle, nearDay, numberOf, shortWeekday, today, weekWith } from './days.js';
import { bringInFromTheOriginal } from './lib/from-the-original.js';
import { avatarOf, myId, nameOf, offerToIntroduceMyself, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { confirmDestructive, emptyScreen, escaped, firstNavbarClass, navbarClass, sayItWasNotSaved, startApp, toast, write } from './lib/screens.js';
import { NewThing } from './new-thing.js';
import { myEventsDuring } from './other-tools.js';
import { isOver, slotsOf, timesText } from './slots.js';

const { name } = await manifest();
document.title = name;

// ---- What the person has booked ----

const byTime = (a, b) => a.day.localeCompare(b.day) || a.slot.startsAt - b.slot.startsAt;
const myComingBookings = bookings => bookings.filter(({ author, day, slot }) => author === myId && !isOver(day, slot)).sort(byTime);
const thoseIHave = mine => mine.filter(({ holder }) => holder === myId);
const thoseSomeoneHadFirst = mine => mine.filter(({ holder }) => holder !== myId);

const whenIs = ({ day, slot }) => `${nearDay(day)}, ${slot.times}`;

const askToCancel = booking =>
	confirmDestructive({
		title: 'Alliberar el torn?',
		text: `${escaped(booking.thing.name)}, ${whenIs(booking)}. El podrà reservar algú altre.`,
		action: 'Allibera',
		onConfirm: () => write('cancel-booking', { booking: booking.hash }),
	});

// What is over goes away by itself, and at midnight the days move.
function redrawEveryMinute({ $update, $onMounted, $onBeforeUnmount }) {
	let everyMinute;
	$onMounted(() => (everyMinute = setInterval($update, 60_000)));
	$onBeforeUnmount(() => clearInterval(everyMinute));
}

// ---- Booking: the slots of a day ----

const askToBookAnyway = ($f7, events) =>
	new Promise(resolve => {
		let isBooking = false;
		const lines = events.map(({ title, start, end, from }) => escaped(`${title}, ${end > start ? timesText(start, end) : start} (${from})`));
		$f7.dialog
			.create({
				title: 'Ja tens una altra cosa',
				text: lines.join('<br>'),
				buttons: [{ text: 'Cancel·la' }, { text: 'Reserva igualment', onClick: () => (isBooking = true) }],
				verticalButtons: true,
				on: { closed: () => resolve(isBooking) },
			})
			.open();
	});

async function Slots(props, context) {
	const { $h, $el, $f7, $ref, $theme, $onBeforeUnmount, $onUpdated } = context;
	const booked = await follow(context, 'slots-booked');
	const people = await follow(context, 'people');
	redrawEveryMinute(context);

	const pickedThing = $ref(null);
	const pickedDay = $ref(today());
	// The first one, until one is picked. One that comes later may go before it: it must not take its place under the finger.
	let firstShown;
	const thingShown = () => {
		const thingWith = wanted => booked.value.things.find(({ hash }) => hash === wanted);
		const shown = thingWith(pickedThing.value) ?? thingWith(firstShown) ?? booked.value.things[0];
		firstShown = shown?.hash;
		return shown;
	};
	// Left open since yesterday, it goes on to today.
	const dayShown = () => (pickedDay.value < today() ? today() : pickedDay.value);

	const pickAddedThing = hash => (pickedThing.value = hash);
	$f7.on('thingAdded', pickAddedThing);
	$onBeforeUnmount(() => $f7.off('thingAdded', pickAddedThing));

	// With many, the one that is picked may be out of sight.
	let thingInSight;
	$onUpdated(() => {
		if (thingShown()?.hash === thingInSight) return;
		thingInSight = thingShown()?.hash;
		$el.value[0].querySelector('#things .button-active')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
	});

	// ---- What is tapped ----

	const holderOf = (thing, day, slot) =>
		booked.value.bookings.find(booking => booking.author === booking.holder && slotKey(booking.thing.hash, booking.day, booking.start) === slotKey(thing.hash, day, slot.start));

	const slotBeingBooked = $ref(null);
	const book = async (thing, day, slot) => {
		if (readOnly) return offerApp();
		if (slotBeingBooked.value) return;
		slotBeingBooked.value = slotKey(thing.hash, day, slot.start);
		const events = await myEventsDuring(day, slot);
		if (events.length === 0 || (await askToBookAnyway($f7, events))) {
			await offerToIntroduceMyself();
			try {
				// Each question may have been open for a while.
				const outcome = await mutate('book-slot', { thing: thing.hash, day, start: slot.start });
				if (outcome === 'gone') toast('Algú ho ha esborrat mentrestant');
				if (outcome === 'taken') toast('Algú l’ha reservat mentrestant');
			} catch (error) {
				sayItWasNotSaved(error);
			}
		}
		slotBeingBooked.value = null;
	};

	const askToRemove = thing =>
		confirmDestructive({
			title: 'Esborrar-ho?',
			text: `«${escaped(thing.name)}» i totes les reserves que té desapareixeran per a tothom.`,
			action: 'Esborra',
			onConfirm: () => write('remove-thing', { thing: thing.hash }),
		});

	// ---- Drawing ----

	const icon = (iosIcon, mdIcon) =>
		$theme.ios
			? $h`<i class="icon f7-icons text-color-primary">${iosIcon}</i>`
			: $h`<i class="icon material-icons text-color-primary">${mdIcon}</i>`;

	const lostBooking = booking => $h`
		<div class="card lost" key=${booking.hash}>
			<div class="card-content card-content-padding">
				<div class="margin-bottom-half"><b>Aquest torn no és teu</b></div>
				${booking.thing.name}, ${whenIs(booking)}: ${nameOf(people.value, booking.holder)} l’havia reservat abans. ${booking.isNext ? 'Si l’allibera, serà per a tu.' : 'I encara hi ha algú més abans que tu.'}
			</div>
			<div class="card-footer justify-content-flex-end">
				<a href="#" class="link" @click.prevent=${() => write('cancel-booking', { booking: booking.hash })}>Ja no el vull</a>
			</div>
		</div>`;

	const myBookingsLink = mine => $h`
		<div class=${`list list-strong inset ${$theme.md ? 'no-chevron' : ''}`} key="mine"><ul><li>
			<a href="/mine/" class="item-link item-content" id="my-bookings">
				<div class="item-inner">
					<div class="item-title">
						Les teves reserves
						<div class="item-footer">${mine.length > 0 ? `${mine[0].thing.name}, ${whenIs(mine[0])}` : 'Encara no en tens cap'}</div>
					</div>
					<div class="item-after">${mine.length > 0 && $h`<span class="badge">${mine.length}</span>`}</div>
				</div>
			</a>
		</li></ul></div>`;

	const thingButton = thing => {
		const isShown = thing.hash === thingShown().hash;
		return $h`
			<button type="button" class=${`button button-large button-round ${$theme.md ? 'button-outline' : ''} ${isShown ? 'button-active' : ''}`} key=${thing.hash}
				aria-pressed=${String(isShown)} @click=${() => (pickedThing.value = thing.hash)}>${thing.name}</button>`;
	};

	const week = mine => {
		const days = weekWith(dayShown());
		const isThisWeek = days[0] === today();
		const dayClass = day =>
			`calendar-day ${day === today() ? 'calendar-day-today' : ''} ${day === dayShown() ? 'calendar-day-selected' : ''}`;
		return $h`
			<div id="week" key="week">
				<div class="display-flex justify-content-space-between align-items-center" id="week-bar">
					<a href="#" class=${`link icon-only ${isThisWeek ? 'disabled' : ''}`} id="previous" aria-label="Setmana anterior" @click.prevent=${() => (pickedDay.value = daysAfter(dayShown(), -7))}><i class="icon icon-prev"></i></a>
					<strong>${monthTitle(dayShown())}</strong>
					<a href="#" class="link icon-only" id="next" aria-label="Setmana següent" @click.prevent=${() => (pickedDay.value = daysAfter(dayShown(), 7))}><i class="icon icon-next"></i></a>
				</div>
				<div class="calendar calendar-inline">
					<div class="calendar-week-header">${days.map(day => $h`<div class="calendar-week-day" key=${day}>${shortWeekday(day)}</div>`)}</div>
					<div class="calendar-row">
						${days.map(day => $h`
							<a href="#" class=${dayClass(day)} key=${day} aria-label=${longDay(day)} aria-current=${String(day === dayShown())} @click.prevent=${() => (pickedDay.value = day)}>
								<span class="calendar-day-number">
									${numberOf(day)}
									${mine.some(booking => booking.day === day) && $h`<span class="calendar-day-events"><span class="calendar-day-event bg-color-primary"></span></span>`}
								</span>
							</a>`)}
					</div>
				</div>
			</div>`;
	};

	const slotRow = (thing, day, slot) => {
		const booking = holderOf(thing, day, slot);
		const isMine = booking?.author === myId;
		const isBeingBooked = slotBeingBooked.value === slotKey(thing.hash, day, slot.start);
		const content = (media, whose) => $h`
			<div class="item-media">${media}</div>
			<div class="item-inner">
				<div class="item-title">${slot.times}</div>
				<div class="item-after">${whose}</div>
			</div>`;
		if (booking && !isMine) {
			return $h`<li key=${`${slot.start}-taken`}><div class="item-content">
				${content(avatarOf($h, people.value, booking.author), nameOf(people.value, booking.author))}
			</div></li>`;
		}
		return isMine
			? $h`<li key=${`${slot.start}-mine`}><a href="#" class="item-link item-content" @click.prevent=${() => askToCancel({ ...booking, slot })}>
				${content(icon('checkmark_circle_fill', 'check_circle'), $h`<b class="text-color-primary">Teu</b>`)}
			</a></li>`
			: $h`<li key=${`${slot.start}-free`}><a href="#" class="item-link item-content" @click.prevent=${() => book(thing, day, slot)}>
				${content(icon('plus_circle', 'add_circle_outline'), isBeingBooked ? 'Reservant…' : 'Lliure')}
			</a></li>`;
	};

	const daySlots = (thing, day) => {
		const slots = slotsOf(thing).filter(slot => !isOver(day, slot));
		return $h`<div key="slots">
			<div class="block-title" id="picked-day">${capitalized(longDay(day))}</div>
			${slots.length > 0
				? $h`<div class="list list-strong inset list-dividers-ios no-chevron" key="some"><ul id="slots">${slots.map(slot => slotRow(thing, day, slot))}</ul></div>`
				: $h`<div class="block text-align-center" id="no-slots" key="none">Avui ja no queda cap torn.</div>`}
			${thing.author === myId &&
			$h`<div class="list list-strong inset" key="remove"><ul>
				<li><a href="#" class="list-button color-red" id="thing-remove" @click.prevent=${() => askToRemove(thing)}>Esborra «${thing.name}»</a></li>
			</ul></div>`}
		</div>`;
	};

	const whatThereIsToBook = () => {
		const mine = myComingBookings(withSlots(booked.value.bookings));
		return $h`<div key="things">
			${thoseSomeoneHadFirst(mine).map(lostBooking)}
			${!readOnly && myBookingsLink(thoseIHave(mine))}
			${booked.value.things.length > 1
				? $h`<div class="block" id="things" key="several"><div class=${`segmented segmented-round ${$theme.ios ? 'segmented-strong' : ''}`}>
					${booked.value.things.map(thingButton)}
					${$theme.ios && $h`<span class="segmented-highlight" key="highlight"></span>`}
				</div></div>`
				: $h`<div class="block-title block-title-medium" id="only-thing" key="one">${booked.value.things[0].name}</div>`}
			${week(thoseIHave(mine))}
			${daySlots(thingShown(), dayShown())}
		</div>`;
	};

	return () => $h`
		<div class="page" data-name="slots">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="/thing/new/" class="link icon-only" id="add-button" aria-label="Afegeix"><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="/thing/new/" id="add-button" aria-label="Afegeix"><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				${booked.value.things.length > 0
					? whatThereIsToBook()
					: emptyScreen($h, { id: 'empty', iosIcon: 'calendar_badge_plus', mdIcon: 'event_available', text: readOnly ? 'No hi ha res per reservar.' : 'Encara no hi ha res per reservar. Toca + per afegir una bugaderia, un cotxe, una pista o el que compartiu.' })}
			</div>
		</div>`;
}

// ---- What the person has booked, all of it ----

async function MyBookings(props, context) {
	const { $h } = context;
	const booked = await follow(context, 'slots-booked');
	redrawEveryMinute(context);

	const row = booking => $h`
		<li key=${booking.hash}>
			<div class="item-content">
				<div class="item-inner">
					<div class="item-title">
						${booking.thing.name}
						<div class="item-footer">${capitalized(whenIs(booking))}</div>
					</div>
					<div class="item-after"><a href="#" class="button button-large" @click.prevent=${() => askToCancel(booking)}>Allibera</a></div>
				</div>
			</div>
		</li>`;

	return () => {
		const mine = thoseIHave(myComingBookings(withSlots(booked.value.bookings)));
		return $h`
		<div class="page" data-name="mine">
			<div class=${navbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">Les teves reserves</div>
				</div>
			</div>
			<div class="page-content">
				${mine.length > 0
					? $h`<div class="list list-strong inset list-dividers-ios" key="some"><ul id="mine">${mine.map(row)}</ul></div>`
					: emptyScreen($h, { id: 'none-mine', iosIcon: 'calendar', mdIcon: 'event_available', text: 'No tens cap reserva. Toca un torn lliure i serà teu.' })}
			</div>
		</div>`;
	};
}

startApp({
	colors: { primary: '#0b7285' },
	routes: [
		{ path: '/', component: Slots },
		{ path: '/mine/', component: MyBookings },
		{ path: '/thing/new/', popup: { component: NewThing } },
	],
});

bringInFromTheOriginal();
refreshMyProfile();
