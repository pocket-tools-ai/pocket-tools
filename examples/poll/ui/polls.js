import { capitalized, dayWithWeekday } from './days.js';

// A `poll` is as `queries/all-polls/` gives it.

export const optionText = (poll, option) => (poll.kind === 'days' ? dayWithWeekday(option) : option.trim());

/** As it is on a line of its own. */
export const optionTitle = (poll, option) => (poll.kind === 'days' ? capitalized(optionText(poll, option)) : optionText(poll, option));

export const optionsVotedBy = (poll, person) => poll.votes.find(({ author }) => author === person)?.options ?? [];

// Who unticked all they had ticked has a vote with nothing in it.
export const peopleWhoVoted = poll => poll.votes.filter(({ options }) => options.length > 0).map(({ author }) => author);

export const resultsOf = poll =>
	poll.options.map((option, index) => ({
		option,
		index,
		voters: poll.votes.filter(({ options }) => options.includes(index)).map(({ author }) => author),
	}));

/** The results with the most votes: several when they are even, none when nobody has voted. */
export function leadersOf(poll) {
	const results = resultsOf(poll);
	const most = Math.max(...results.map(({ voters }) => voters.length));
	return most === 0 ? [] : results.filter(({ voters }) => voters.length === most);
}

export const votesText = count => (count === 1 ? '1 vot' : `${count} vots`);
