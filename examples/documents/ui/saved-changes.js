// Reads what was saved of a document, from its last snapshot on.
import { blobUrl, get, query } from './__api.js';
import { fromBase64 } from './base64.js';
import { decodeImportBlobMeta } from './lib/loro/index.js';

// More than there are in a log between two snapshots, sum-ups among them.
const PAGE = 200;

const updatesOf = saved => saved.filter(({ update }) => update !== undefined).map(({ update }) => fromBase64(update));

function isAlreadyIn(doc, update) {
	try {
		const ends = decodeImportBlobMeta(update, false).partialEndVersionVector.toJSON();
		return ends.size > 0 && [...ends].every(([peer, end]) => (doc.version().get(peer) ?? 0) >= end);
	} catch {
		// It is not Loro's.
		return false;
	}
}

async function mergeSnapshot(doc, hash) {
	try {
		const response = await fetch(blobUrl(hash));
		doc.import(new Uint8Array(await response.arrayBuffer()));
	} catch (error) {
		// It may not have reached this device: then every change is read.
		console.warn(error);
	}
}

/**
 * Puts the snapshots there are in `doc`, and calls `onChanges({ updates, hasSnapshot })` with
 * what they do not have and then with each thing that is saved. Resolves, once all there was is
 * read, with how to stop.
 */
export async function followSavedChanges(document, doc, onChanges) {
	const savedIn = (log, from, to) => get(query('saved-in', { document, log, from, to }));
	const readUpTo = new Map();

	// Each log is read from its end back to what a snapshot has: what comes
	// before that in the log is in the snapshot too.
	async function readAll(lengths) {
		const logs = await Promise.all(
			lengths.map(async ({ log, length }) => {
				readUpTo.set(log, length);
				const from = Math.max(0, length - PAGE);
				return { log, from, saved: await savedIn(log, from, length) };
			}),
		);
		for (const { saved } of logs) {
			const snapshot = saved.findLast(({ snapshot }) => snapshot)?.snapshot;
			if (snapshot) await mergeSnapshot(doc, snapshot);
		}
		for (let { log, from, saved } of logs) {
			for (;;) {
				const all = updatesOf(saved);
				const updates = all.filter(update => !isAlreadyIn(doc, update));
				onChanges({ updates, hasSnapshot: false });
				if (from === 0 || updates.length < all.length) break;
				const end = from;
				from = Math.max(0, end - PAGE);
				saved = await savedIn(log, from, end);
			}
		}
	}

	async function readNew(lengths) {
		for (const { log, length } of lengths) {
			const from = readUpTo.get(log) ?? 0;
			if (length <= from) continue;
			const saved = await savedIn(log, from, length);
			readUpTo.set(log, length);
			onChanges({ updates: updatesOf(saved), hasSnapshot: saved.some(({ snapshot }) => snapshot) });
		}
	}

	return new Promise((resolve, reject) => {
		// One at a time.
		let reading = null;
		const stop = query('logs-of', { document }, { onError: reject }).subscribe(lengths => {
			if (!reading) {
				reading = readAll(lengths);
				reading.then(() => resolve(stop), reject);
			} else {
				// What one could not read, the next one reads.
				reading = reading.then(() => readNew(lengths)).catch(console.warn);
			}
		});
	});
}
