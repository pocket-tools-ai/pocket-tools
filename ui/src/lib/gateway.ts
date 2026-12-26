import type { RealtimeToken } from '@tanstack/ai/client';
import { queryOptions } from '@tanstack/svelte-query';
import { isTauri } from '@tauri-apps/api/core';
import { fetch as fetchThroughTheApp } from '@tauri-apps/plugin-http';
import { LazyStore } from '@tauri-apps/plugin-store';

import type { Provider } from './account';
import { commands } from './bindings';
import type { BoughtPlan } from './plan';
import { queryClient } from './queries/client';

const REQUEST_TIMEOUT_MS = 30_000;

const accountStore = new LazyStore('account.json');
const CREDITS = ['credits'] as const;

export type GatewayRefusalReason = 'signedOut' | 'unpaid';

/** `status` is HTTP's, also for a talk, whose socket closes with 4000 more. */
export class GatewayRefused extends Error {
	readonly status: number;

	constructor(status: number, words: string) {
		super(words);
		this.status = status;
	}
}

export class NoGateway extends Error {
	constructor() {
		super("this build has no agent gateway to reach the editor's models");
	}
}

/** The coding model's client has a `status` in its errors too. */
export function refusalReasonOf(
	error: unknown,
): GatewayRefusalReason | undefined {
	const status = (error as { status?: unknown } | null | undefined)?.status;
	if (status === 401) return 'signedOut';
	if (status === 402) return 'unpaid';
	return undefined;
}

// The webview may not fetch from the gateway. The interface's tests run outside
// the app, where there is only the global one.
export const fetchGateway: typeof fetch = isTauri()
	? (fetchThroughTheApp as typeof fetch)
	: fetch;

/** `session` is null while nobody is signed in. */
export interface GatewaySession {
	url: string;
	session: string | null;
}

export async function gatewaySession(): Promise<GatewaySession> {
	const [url, session] = await Promise.all([
		commands.gatewayUrl(),
		accountStore.get<string>('session'),
	]);
	if (!url) throw new NoGateway();
	return { url: url.replace(/\/$/, ''), session: session ?? null };
}

async function callGateway<T>(path: string, body?: object): Promise<T> {
	const { url, session } = await gatewaySession();
	const headers: Record<string, string> = {};
	if (session) headers.authorization = `Bearer ${session}`;
	if (body) headers['content-type'] = 'application/json';
	const answer = await fetchGateway(`${url}${path}`, {
		method: body ? 'POST' : 'GET',
		headers,
		body: body && JSON.stringify(body),
		signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS),
	});
	const said = await answer.json().catch(() => ({}));
	if (!answer.ok)
		throw new GatewayRefused(
			answer.status,
			said.error ?? 'the agent gateway refused',
		);
	return said;
}

/** What the voice's realtime client connects with: the provider's signed URL,
 * for the person signed in and with credits left. */
export const voiceTalkToken = () =>
	callGateway<RealtimeToken>('/voice/talk', {});

export async function saveSession(session: string | null) {
	if (session) await accountStore.set('session', session);
	else await accountStore.delete('session');
	await accountStore.save();
	await queryClient.invalidateQueries({ queryKey: CREDITS });
}

export async function signInWithToken(provider: Provider, token: string) {
	const { session } = await callGateway<{ session: string }>('/session', {
		provider,
		token,
	});
	await saveSession(session);
}

export const signOut = () => saveSession(null);

export async function handOverPlan(plan: BoughtPlan) {
	await callGateway('/purchases', plan);
	await queryClient.invalidateQueries({ queryKey: CREDITS });
}

/** `renews` is in milliseconds since the epoch, null without a plan. */
export interface Credits {
	left: number;
	renews: number | null;
}

export const creditsQuery = () =>
	queryOptions({
		queryKey: CREDITS,
		queryFn: () => callGateway<Credits>('/credits'),
		// Each call to the models spends them, with nothing to tell of it.
		staleTime: 0,
	});
