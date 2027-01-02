export function query({ conversation, limit }, ctx) {
	const { me, profiles } = ctx.query('people');
	const chosen = ctx.query('my-conversations').filter(id => conversation === undefined || id === conversation);
	const messages = chosen.flatMap(id => newestMessages(id, limit, ctx)).sort((a, b) => b.timestamp - a.timestamp);
	return {
		messages: messages.slice(0, limit).map(({ hash, in: id, author, timestamp, payload }) => ({
			id: hash,
			conversation: id,
			from: profiles[author]?.name || 'algú',
			mine: author === me,
			text: payload.text,
			sent: utcTimeOf(timestamp),
		})),
	};
}

// Some of what is read may be taken back, or not be messages.
function newestMessages(conversation, limit, ctx) {
	for (let count = limit; ; count *= 2) {
		const { shown, hasOlder, isIn } = ctx.query('newest-of', { conversation, count });
		const messages = shown.filter(({ type }) => type === 'send').map(message => ({ ...message, in: conversation }));
		if (!isIn) return [];
		if (messages.length >= limit || !hasOlder) return messages;
	}
}

// There is no `Date` here. A timestamp is microseconds since 1970, as the author's clock said.
function utcTimeOf(timestamp) {
	const seconds = Math.floor(timestamp / 1e6);
	const days = Math.floor(seconds / 86400);
	const z = days + 719468;
	const era = Math.floor(z / 146097);
	const dayOfEra = z - era * 146097;
	const yearOfEra = Math.floor((dayOfEra - Math.floor(dayOfEra / 1460) + Math.floor(dayOfEra / 36524) - Math.floor(dayOfEra / 146096)) / 365);
	const dayOfYear = dayOfEra - (365 * yearOfEra + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100));
	const shifted = Math.floor((5 * dayOfYear + 2) / 153);
	const day = dayOfYear - Math.floor((153 * shifted + 2) / 5) + 1;
	const month = shifted < 10 ? shifted + 3 : shifted - 9;
	const year = yearOfEra + era * 400 + (month <= 2 ? 1 : 0);
	const two = n => String(n).padStart(2, '0');
	const inDay = seconds - days * 86400;
	return `${year}-${two(month)}-${two(day)}T${two(Math.floor(inDay / 3600))}:${two(Math.floor(inDay / 60) % 60)}:${two(inDay % 60)}Z`;
}
