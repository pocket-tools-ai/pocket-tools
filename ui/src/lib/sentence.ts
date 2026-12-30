/** "find lyrics" as it begins a line: "Find lyrics". */
export function sentence(text: string): string {
	const [first = '', ...rest] = text;
	return first.toLocaleUpperCase() + rest.join('');
}
