import assert from 'node:assert/strict';
import { test } from 'node:test';

import { isWorthReporting, reportedError } from '../src/lib/error-reports.ts';

test('only what should have worked is offered to report', () => {
	assert.ok(!isWorthReporting({ kind: 'refused', message: 'not a tool' }));
	assert.ok(!isWorthReporting({ kind: 'toolChangedSince', message: 'Menús' }));
	assert.ok(!isWorthReporting({ kind: 'notReached', message: 'offline' }));
	assert.ok(isWorthReporting({ kind: 'failed', message: 'disk full' }));
	assert.ok(isWorthReporting(new TypeError('undefined is not a function')));
	assert.ok(isWorthReporting('a plugin says so'));
});

test('a report names the error as whoever threw it did', () => {
	const thrown = new TypeError('undefined is not a function');
	assert.deepEqual(reportedError(thrown), {
		name: 'TypeError',
		message: 'undefined is not a function',
		stack: thrown.stack,
	});
	assert.deepEqual(reportedError({ kind: 'failed', message: 'disk full' }), {
		name: 'CommandError',
		message: 'disk full',
	});
	assert.deepEqual(reportedError('a plugin says so'), {
		name: 'Error',
		message: 'a plugin says so',
	});
});
