import { createOperation, createTopic, listTopics } from './__eines/api.js';
import { ops } from './lib/logs.js';
import { reactive, watcher } from './lib/signalium.js';

new Framework7({ el: '#app', theme: 'auto', darkMode: 'auto' });

const manifest = await (await fetch('manifest.json')).json();
document.title = manifest.name;
document.getElementById('title').textContent = manifest.name;

async function itemsTopic() {
	const topics = await listTopics();
	const existing = topics.find(topic => topic.topicType === 'items');
	return existing?.ref ?? createTopic('items');
}

const topic = await itemsTopic();
const topicOps = ops(topic);

const items = reactive(() =>
	topicOps()
		.filter(op => op.type === 'add-item')
		.map(op => ({ hash: op.hash, text: op.payload.text })),
);

function showItems(shown) {
	const list = document.getElementById('items');
	list.replaceChildren(
		...shown.map(item => {
			const row = document.createElement('li');
			row.className = 'item-content';
			const inner = document.createElement('div');
			inner.className = 'item-inner';
			const title = document.createElement('div');
			title.className = 'item-title';
			title.textContent = item.text;
			inner.append(title);
			row.append(inner);
			return row;
		}),
	);
}

const shownItems = watcher(() => items());
shownItems.addListener(() => showItems(shownItems.value));

document.getElementById('add-form').addEventListener('submit', async event => {
	event.preventDefault();
	const input = document.getElementById('new-item');
	const text = input.value.trim();
	if (text.length === 0) return;
	input.value = '';
	await createOperation(topic, 'add-item', { text });
});
