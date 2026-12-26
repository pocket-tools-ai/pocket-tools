import { execFileSync } from 'node:child_process';

/** The local Supabase every device syncs and shares tools through, which
 * `just e2e` starts and puts in SUPABASE_URL and SUPABASE_KEY. */
export interface Relay {
	url: string;
	key: string;
}

/** Syncing goes through the relay, which is polled. */
export const SYNC_TIMEOUT = 60_000;

export function localRelay(): Relay {
	const url = process.env.SUPABASE_URL;
	const key = process.env.SUPABASE_KEY;
	if (!url || !key) throw new Error('SUPABASE_URL is not set: run `just e2e`');
	return { url, key };
}

/** Asks the relay's database as its owner, whose address `just e2e` puts in
 * SUPABASE_DB_URL. */
function query(sql: string, variables: Record<string, string> = {}): string[] {
	const database = process.env.SUPABASE_DB_URL;
	if (!database) throw new Error('SUPABASE_DB_URL is not set: run `just e2e`');
	const args = [database, '--tuples-only', '--no-align'];
	for (const [name, value] of Object.entries(variables)) {
		args.push('--variable', `${name}=${value}`);
	}
	// psql fills in variables only in what it reads, not in --command.
	return execFileSync('psql', args, { encoding: 'utf8', input: sql })
		.split('\n')
		.filter(line => line.length > 0);
}

/** Whether the relay keeps the text as it was written: in an operation, or
 * in one of the blobs most recently handed to it. */
export async function relayHasUnencrypted(
	relay: Relay,
	text: string,
): Promise<boolean> {
	const [inOperations] = query(
		`select count(*) from public.operations
			where position(convert_to(:'text', 'UTF8') in coalesce(body, ''::bytea)) > 0`,
		{ text },
	);
	if (Number(inOperations) > 0) return true;
	const newest = query(
		`select name from storage.objects where bucket_id = 'blobs'
			order by created_at desc limit 100`,
	);
	for (const name of newest) {
		const response = await fetch(
			`${relay.url}/storage/v1/object/public/blobs/${name}`,
		);
		const bytes = Buffer.from(await response.arrayBuffer());
		if (bytes.includes(Buffer.from(text))) return true;
	}
	return false;
}
