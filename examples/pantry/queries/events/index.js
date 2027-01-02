// What expires each day, while there is some left.
export function query({ from, to }, ctx) {
	const expiring = ctx.query('items').filter(({ quantity, expires }) => quantity > 0 && expires && expires >= from && expires <= to);
	return { events: expiring.map(({ hash, name, expires }) => ({ id: hash, title: `Caduca: ${name}`, day: expires })) };
}
