import { manifest, offerApp, readOnly } from './__api.js';
import { Game } from './game.js';
import { bringInFromTheOriginal } from './lib/from-the-original.js';
import { avatarOf, introduceMyself, myId, nameOf, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import {
	confirmDestructive,
	detailNavbarClass,
	emptyScreen,
	escaped,
	firstNavbarClass,
	leaveIfStillHere,
	startApp,
	write,
} from './lib/screens.js';
import { followGames, gamesOfOthersNow, startHosting } from './live.js';
import { QuizForm } from './quiz-form.js';
import { nameOnItsOwn, pointsText, rankingOf } from './quizzes.js';

const { name } = await manifest();
document.title = name;

const countText = (count, one, many) => (count === 1 ? `1 ${one}` : `${count} ${many}`);
const questionsText = count => countText(count, 'pregunta', 'preguntes');

// ---- The games being played now, and being invited to them ----

const isInAGameOrAForm = () =>
	app.views.main.router.currentRoute.path.startsWith('/game/') || document.querySelector('#quiz-form') !== null;

const invitedTo = new Set();
let invitation = null;

function inviteToGames(people) {
	const games = gamesOfOthersNow();
	if (invitation && !games.some(({ id }) => id === invitation.game)) {
		invitation.dialog.close();
		invitation = null;
	}
	const game = games.find(({ id }) => !invitedTo.has(id));
	if (!game || invitation || isInAGameOrAForm()) return;
	invitedTo.add(game.id);
	const answer = isJoining => {
		invitation = null;
		if (isJoining) app.views.main.router.navigate(`/game/${game.id}/`);
	};
	const dialog = app.dialog.create({
		title: 'Vols jugar?',
		text: `«${escaped(game.title)}», amb ${escaped(nameOf(people, game.host))}`,
		buttons: [
			{ text: 'Ara no', onClick: () => answer(false) },
			{ text: 'Juga', strong: true, onClick: () => answer(true) },
		],
	});
	invitation = { game: game.id, dialog };
	dialog.open();
}

// ---- The quizzes: this page stays under every other ----

async function QuizList(props, context) {
	const { $h, $theme, $update, $onMounted, $onBeforeUnmount } = context;
	const quizzes = await follow(context, 'all-quizzes');
	const people = await follow(context, 'people');

	let stopFollowing = () => {};
	let gamesShown = '';
	$onMounted(() => {
		stopFollowing = followGames(() => {
			inviteToGames(people.value);
			const gamesNow = JSON.stringify(gamesOfOthersNow().map(({ id, players }) => [id, players.size]));
			if (gamesNow !== gamesShown) $update();
			gamesShown = gamesNow;
		});
	});
	$onBeforeUnmount(() => stopFollowing());

	const row = ({ key, address, title, details }) => $h`
		<li key=${key}>
			<a href=${address} class="item-link item-content">
				<div class="item-inner">
					<div class="item-title">
						${title}
						<div class="item-footer">${details}</div>
					</div>
				</div>
			</a>
		</li>`;
	const list = (id, rows) => $h`
		<div class=${`list list-strong inset list-dividers-ios ${$theme.md ? 'no-chevron' : ''}`} key=${id}><ul id=${id}>${rows.map(row)}</ul></div>`;

	return () => {
		const games = gamesOfOthersNow().map(({ id, title, host, players }) => ({
			key: id,
			address: `/game/${id}/`,
			title,
			details: `Amb ${nameOf(people.value, host)} · ${countText(players.size, 'jugador', 'jugadors')}`,
		}));
		const written = quizzes.value.map(({ hash, title, author, questions }) => ({
			key: hash,
			address: `/quiz/${hash}/`,
			title,
			details: `${questionsText(questions.length)} · Fet per ${nameOf(people.value, author)}`,
		}));
		return $h`
		<div class="page" data-name="quizzes">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="right"><a href="/quiz/new/" class="link icon-only" id="add-button" aria-label="Afegeix"><i class="icon f7-icons">plus</i></a></div>`}
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			${$theme.md &&
			$h`<div class="fab fab-right-bottom">
				<a href="/quiz/new/" id="add-button" aria-label="Afegeix"><i class="icon material-icons">add</i></a>
			</div>`}
			<div class="page-content">
				${games.length > 0 && $h`<div key="games"><div class="block-title">Ara s’hi juga</div>${list('games', games)}</div>`}
				${games.length > 0 && written.length > 0 && $h`<div class="block-title" key="written-title">Tots els concursos</div>`}
				${written.length > 0 && list('quizzes', written)}
				${written.length === 0 &&
				games.length === 0 &&
				emptyScreen($h, { id: 'empty', iosIcon: 'question_circle', mdIcon: 'quiz', text: readOnly ? 'No hi ha cap concurs.' : 'Encara no hi ha cap concurs. Toca + per escriure’n un.' })}
			</div>
		</div>`;
	};
}

// ---- One quiz, and how its games ended ----

const listed = new Intl.ListFormat('ca');

async function Quiz(props, context) {
	const { $h, $f7router, $theme } = context;
	const quizzes = await follow(context, 'all-quizzes');
	const people = await follow(context, 'people');

	let isStarting = false;
	const start = async quiz => {
		if (readOnly) return offerApp();
		if (isStarting) return;
		isStarting = true;
		if (await introduceMyself()) $f7router.navigate(`/game/${startHosting(quiz)}/`);
		isStarting = false;
	};

	const askToRemove = quiz =>
		confirmDestructive({
			title: 'Esborrar-lo?',
			text: `«${escaped(quiz.title)}» i els seus resultats desapareixeran per a tothom.`,
			action: 'Esborra',
			onConfirm: async () => {
				if (await write('remove-quiz', { quiz: quiz.hash })) leaveIfStillHere(context);
			},
		});

	const questionRow = ({ text, answers, right }, index) => $h`
		<li key=${index}>
			<div class="item-content"><div class="item-inner"><div class="item-title">
				${text}
				<div class="item-footer">${answers[right]}</div>
			</div></div></div>
		</li>`;

	const resultRow = ({ hash, scores }) => {
		const ranking = rankingOf(scores);
		const winners = ranking.filter(({ place }) => place === 1);
		const others = ranking.filter(({ place }) => place > 1);
		const nameAndPoints = ({ player, points }) => `${nameOf(people.value, player)} (${points.toLocaleString('ca')})`;
		return $h`
			<li key=${hash}>
				<div class="item-content">
					<div class="item-media">${avatarOf($h, people.value, winners[0].player)}</div>
					<div class="item-inner"><div class="item-title">
						${listed.format(winners.map(({ player }, index) => (index === 0 ? nameOnItsOwn : nameOf)(people.value, player)))}, ${pointsText(winners[0].points)}
						${others.length > 0 && $h`<div class="item-footer">${others.map(nameAndPoints).join(', ')}</div>`}
					</div></div>
				</div>
			</li>`;
	};

	const rows = (id, title, all) => $h`
		<div key=${id}>
			<div class="block-title">${title}</div>
			<div class="list list-strong inset list-dividers-ios"><ul id=${id}>${all}</ul></div>
		</div>`;

	return () => {
		const quiz = quizzes.value.find(({ hash }) => hash === props.quiz);
		const isMine = quiz?.author === myId;
		return $h`
		<div class="page" data-name="quiz">
			<div class=${detailNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="left"><a href="#" class="link back" aria-label="Enrere"><i class="icon icon-back"></i></a></div>
					<div class="title">${quiz?.title}</div>
					${isMine &&
					$h`<div class="right">
						${$theme.ios
							? $h`<a href=${`/quiz/${quiz.hash}/edit/`} class="link" id="quiz-edit">Edita</a>`
							: $h`<a href=${`/quiz/${quiz.hash}/edit/`} class="link icon-only" id="quiz-edit" aria-label="Edita"><i class="icon material-icons">edit</i></a>
								<a href="#" class="link icon-only" id="quiz-remove" aria-label="Esborra" @click.prevent=${() => askToRemove(quiz)}><i class="icon material-icons">delete</i></a>`}
					</div>`}
				</div>
			</div>
			<div class="page-content">
				${quiz
					? $h`<div key="quiz">
						<div class="block-title block-title-large detail-title" id="quiz-name">${quiz.title}</div>
						<div class="block" id="about">${questionsText(quiz.questions.length)}. Fet per ${nameOf(people.value, quiz.author)}.</div>
						<div class="block">
							<a href="#" class="button button-fill button-round button-large" id="quiz-start" @click.prevent=${() => start(quiz)}>Comença el concurs</a>
							<div class="block-footer">Tu fas les preguntes, i juguen els altres que tinguin l’eina oberta.</div>
						</div>
						${quiz.results.length > 0 && rows('results', 'Qui ha guanyat', quiz.results.map(resultRow))}
						${isMine && rows('questions', 'Preguntes', quiz.questions.map(questionRow))}
						${isMine && $h`<div class="block-footer padding-horizontal" key="only-you">Els altres no les veuen fins que hi juguen.</div>`}
						${isMine &&
						$theme.ios &&
						$h`<div class="list list-strong inset" key="remove"><ul>
							<li><a href="#" class="list-button color-red" id="quiz-remove" @click.prevent=${() => askToRemove(quiz)}>Esborra</a></li>
						</ul></div>`}
					</div>`
					: emptyScreen($h, { id: 'removed', iosIcon: 'trash', mdIcon: 'delete_outline', text: 'Aquest concurs ja no hi és: qui l’havia fet l’ha esborrat.' })}
			</div>
		</div>`;
	};
}

const app = startApp({
	colors: { primary: '#a81a8c' },
	routes: [
		{ path: '/', component: QuizList },
		{ path: '/quiz/new/', popup: { component: QuizForm } },
		{ path: '/quiz/:quiz/', component: Quiz },
		{ path: '/quiz/:quiz/edit/', popup: { component: QuizForm } },
		{ path: '/game/:game/', component: Game },
	],
});

bringInFromTheOriginal();
refreshMyProfile();
