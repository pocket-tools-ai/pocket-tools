import { capitalized, dayOf, dayWithWeekday, monthTitle, today } from './days.js';
import { offerToIntroduceMyself } from './lib/profiles.js';
import { confirmDiscard, navbarClass, saveClass, write } from './lib/screens.js';

// As many as the rule takes.
const MOST_OPTIONS = 20;

// Pasted, it may come in several lines.
const inOneLine = text => text.trim().replace(/\s+/g, ' ');

export async function NewPoll(props, context) {
	const { $h, $el, $f7, $f7router, $ref, $theme, $onMounted, $onBeforeUnmount } = context;
	const question = $ref('');
	const kind = $ref('text');
	// There is always an empty one after those written, to write another.
	const texts = $ref(['', '']);
	const days = $ref([]);
	const allowsSeveral = $ref(false);
	const month = $ref(new Date());
	const saving = $ref(false);

	const options = () => (kind.value === 'days' ? days.value : texts.value.map(inOneLine).filter(Boolean));
	const isRepeated = index => {
		const text = inOneLine(texts.value[index]);
		return text !== '' && texts.value.findIndex(other => inOneLine(other) === text) < index;
	};
	const canSave = () =>
		question.value.trim() && options().length >= 2 && new Set(options()).size === options().length && !saving.value;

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
		saving.value = true;
		const poll = {
			question: inOneLine(question.value),
			kind: kind.value,
			options: options(),
			allows_several: allowsSeveral.value,
		};
		await offerToIntroduceMyself();
		const saved = await write('add-poll', poll);
		saving.value = false;
		if (saved) leave();
	};

	const cancel = () => {
		const isAnythingWritten = question.value.trim() || texts.value.some(text => text.trim()) || days.value.length > 0;
		if (!isAnythingWritten) return leave();
		confirmDiscard(leave);
	};

	const writeOption = (index, text) => {
		const written = texts.value.map((before, other) => (other === index ? text : before));
		if (written.at(-1).trim() && written.length < MOST_OPTIONS) written.push('');
		texts.value = written;
	};

	const goToNextOnEnter = event => {
		if (event.key !== 'Enter' || event.isComposing) return;
		event.preventDefault();
		const fields = [...$el.value[0].querySelectorAll('textarea')];
		fields[fields.indexOf(event.target) + 1]?.focus();
	};

	// Framework7's calendar draws itself, and says here what is picked in it.
	let calendar;
	$onMounted(() => {
		calendar = $f7.calendar.create({
			locale: 'ca',
			containerEl: '#poll-days',
			multiple: true,
			toolbar: false,
			firstDay: 1,
			weekendDays: [],
			minDate: new Date(`${today()}T00:00:00`),
		});
		calendar.on('change', (_calendar, dates) => {
			if (dates.length > MOST_OPTIONS) return calendar.setValue(dates.slice(0, MOST_OPTIONS));
			days.value = dates.map(dayOf).sort();
		});
		// What it passes is the month being left.
		calendar.on('monthYearChangeStart', ({ currentYear, currentMonth }) => {
			month.value = new Date(currentYear, currentMonth, 1);
		});
	});
	$onBeforeUnmount(() => calendar?.destroy());

	const optionField = (_text, index) => $h`
		<li key=${`option-${index}`} class=${`item-content item-input ${isRepeated(index) ? 'item-input-with-error-message item-input-invalid' : ''}`}>
			<div class="item-inner">
				<div class="item-input-wrap">
					<textarea class="resizable poll-option" maxlength="100" enterkeyhint="next" placeholder=${`Resposta ${index + 1}`} aria-label=${`Resposta ${index + 1}`}
						@input=${event => writeOption(index, event.target.value)} @keydown=${goToNextOnEnter}></textarea>
					${isRepeated(index) && $h`<div class="item-input-error-message">Aquesta resposta ja hi és</div>`}
				</div>
			</div>
		</li>`;

	const kindButton = (ofKind, text) => $h`
		<button type="button" class=${`button ${$theme.md ? 'button-outline button-round' : ''} ${kind.value === ofKind ? 'button-active' : ''}`}
			id=${`kind-${ofKind}`} aria-pressed=${String(kind.value === ofKind)} @click=${() => (kind.value = ofKind)}>${text}</button>`;

	const shownFor = ofKind => (kind.value === ofKind ? '' : 'display-none');
	const listClass = 'list list-strong-ios inset-ios list-dividers-ios';

	return () => $h`
		<div class="popup" id="poll-form">
			<div class="view">
				<div class="page">
					<div class=${navbarClass}>
						<div class="navbar-bg"></div>
						<div class="navbar-inner">
							<div class="left">
								<a href="#" class="link" id="poll-cancel" aria-label="Cancel·la" @click.prevent=${cancel}>
									<span class="if-not-md">Cancel·la</span>
									<i class="icon material-icons md-only">close</i>
								</a>
							</div>
							<div class="title">Votació nova</div>
							<div class="right">
								<a href="#" class=${saveClass(canSave())} id="poll-save" @click.prevent=${save}><b>Desa</b></a>
							</div>
						</div>
					</div>
					<div class="page-content">
						<div>
							<div class=${listClass}><ul>
								<li class="item-content item-input">
									<div class="item-inner">
										<div class="item-title item-label">Pregunta</div>
										<div class="item-input-wrap">
											<textarea class="resizable" id="poll-question" maxlength="100" enterkeyhint="next" placeholder="Què voleu decidir?"
												@input=${event => (question.value = event.target.value)} @keydown=${goToNextOnEnter}></textarea>
										</div>
									</div>
								</li>
							</ul></div>
							<div class="block-title">Respostes</div>
							<div class="block">
								<div class=${`segmented ${$theme.ios ? 'segmented-strong' : 'segmented-round'}`}>
									${kindButton('text', 'Text')}
									${kindButton('days', 'Dies')}
									${$theme.ios && $h`<span class="segmented-highlight"></span>`}
								</div>
							</div>
							<div class=${`${listClass} ${shownFor('text')}`}><ul id="poll-options">${texts.value.map(optionField)}</ul></div>
							<div class=${shownFor('days')}>
								<div class="display-flex justify-content-space-between align-items-center padding-horizontal">
									<a href="#" class="link icon-only" aria-label="Mes anterior" @click.prevent=${() => calendar.prevMonth()}><i class="icon icon-prev"></i></a>
									<strong>${monthTitle(month.value)}</strong>
									<a href="#" class="link icon-only" id="next-month" aria-label="Mes següent" @click.prevent=${() => calendar.nextMonth()}><i class="icon icon-next"></i></a>
								</div>
								<div id="poll-days"></div>
								<div class="block" id="picked-days">
									${days.value.length > 0
										? days.value.map(day => $h`<div key=${day}>${capitalized(dayWithWeekday(day))}</div>`)
										: 'Toca els dies que proposes.'}
								</div>
							</div>
							<div class=${listClass}><ul>
								<li class="item-content">
									<div class="item-inner">
										<div class="item-title">Se’n pot triar més d’una</div>
										<div class="item-after">
											<label class="toggle">
												<input type="checkbox" id="poll-several" aria-label="Se’n pot triar més d’una" @change=${event => (allowsSeveral.value = event.target.checked)} />
												<span class="toggle-icon"></span>
											</label>
										</div>
									</div>
								</li>
							</ul></div>
						</div>
					</div>
				</div>
			</div>
		</div>`;
}
