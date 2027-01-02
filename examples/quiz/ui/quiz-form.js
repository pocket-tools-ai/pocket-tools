import { myId, offerToIntroduceMyself } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { confirmDestructive, confirmDiscard, emptyScreen, navbarClass, saveClass, toast, write } from './lib/screens.js';

// As many as the rules take.
const MOST_QUESTIONS = 50;
const MOST_ANSWERS = 4;
const SECONDS = [10, 20, 30, 60];

let questionsMade = 0;
const typedQuestion = ({ text, answers, right, seconds }) => ({
	key: `question-${questionsMade++}`,
	text,
	answers: Array.from({ length: MOST_ANSWERS }, (_, index) => answers[index] ?? ''),
	right,
	seconds,
});
const emptyQuestion = () => typedQuestion({ text: '', answers: [], right: null, seconds: 20 });

// Pasted, it may come in several lines.
const inOneLine = text => text.trim().replace(/\s+/g, ' ');

const isEmpty = ({ text, answers }) => !text.trim() && !answers.some(answer => answer.trim());

/** As an operation says it: the answers left empty are none. */
function enteredFrom({ text, answers, right, seconds }) {
	const written = answers.map(inOneLine);
	const rightInWritten = right !== null && written[right] ? written.slice(0, right).filter(Boolean).length : null;
	return { text: inOneLine(text), answers: written.filter(Boolean), right: rightInWritten, seconds };
}

function whatIsMissingIn(question) {
	const { text, answers, right } = enteredFrom(question);
	if (!text) return 'Falta escriure la pregunta.';
	if (answers.length < 2) return 'Calen dues respostes com a mínim.';
	if (new Set(answers).size < answers.length) return 'Hi ha dues respostes iguals.';
	return right === null ? 'Marca quina és la resposta bona.' : null;
}

/** Writing a quiz and changing one: one popup, with its own address. */
export async function QuizForm(props, context) {
	const { $h, $el, $f7, $f7router, $on, $ref, $theme, $tick, $onBeforeUnmount } = context;
	const quizzes = await follow(context, 'all-quizzes');
	const edited = () => quizzes.value.find(({ hash, author }) => hash === props.quiz && author === myId);
	const cannotEdit = props.quiz && !edited();

	const title = $ref(edited()?.title ?? '');
	const questions = $ref(edited()?.questions.map(typedQuestion) ?? [emptyQuestion()]);
	const isSaving = $ref(false);

	const entered = () => ({
		title: inOneLine(title.value),
		questions: questions.value.filter(question => !isEmpty(question)).map(enteredFrom),
	});
	const atOpening = entered();
	const titleAtOpening = title.value;
	const changes = () => {
		const now = entered();
		return Object.fromEntries(Object.entries(now).filter(([field, value]) => JSON.stringify(value) !== JSON.stringify(atOpening[field])));
	};
	const canSave = () => {
		const written = questions.value.filter(question => !isEmpty(question));
		return title.value.trim() && written.length > 0 && !written.some(whatIsMissingIn) && !isSaving.value;
	};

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
		if (props.quiz && !edited()) return toast('Aquest concurs ja no hi és');
		if (props.quiz && Object.keys(changes()).length === 0) return leave();
		isSaving.value = true;
		let saved;
		if (props.quiz) saved = await write('edit-quiz', { quiz: props.quiz, ...changes() });
		else {
			const quiz = entered();
			await offerToIntroduceMyself();
			saved = await write('add-quiz', quiz);
		}
		isSaving.value = false;
		if (saved) leave();
	};

	const cancel = () => {
		if (cannotEdit || Object.keys(changes()).length === 0) return leave();
		confirmDiscard(leave);
	};

	const change = (key, changed) =>
		(questions.value = questions.value.map(question => (question.key === key ? { ...question, ...changed } : question)));
	const writeAnswer = (key, index, text) => {
		const { answers } = questions.value.find(question => question.key === key);
		change(key, { answers: answers.with(index, text) });
	};
	const addQuestion = () => {
		const question = emptyQuestion();
		questions.value = [...questions.value, question];
		$tick(() => $el.value[0].querySelector(`#${question.key} textarea`)?.focus());
	};
	const removeQuestion = question => {
		const remove = () => (questions.value = questions.value.filter(({ key }) => key !== question.key));
		if (isEmpty(question)) return remove();
		confirmDestructive({ title: 'Treure la pregunta?', text: 'Es perdrà el que hi has escrit.', action: 'Treu', onConfirm: remove });
	};

	const goToNextOnEnter = event => {
		if (event.key !== 'Enter' || event.isComposing) return;
		event.preventDefault();
		const fields = [...$el.value[0].querySelectorAll('textarea')];
		fields[fields.indexOf(event.target) + 1]?.focus();
	};

	// Framework7 fits a field to its text only as it is typed.
	$on('popupOpen', () => $el.value.find('textarea').each(field => $f7.input.resizeTextarea(field)));

	// ---- Drawing ----

	// An iPhone's radio shows nothing until it is marked, and nobody would know where to touch.
	const mark = $theme.ios ? 'checkbox' : 'radio';
	const listClass = 'list list-strong-ios inset-ios list-dividers-ios';

	const answerField = ({ key, answers, right }, index) => $h`
		<li class="item-content item-input" key=${`answer-${index}`}>
			<label class=${`right-mark item-${mark} item-${mark}-icon-start item-media`}>
				<input type=${mark} name=${`right-of-${key}`} checked=${right === index} aria-label=${`La resposta ${index + 1} és la bona`} @change=${({ target }) => change(key, { right: target.checked ? index : null })} />
				<i class=${`icon icon-${mark}`}></i>
			</label>
			<div class="item-inner"><div class="item-input-wrap">
				<textarea class="resizable" rows="1" maxlength="60" enterkeyhint="next" value=${answers[index]} placeholder=${`Resposta ${index + 1}${index < 2 ? '' : ', si vols'}`} aria-label=${`Resposta ${index + 1}`}
					@input=${event => writeAnswer(key, index, event.target.value)} @keydown=${goToNextOnEnter}></textarea>
			</div></div>
		</li>`;

	const questionFields = (question, index) => {
		const missing = isEmpty(question) ? null : whatIsMissingIn(question);
		return $h`
			<div key=${question.key} id=${question.key} class="question-fields">
				<div class="block-title">Pregunta ${index + 1}</div>
				<div class=${listClass}><ul>
					<li class="item-content item-input"><div class="item-inner"><div class="item-input-wrap">
						<textarea class="resizable" rows="1" maxlength="120" enterkeyhint="next" value=${question.text} placeholder="Què vols preguntar?" aria-label=${`Pregunta ${index + 1}`}
							@input=${event => change(question.key, { text: event.target.value })} @keydown=${goToNextOnEnter}></textarea>
					</div></div></li>
					${question.answers.map((_, answer) => answerField(question, answer))}
					<li class="item-content item-input"><div class="item-inner">
						<div class="item-title item-label">Temps per respondre</div>
						<div class="item-input-wrap input-dropdown-wrap">
							<select @change=${event => change(question.key, { seconds: Number(event.target.value) })}>
								${SECONDS.map(seconds => $h`<option value=${seconds} selected=${seconds === question.seconds}>${seconds} segons</option>`)}
							</select>
						</div>
					</div></li>
					${questions.value.length > 1 &&
					$h`<li key="remove"><a href="#" class="list-button color-red remove-question" @click.prevent=${() => removeQuestion(question)}>Treu la pregunta</a></li>`}
				</ul></div>
				${missing && $h`<div class="block-footer padding-horizontal missing" key="missing">${missing}</div>`}
			</div>`;
	};

	const form = () => $h`
		<div key="form">
			<div class=${listClass}><ul>
				<li class="item-content item-input"><div class="item-inner">
					<div class="item-title item-label">Títol</div>
					<div class="item-input-wrap"><input type="text" id="quiz-title" maxlength="80" value=${titleAtOpening} autocomplete="off" placeholder="Capitals d’Europa" @input=${event => (title.value = event.target.value)} /></div>
				</div></li>
			</ul></div>
			${questions.value.map(questionFields)}
			${questions.value.length < MOST_QUESTIONS &&
			$h`<div class=${listClass} key="add"><ul>
				<li><a href="#" class="list-button" id="add-question" @click.prevent=${addQuestion}>Afegeix una pregunta</a></li>
			</ul></div>`}
		</div>`;

	return () => $h`
		<div class="popup" id="quiz-form">
			<div class="view">
				<div class="page">
					<div class=${navbarClass}>
						<div class="navbar-bg"></div>
						<div class="navbar-inner">
							<div class="left">
								<a href="#" class="link" id="quiz-cancel" aria-label="Cancel·la" @click.prevent=${cancel}>
									<span class="if-not-md">Cancel·la</span>
									<i class="icon material-icons md-only">close</i>
								</a>
							</div>
							<div class="title">${props.quiz ? 'Edita' : 'Concurs nou'}</div>
							${!cannotEdit && $h`<div class="right"><a href="#" class=${saveClass(canSave())} id="quiz-save" @click.prevent=${save}><b>Desa</b></a></div>`}
						</div>
					</div>
					<div class="page-content">
						${cannotEdit
							? emptyScreen($h, { id: 'cannot-edit', iosIcon: 'lock', mdIcon: 'lock_outline', text: 'Només el pot canviar qui l’ha fet, si encara hi és.' })
							: form()}
					</div>
				</div>
			</div>
		</div>`;
}
