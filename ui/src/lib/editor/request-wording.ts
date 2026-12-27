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
	const summary = withoutLabel(rest.join('\n'), SUMMARY_LABEL);
	if (
		title &&
		summary &&
		[...title].length <= MAX_TITLE_CHARS &&
		!SENTENCE_GOES_ON.test(title)
	)
		return { title, summary };
	const whole = withoutLabel(answer, SUMMARY_LABEL);
	return { title: firstWordsOf(whole), summary: whole };
}

const MARKUP_AROUND = /^[#*_\s]+|[*_\s]+$/g;
const LIST_MARKER = /^(\d+[.)]|[-•])\s+/;
const labelled = (names: string) =>
	new RegExp(`^[#*_\\s]*(${names})[*_]*\\s*:[*_]*\\s*`, 'iu');
const TITLE_LABEL = labelled('title|títol|título|titre|titel|titolo');
const SUMMARY_LABEL = labelled(
	'summary|resum|resumen|resumo|résumé|zusammenfassung|riassunto|sommario',
);
const QUOTES = [
	['"', '"'],
	['“', '”'],
	['«', '»'],
	["'", "'"],
];
const ENDING_STOP = /[.:]$/;
const SENTENCE_GOES_ON = /[.!?]["'»”]?\s+\p{Lu}/u;

function withoutLabel(text: string, label: RegExp) {
	return text.trim().replace(label, '').trim();
}

function withoutDressing(line: string) {
	const bare = withoutLabel(
		line.replace(MARKUP_AROUND, '').replace(LIST_MARKER, ''),
		TITLE_LABEL,
	)
		.replace(MARKUP_AROUND, '')
		.replace(ENDING_STOP, '');
	return withoutQuotesAround(bare).replace(ENDING_STOP, '');
}

/** Only quotes around it all: a title may end with a quoted name, as in
 * `Afegeix el botó «Esborra»`. */
function withoutQuotesAround(text: string) {
	for (const [open, close] of QUOTES) {
		const inner = text.slice(open.length, -close.length);
		const isAroundItAll =
			text.length > open.length + close.length &&
			text.startsWith(open) &&
			text.endsWith(close) &&
			!inner.includes(open) &&
			!inner.includes(close);
		if (isAroundItAll) return inner.trim();
	}
	return text;
}

function firstWordsOf(summary: string) {
	const words = summary.split(/\s+/).filter(Boolean);
	if (words.length <= WORDS_OF_A_TITLE_FROM_THE_SUMMARY)
		return withoutDressing(summary.replace(/\s+/g, ' '));
	const first = words.slice(0, WORDS_OF_A_TITLE_FROM_THE_SUMMARY).join(' ');
	return `${first.replace(/[.,;:!?]+$/, '')}…`;
}
