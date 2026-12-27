import assert from 'node:assert/strict';
import { test } from 'node:test';

import { whatSavingTheMergeDoes } from '../src/lib/editor/merge-hand-in.ts';

test('a merge into just the author version leaves no customization, whatever was proposed', () => {
	for (const mergedCustomizationHasWaitingProposals of [false, true])
		assert.equal(
			whatSavingTheMergeDoes({
				changed: false,
				changesRules: false,
				mergedCustomizationHasWaitingProposals,
			}),
			'authorsVersion',
		);
});

test('a merge into other rules is only proposed, also over a proposal still waiting', () => {
	for (const mergedCustomizationHasWaitingProposals of [false, true])
		assert.equal(
			whatSavingTheMergeDoes({
				changed: true,
				changesRules: true,
				mergedCustomizationHasWaitingProposals,
			}),
			'proposedInstead',
		);
});

test('a merge runs for the person, and is sent again only in place of a proposal of it still waiting', () => {
	const merged = { changed: true, changesRules: false };
	assert.equal(
		whatSavingTheMergeDoes({
			...merged,
			mergedCustomizationHasWaitingProposals: false,
		}),
		'customized',
	);
	assert.equal(
		whatSavingTheMergeDoes({
			...merged,
			mergedCustomizationHasWaitingProposals: true,
		}),
		'customizedAndProposed',
	);
});
