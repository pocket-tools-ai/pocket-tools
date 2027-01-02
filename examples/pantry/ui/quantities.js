// The rules accept these units and no other.
export const UNIT_NAMES = { unitats: 'unitats', kg: 'quilos', g: 'grams', l: 'litres', ml: 'mil·lilitres', paquets: 'paquets' };

const STEPS = { kg: 0.5, l: 0.5, g: 100, ml: 100 };
export const stepOf = unit => STEPS[unit] ?? 1;

// 0.1 + 0.2 is not 0.3 for a computer.
export const rounded = quantity => Math.round(quantity * 1000) / 1000;

/** There is never less than nothing, even if two people took the last one. */
export const quantityAfter = (quantity, by) => Math.max(0, rounded(quantity + by));

// Without the dot of the thousands, which would be read back as a decimal.
export const quantityText = quantity => quantity.toLocaleString('ca', { useGrouping: false, maximumFractionDigits: 3 });

/** What someone typed, with a comma or a dot, or `null` if it is no quantity. */
export function quantityFrom(text) {
	const isNumber = /^\d+([.,]\d*)?$/.test(text.trim());
	return isNumber ? rounded(Number(text.trim().replace(',', '.'))) : null;
}

/** Beside the number, `unitats` says nothing. */
export function unitText(unit, quantity) {
	if (unit === 'unitats') return '';
	return unit === 'paquets' && quantity === 1 ? 'paquet' : unit;
}
