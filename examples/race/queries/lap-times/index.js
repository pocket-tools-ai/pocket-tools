// As in `ui/circuits.js`.
const CIRCUITS = new Map([
	['valley', 'La vall'],
	['desert', 'El desert'],
]);

export function query({ circuit: named }, ctx) {
	const { me, profiles } = ctx.query('people');
	const bestLaps = ctx.query('best-laps');
	const isAsked = name => named === undefined || name.toLowerCase().includes(named.trim().toLowerCase());
	const laps = [...CIRCUITS].filter(([, name]) => isAsked(name)).flatMap(([id, name]) =>
		(bestLaps[id] ?? []).map(({ hash, person, time }) => ({ id: hash, circuit: name, name: profiles[person]?.name ?? '', milliseconds: time, by_the_person: person === me })),
	);
	return { laps };
}
