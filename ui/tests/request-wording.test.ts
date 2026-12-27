import assert from 'node:assert/strict';
import { test } from 'node:test';

import { requestWordingOf } from '../src/lib/editor/request-wording.ts';

test('the first line names the request, and what follows the blank line tells it', () => {
	assert.deepEqual(
		requestWordingOf(
			'Llista en verd\n\nEls títols surten en verd.\nLa resta no canvia.\n',
		),
		{
			title: 'Llista en verd',
			summary: 'Els títols surten en verd.\nLa resta no canvia.',
		},
	);
});

test('a title without the blank line after it is still the title', () => {
	assert.deepEqual(
		requestWordingOf('Llista en verd\nEls títols surten en verd.'),
		{ title: 'Llista en verd', summary: 'Els títols surten en verd.' },
	);
});

test('a title dressed up as markdown, labelled or ended with a stop is bare', () => {
	for (const line of [
		'# Llista en verd',
		'**Llista en verd**',
		'Títol: Llista en verd',
		'**Title:** Llista en verd',
		'"Llista en verd."',
	]) {
		const { title } = requestWordingOf(`${line}\n\nEls títols surten en verd.`);
		assert.equal(title, 'Llista en verd', line);
	}
});

test('a summary alone is named by its first few words', () => {
	assert.deepEqual(
		requestWordingOf(
			'Els títols de la llista surten en verd, i la resta no canvia.',
		),
		{
			title: 'Els títols de la llista surten…',
			summary: 'Els títols de la llista surten en verd, i la resta no canvia.',
		},
	);
	assert.deepEqual(requestWordingOf('Diu Llista.'), {
		title: 'Diu Llista',
		summary: 'Diu Llista.',
	});
});

test('a first line too long to be a title is part of the summary', () => {
	const long = 'Paraula '.repeat(15).trim();
	const answer = `${long}.\n\nI una altra frase.`;
	assert.deepEqual(requestWordingOf(answer), {
		title: 'Paraula Paraula Paraula Paraula Paraula Paraula…',
		summary: answer,
	});
});
