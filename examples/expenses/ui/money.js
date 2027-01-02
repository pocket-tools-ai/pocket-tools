const euros = new Intl.NumberFormat('ca', { style: 'currency', currency: 'EUR' });

export const shownMoney = cents => euros.format(cents / 100);

export const typedMoney = cents => (cents / 100).toFixed(2).replace('.', ',');

/** The cents in what someone typed, such as `12,5` or `1.234,50`, or `null`. Some keyboards only have a point for the decimals. */
export function centsFrom(typed) {
	const text = typed.replace(/[\s€]/g, '');
	const isWithComma = /^(\d+|\d{1,3}(\.\d{3})+)?(,\d{0,2})?$/.test(text);
	const isWithPoint = /^\d*\.\d{0,2}$/.test(text);
	if (!isWithComma && !isWithPoint) return null;
	const number = isWithComma ? text.replaceAll('.', '').replace(',', '.') : text;
	const cents = Math.round(Number(number) * 100);
	return cents >= 1 && cents <= 99999999 ? cents : null;
}

/** What each one would pay, as `queries/ledger/` splits it: whoever comes first pays the cents left over. */
export function splitEqually(amount, among) {
	const each = Math.floor(amount / among.length);
	const leftOver = amount % among.length;
	return [...among].sort().map((person, index) => [person, each + (index < leftOver ? 1 : 0)]);
}
