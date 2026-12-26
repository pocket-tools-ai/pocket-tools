// Writes the tool editor's voice agent to ElevenLabs from
// ui/src/lib/voice/agent.ts: its four client tools, found again by name, and
// the agent, updated when ELEVENLABS_AGENT_ID names it and made otherwise.
import {
	VOICE_AGENT_PROMPT,
	VOICE_FUNCTIONS,
} from '../ui/src/lib/voice/agent.ts';

const API = 'https://api.elevenlabs.io';
/** Our functions answer at once: a change says later how it ended. */
const TOOL_ANSWER_SECONDS = 20;
/** A talk renews itself when it ends: this only bounds one that nobody
 * ends, which is paid as long as it goes on. */
const MOST_TALK_SECONDS = 1800;

const key = process.env.ELEVENLABS_API_KEY;
if (!key) throw new Error('ELEVENLABS_API_KEY is not set');
const agentId = process.env.ELEVENLABS_AGENT_ID || undefined;

async function call<T>(
	method: string,
	path: string,
	body?: object,
): Promise<T> {
	const response = await fetch(API + path, {
		method,
		headers: { 'xi-api-key': key!, 'content-type': 'application/json' },
		body: body && JSON.stringify(body),
	});
	const text = await response.text();
	if (!response.ok)
		throw new Error(`${method} ${path}: ${response.status} ${text}`);
	return (text ? JSON.parse(text) : {}) as T;
}

interface ToolsListed {
	tools: { id: string; tool_config: { type: string; name: string } }[];
}

const { tools } = await call<ToolsListed>('GET', '/v1/convai/tools');
const toolIds: string[] = [];
for (const fn of VOICE_FUNCTIONS) {
	const tool_config = {
		type: 'client',
		name: fn.name,
		description: fn.description,
		expects_response: true,
		response_timeout_secs: TOOL_ANSWER_SECONDS,
		parameters: fn.parameters,
	};
	const had = tools.find(
		({ tool_config }) =>
			tool_config.type === 'client' && tool_config.name === fn.name,
	);
	if (had) {
		await call('PATCH', `/v1/convai/tools/${had.id}`, { tool_config });
		toolIds.push(had.id);
	} else {
		const made = await call<{ id: string }>('POST', '/v1/convai/tools', {
			tool_config,
		});
		toolIds.push(made.id);
	}
}

const conversation_config = {
	realtime_model: 'eleven_realtime_v1_max',
	agent: {
		// It speaks once the editor has told it the tool and what to say.
		first_message: '',
		language: 'ca',
		prompt: { prompt: VOICE_AGENT_PROMPT, tool_ids: toolIds },
	},
	conversation: { max_duration_seconds: MOST_TALK_SECONDS },
	// Never "are you still there?": they are silent on purpose while a change
	// is made, or muted.
	turn: { turn_timeout: -1 },
};

if (agentId) {
	await call('PATCH', `/v1/convai/agents/${agentId}`, { conversation_config });
	console.log(`Updated the voice agent ${agentId}.`);
} else {
	const made = await call<{ agent_id: string }>(
		'POST',
		'/v1/convai/agents/create',
		{ name: "Eines de Butxaca's tool editor", conversation_config },
	);
	console.log(
		`Made the voice agent. Give the agent gateway ELEVENLABS_AGENT_ID=${made.agent_id}`,
	);
}
