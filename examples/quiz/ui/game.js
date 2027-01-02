import { readOnly } from './__api.js';
import { avatarOf, introduceMyself, myId, nameOf } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { confirmDestructive, emptyScreen, navbarClass, write } from './lib/screens.js';
import {
	askNextQuestion,
	followGames,
	gameWithId,
	hasEnded,
	isHostSilent,
	latestAnswerIn,
	msSinceAsked,
	playIn,
	quizHostedIn,
	stopHosting,
} from './live.js';
import { nameOnItsOwn, pointsText, rankingOf } from './quizzes.js';

// A link can be opened before its host is heard.
const LOOK_FOR_MS = 4000;
const REDRAW_EVERY_MS = 200;

// A triangle, a diamond, a circle and a square: the colours are not all there is to tell them by.
const SHAPES = ['M12 3l10 18H2z', 'M12 1l11 11-11 11L1 12z', 'M12 2a10 10 0 1 1 0 20 10 10 0 0 1 0-20z', 'M3 3h18v18H3z'];
const shapeOf = ($h, index) => $h`<svg class="flex-shrink-0" viewBox="0 0 24 24" width="24" height="24" fill="currentColor" aria-hidden="true"><path d=${SHAPES[index]} /></svg>`;

const PLACES = ['1r', '2n', '3r', '4t'];
const placeText = place => PLACES[place - 1] ?? `${place}è`;

/** A game while it is played, for its host and for who plays: the same address. */
export async function Game(props, context) {
	const { $h, $f7router, $on, $ref, $theme, $update, $onMounted, $onBeforeUnmount } = context;
	const people = await follow(context, 'people');
	const openedAt = performance.now();
	const quizHosted = quizHostedIn(props.game);
	const isHost = quizHosted !== null;
	const game = () => gameWithId(props.game);
	const nameOfHost = () => nameOf(people.value, game().host);

	const secondsLeft = () => Math.max(0, Math.ceil(game().question.seconds - msSinceAsked(game()) / 1000));

	// ---- Playing ----

	const playing = $ref(null);
	const myAnswer = $ref(latestAnswerIn(props.game));
	const isMyAnswer = index => myAnswer.value?.question === game().question.number && myAnswer.value.answer === index;
	const haveAnswered = () => myAnswer.value?.question === game().question.number;
	const canAnswer = () => playing.value && !haveAnswered() && secondsLeft() > 0;

	let isPageIn = false;
	let isJoining = false;
	let hasLeft = false;
	const join = async () => {
		if (!isPageIn || isJoining || isHost || !game() || hasEnded(game())) return;
		isJoining = true;
		const isIntroduced = await introduceMyself();
		if (hasLeft) return;
		if (isIntroduced) playing.value = playIn(props.game);
		else $f7router.back();
	};
	// The router drops a move asked for while this page is still coming in.
	$on('pageAfterIn', () => {
		isPageIn = true;
		join();
	});

	const answer = index => {
		if (!canAnswer()) return;
		playing.value.answer(game().question.number, index, msSinceAsked(game()));
		myAnswer.value = latestAnswerIn(props.game);
	};

	// ---- Hosting ----

	const isResultUnsaved = $ref(false);
	let isSavingResult = false;
	const saveResult = async () => {
		if (isSavingResult) return;
		isSavingResult = true;
		const scores = [...game().players].map(([player, { points }]) => ({ player, points }));
		const saved = await write('add-result', { quiz: quizHosted, scores });
		isSavingResult = false;
		if (!hasLeft) isResultUnsaved.value = !saved;
	};

	const goOn = () => {
		const phaseBefore = game().phase;
		askNextQuestion();
		if (game().phase === 'podium' && phaseBefore !== 'podium') saveResult();
	};

	const leave = () => {
		if (!isHost || game().phase === 'podium' || game().players.size === 0) return $f7router.back();
		confirmDestructive({
			title: 'Acabar el concurs?',
			text: 'S’acabarà per a tothom, i no en quedarà el resultat.',
			action: 'Acaba',
			onConfirm: () => $f7router.back(),
		});
	};

	// ---- Following it ----

	let stopFollowing = () => {};
	let redrawing;
	$onMounted(() => {
		stopFollowing = followGames(() => {
			$update();
			join();
		});
		let shown;
		redrawing = setInterval(() => {
			const seconds = game()?.phase === 'question' ? secondsLeft() : null;
			if (seconds !== shown) $update();
			shown = seconds;
		}, REDRAW_EVERY_MS);
	});
	$onBeforeUnmount(() => {
		hasLeft = true;
		stopFollowing();
		clearInterval(redrawing);
		playing.value?.stop();
		if (isHost) stopHosting();
	});

	// ---- Drawing ----

	const bigButton = (id, text, onClick, isReady = true) => $h`
		<a href="#" class=${`button button-fill button-round button-large ${isReady ? '' : 'disabled'}`} id=${id} key=${id} @click.prevent=${onClick}>${text}</a>`;

	const playerRow = ({ player, place, points, gained }) => $h`
		<li key=${player}>
			<div class="item-content">
				<div class="item-media align-items-center">
					${place && $h`<span class="place">${place}</span>`}
					${avatarOf($h, people.value, player)}
				</div>
				<div class="item-inner">
					<div class="item-title">
						${nameOnItsOwn(people.value, player)}
						${gained > 0 && $h`<div class="item-footer">+${pointsText(gained)}</div>`}
					</div>
					${place && $h`<div class="item-after">${pointsText(points)}</div>`}
				</div>
			</div>
		</li>`;
	const playerList = players => $h`
		<div class="list list-strong inset list-dividers-ios"><ul id="players">${players.map(playerRow)}</ul></div>`;
	const ranking = () => rankingOf([...game().players].map(([player, score]) => ({ player, ...score })));

	const lobby = () => {
		const { title, players, questionCount } = game();
		const text = isHost ? 'Qui tingui l’eina oberta rebrà la invitació. Comença quan hi sigueu tots.' : `Començarà quan ho digui ${nameOfHost()}.`;
		return $h`<div key="lobby">
			<div class="block-title block-title-large detail-title">${title}</div>
			<div class="block" id="status">${text}</div>
			${isHost && $h`<div class="block">${bigButton('go-on', 'Comença', goOn, players.size > 0)}</div>`}
			${players.size > 0
				? $h`<div class="block-title">${players.size === 1 ? '1 jugador' : `${players.size} jugadors`}</div>
					${playerList([...players.keys()].map(player => ({ player })))}`
				: $h`<div class="block display-flex justify-content-center margin-top" key="waiting"><div class="preloader"></div></div>`}
		</div>`;
	};

	const answerInside = (text, index) => {
		const { right, chosen } = game().question;
		return $h`
			${shapeOf($h, index)}
			<span class="answer-text">${text}</span>
			${chosen && $h`<span class="answer-chosen">${index === right && ($theme.ios ? $h`<i class="icon f7-icons">checkmark_alt</i>` : $h`<i class="icon material-icons">check</i>`)}${chosen[index]}</span>`}`;
	};
	const answers = () => {
		const { answers: texts, right } = game().question;
		const isDimmed = index => (right === undefined ? haveAnswered() && !isMyAnswer(index) : index !== right);
		return $h`
			<div class="answers grid grid-cols-2 grid-gap" id="answers">
				${texts.map((text, index) => $h`
					<button type="button" key=${index} class=${`answer answer-${index} ${isDimmed(index) ? 'answer-dimmed' : ''}`} aria-pressed=${String(isMyAnswer(index))}
						disabled=${isHost || right !== undefined || !canAnswer()} @click=${() => answer(index)}>${answerInside(text, index)}</button>`)}
			</div>`;
	};

	const question = () => {
		const { number, text, seconds, answered } = game().question;
		const left = secondsLeft();
		const howManyAnswered = `${answered} de ${game().players.size} han respost`;
		const status = haveAnswered() ? 'Resposta enviada. Esperant els altres…' : left === 0 ? 'S’ha acabat el temps' : 'Toca la resposta bona';
		return $h`<div class="question display-flex flex-direction-column padding" key=${`question-${number}`}>
			<div class="display-flex align-items-center">
				<div class="progressbar time-left" data-progress=${(100 * left) / seconds}></div>
				<strong class="seconds-left flex-shrink-0 margin-left" id="seconds-left" role="timer">${left}</strong>
			</div>
			<div class=${`question-text ${text.length > 60 ? 'question-text-long' : ''} display-flex align-items-center justify-content-center text-align-center`} id="question-text">${text}</div>
			${answers()}
			<div class="text-align-center" id="status">${isHost ? howManyAnswered : status}</div>
		</div>`;
	};

	const verdict = () => {
		const { number, right } = game().question;
		const mine = game().players.get(myId);
		// What is heard of the players comes a moment after the question's end.
		if (mine?.question !== number) return '…';
		if (mine.gained === undefined) return 'Hi entres a la pregunta següent';
		if (mine.gained > 0) return `Correcte! +${pointsText(mine.gained)}`;
		if (isMyAnswer(right)) return 'La resposta no ha arribat a temps';
		return haveAnswered() ? 'No era aquesta' : 'No has respost a temps';
	};
	const results = () => {
		const { number, text } = game().question;
		const isLast = number === game().questionCount;
		return $h`<div key=${`results-${number}`}>
			${!isHost && $h`<div class="block-title block-title-large detail-title text-align-center" id="status">${verdict()}</div>`}
			<div class="block text-align-center" id="question-text">${text}</div>
			<div class="block">${answers()}</div>
			${isHost && $h`<div class="block">${bigButton('go-on', isLast ? 'Mostra el podi' : 'Pregunta següent', goOn)}</div>`}
			<div class="block-title">Classificació</div>
			${playerList(ranking())}
		</div>`;
	};

	const podium = () => {
		const ranked = ranking();
		const mine = ranked.find(({ player }) => player === myId);
		const step = ({ player, place, points }) => $h`
			<div class="podium-step display-flex flex-direction-column align-items-center text-align-center" key=${player}>
				${avatarOf($h, people.value, player)}
				<div class="podium-name">${nameOnItsOwn(people.value, player)}</div>
				<div class=${`podium-block podium-block-${place} width-100`}>
					<strong class="podium-place">${place}</strong>
					<div>${points.toLocaleString('ca')}</div>
				</div>
			</div>`;
		const [first, second, third, ...others] = ranked;
		const status = !mine ? 'S’ha acabat!' : mine.place === 1 ? 'Has guanyat!' : `Has quedat ${placeText(mine.place)}`;
		return $h`<div key="podium">
			<div class="block-title block-title-large detail-title text-align-center" id="status">${status}</div>
			<div class="podium display-flex justify-content-center align-items-flex-end padding-horizontal" id="podium">${[second, first, third].filter(Boolean).map(step)}</div>
			${others.length > 0 && playerList(others.map(({ gained, ...score }) => score))}
			${isResultUnsaved.value && $h`<div class="block" key="unsaved">${bigButton('save-result', 'Torna a desar el resultat', saveResult)}</div>`}
		</div>`;
	};

	const message = (id, iosIcon, mdIcon, text) => emptyScreen($h, { id, iosIcon, mdIcon, text });
	const screen = () => {
		if (readOnly) return message('only-looking', 'gamecontroller', 'sports_esports', 'Per jugar-hi has de tenir l’eina a l’app.');
		if (!game() && performance.now() - openedAt < LOOK_FOR_MS)
			return $h`<div class="empty display-flex align-items-center justify-content-center" key="looking"><div class="preloader"></div></div>`;
		if (!game() || game().phase === 'stopped') return message('ended', 'flag', 'flag', 'Aquest concurs ja s’ha acabat.');
		if (game().phase === 'podium') return podium();
		if (!isHost && isHostSilent(game())) return message('host-silent', 'wifi_slash', 'wifi_off', `No arriba res de ${nameOfHost()}. Si torna, el concurs seguirà.`);
		return { lobby, question, results }[game().phase]();
	};

	const title = () => {
		const { phase, question: asked, questionCount, title: ofGame } = game() ?? {};
		if (asked) return `Pregunta ${asked.number} de ${questionCount}`;
		// The lobby has it over the page.
		return phase === 'lobby' ? null : ofGame;
	};

	return () => $h`
		<div class="page no-swipeback" data-name="game">
			<div class=${navbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link" id="game-leave" aria-label="Enrere" @click.prevent=${leave}><i class="icon icon-back"></i></a></div>
					<div class="title">${title()}</div>
				</div>
			</div>
			<div class="page-content">${screen()}</div>
		</div>`;
}
