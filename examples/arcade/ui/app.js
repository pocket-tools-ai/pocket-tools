import { manifest, readOnly } from './__api.js';
import { avatarOf, myId, nameOf, refreshMyProfile } from './lib/profiles.js';
import { follow } from './lib/queries.js';
import { emptyScreen, firstNavbarClass, startApp } from './lib/screens.js';
import { Play } from './play.js';
import { paintCover } from './scene.js';
import { bestPointsOf, ofThisWeek, rankingOf } from './scores.js';

const { name } = await manifest();
document.title = name;

const nameInRanking = (people, player) => {
	const shown = nameOf(people, player);
	return people.profiles[player]?.name && player !== myId ? shown : shown[0].toUpperCase() + shown.slice(1);
};

// A week can end with the tool open.
function redrawEveryMinute({ $update, $onMounted, $onBeforeUnmount }) {
	let everyMinute;
	$onMounted(() => (everyMinute = setInterval($update, 60_000)));
	$onBeforeUnmount(() => clearInterval(everyMinute));
}

async function Home(props, context) {
	const { $h, $el, $ref, $theme, $onMounted, $onBeforeUnmount } = context;
	const scores = await follow(context, 'all-scores');
	const people = await follow(context, 'people');
	const isOnlyThisWeek = $ref(false);
	redrawEveryMinute(context);

	const cover = () => $el.value[0].querySelector('#cover');
	const resized = new ResizeObserver(() => paintCover(cover()));
	$onMounted(() => resized.observe(cover()));
	$onBeforeUnmount(() => resized.disconnect());

	const periodButton = (id, text, onlyThisWeek) => $h`
		<button type="button" class=${`button button-large button-round ${$theme.md ? 'button-outline' : ''} ${isOnlyThisWeek.value === onlyThisWeek ? 'button-active' : ''}`} id=${id} key=${id}
			aria-pressed=${String(isOnlyThisWeek.value === onlyThisWeek)} @click=${() => (isOnlyThisWeek.value = onlyThisWeek)}>${text}</button>`;

	const row = ({ player, points }, index) => $h`
		<li key=${player}>
			<div class="item-content">
				<div class="item-media">
					<span class="place text-align-center">${index + 1}</span>
					${avatarOf($h, people.value, player)}
				</div>
				<div class="item-inner">
					<div class="item-title">${player === myId ? $h`<b>${nameInRanking(people.value, player)}</b>` : nameInRanking(people.value, player)}</div>
					<div class="item-after">${points}</div>
				</div>
			</div>
		</li>`;

	const leaderboard = () => {
		const ranking = rankingOf(isOnlyThisWeek.value ? ofThisWeek(scores.value) : scores.value);
		return $h`
			<div key="leaderboard">
				<div class="block-title">Classificació</div>
				<div class="block no-margin-vertical"><div class=${`segmented segmented-round ${$theme.ios ? 'segmented-strong' : ''}`}>
					${periodButton('all-time', 'Sempre', false)}
					${periodButton('this-week', 'Setmana', true)}
					${$theme.ios && $h`<span class="segmented-highlight" key="highlight"></span>`}
				</div></div>
				${ranking.length > 0
					? $h`<div class="list list-strong inset list-dividers-ios margin-top" key="ranking"><ul id="ranking">${ranking.map(row)}</ul></div>`
					: $h`<div class="block text-align-center margin-top" id="nobody-this-week" key="nobody">Aquesta setmana encara no hi ha jugat ningú.</div>`}
			</div>`;
	};

	return () => {
		const myRecord = bestPointsOf(scores.value, myId);
		return $h`
		<div class="page" data-name="home">
			<div class=${firstNavbarClass}>
				<div class="navbar-bg"></div>
				<div class="navbar-inner">
					<div class="title">${name}</div>
					${$theme.ios && $h`<div class="title-large"><div class="title-large-text">${name}</div></div>`}
				</div>
			</div>
			<div class="page-content">
				<div class="card margin-top-half">
					<canvas class="cover" id="cover" aria-hidden="true"></canvas>
					<div class="card-content card-content-padding text-align-center">
						${myRecord > 0
							? $h`<div key="record">El teu rècord<div class="points" id="record">${myRecord}</div></div>`
							: $h`<div id="how-it-goes" key="how-it-goes">Fes saltar la puça d’ovella en ovella abans que es despertin.</div>`}
						<a href="/play/" class="button button-fill button-large button-round margin-top" id="play">Juga</a>
					</div>
				</div>
				${scores.value.length > 0
					? leaderboard()
					: emptyScreen($h, { id: 'empty', iosIcon: 'rosette', mdIcon: 'emoji_events', text: readOnly ? 'Encara no hi ha jugat ningú.' : 'Encara no hi ha jugat ningú. Toca Juga i estrena la classificació.' })}
			</div>
		</div>`;
	};
}

startApp({
	colors: { primary: '#4338ca' },
	routes: [
		{ path: '/', component: Home },
		{ path: '/play/', component: Play },
	],
});

refreshMyProfile();
