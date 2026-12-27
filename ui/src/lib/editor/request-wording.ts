/** What the sender's coding agent names a change request and says it does:
 * both empty when it could not tell. */
export interface RequestWording {
	title: string;
	summary: string;
}

export const NO_WORDING: RequestWording = { title: '', summary: '' };

// The app's own limit: a longer title is cut there anyway.
const MAX_TITLE_CHARS = 80;
const WORDS_OF_A_TITLE_FROM_THE_SUMMARY = 6;

/** The agent is asked for the title on the first line, then a blank line, then
 * the summary. A model may still answer with the summary alone, or dress the
 * title up: then the title is the summary's first words. */
export function requestWordingOf(answer: string): RequestWording {
	const [firstLine, ...rest] = answer.trim().split('\n');
	const title = withoutDressing(firstLine);
	const summary = rest.join('\n').trim();
	if (title && summary && [...title].length <= MAX_TITLE_CHARS)
		return { title, summary };
	const whole = answer.trim();
	return { title: firstWordsOf(whole), summary: whole };
}

const MARKDOWN_AROUND = /^[#*_"'«“\s]+|[*_"'»”\s]+$/g;
const LABELLED = /^(title|títol|título|titre|titel|titolo)\s*:\s*/i;
const ENDING_STOP = /[.:]$/;

function withoutDressing(line: string) {
	return line
		.replace(MARKDOWN_AROUND, '')
		.replace(LABELLED, '')
		.replace(MARKDOWN_AROUND, '')
		.replace(ENDING_STOP, '');
}

function firstWordsOf(summary: string) {
	const words = summary.split(/\s+/).filter(Boolean);
	if (words.length <= WORDS_OF_A_TITLE_FROM_THE_SUMMARY)
		return withoutDressing(summary.replace(/\s+/g, ' '));
	const first = words.slice(0, WORDS_OF_A_TITLE_FROM_THE_SUMMARY).join(' ');
	return `${first.replace(/[.,;:!?]+$/, '')}…`;
}
