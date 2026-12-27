import type { MyChangeRequest } from './bindings';

type SentRequest = { tool: { id: string }; request: MyChangeRequest };

export function isAnswered(request: MyChangeRequest) {
	return request.state === 'accepted' || request.state === 'declined';
}

export function countUnseenAnswers(sent: SentRequest[]) {
	return sent.filter(
		({ request }) => isAnswered(request) && !request.isAnswerSeen,
	).length;
}

/** By tool, so each tool's are marked in one go. */
export function unseenAnswersByTool(sent: SentRequest[]) {
	const byTool = new Map<string, string[]>();
	for (const { tool, request } of sent) {
		if (!isAnswered(request) || request.isAnswerSeen) continue;
		byTool.set(tool.id, [...(byTool.get(tool.id) ?? []), request.hash]);
	}
	return byTool;
}
