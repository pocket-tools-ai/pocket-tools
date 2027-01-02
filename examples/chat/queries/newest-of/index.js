export function query({ conversation, count }, ctx) {
	const isUnknown = !ctx.query('my-conversations').includes(conversation);
	if (isUnknown) return { members: [], shown: [], hasOlder: false, isIn: false, isOut: false, isAdmin: false, isUnknown };
	const me = ctx.me();
	const members = ctx.getMembers(conversation);
	const logs = ctx.allLogsForTopic(conversation);
	// What an author says about their own message comes after it in their log:
	// when the first is read, so is the second.
	const ends = logs.map(({ logId, length }) => ctx.getLog(conversation, logId, Math.max(0, length - count), length));
	const ops = ctx.query('in-order', { logs: ends.map(log => log.map(({ hash, author, type, timestamp, payload }) => ({ hash, author, type, timestamp, payload }))) });

	// Who is in is what the app says, and what its operations tell shows only how
	// it came to be. Whoever goes is told of it before, since nothing reaches them after.
	const takenBack = new Set(ops.filter(op => op.type === 'delete-message').map(op => op.payload.message));
	const shown = ops.filter(op => op.type !== 'delete-message' && !takenBack.has(op.hash));
	const isIn = members.some(({ member }) => member === me);
	const isOfMe = ({ type, author, payload }) => type === 'tell-membership' && (payload.change === 'left' ? author : payload.member) === me;
	const lastOfMe = shown.findLastIndex(isOfMe);
	const wasToldToBeOut = lastOfMe >= 0 && shown[lastOfMe].payload.change !== 'added';
	return {
		members,
		shown: !isIn && wasToldToBeOut ? shown.slice(0, lastOfMe + 1) : shown,
		hasOlder: logs.some(({ length }) => length > count),
		isIn,
		// Opening the tool, the app takes a moment to say who is in: nobody yet does not mean out.
		isOut: !isIn && (members.length > 0 || wasToldToBeOut),
		isAdmin: members.some(({ member, access }) => member === me && access === 'manage'),
		isUnknown,
	};
}
