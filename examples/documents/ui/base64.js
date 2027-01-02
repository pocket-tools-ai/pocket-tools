// `Uint8Array.fromBase64` and `toBase64` are missing in phones of a year or two ago.
export const toBase64 = bytes => btoa(Array.from(bytes, byte => String.fromCharCode(byte)).join(''));
export const fromBase64 = text => Uint8Array.from(atob(text), character => character.charCodeAt());
export const isBase64 = text => text.length % 4 === 0 && /^[A-Za-z0-9+/]+={0,2}$/.test(text);
