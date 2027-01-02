/* global Framework7 */
import { theme } from './lib/screens.js';

const iconOf = ([iosIcon, mdIcon]) =>
	theme === 'ios' ? `<i class="icon f7-icons">${iosIcon}</i>` : `<i class="icon material-icons">${mdIcon}</i>`;

/** From the bottom of an iPhone and at the button on Android. `choices` are `{ text, icons: [ios, md], onClick }`, their text already `escaped`. */
export function openMenu(button, title, choices) {
	const buttons = choices.map(({ icons, ...choice }) => ({ ...choice, icon: iconOf(icons) }));
	Framework7.instance.actions
		.create(
			theme === 'ios'
				? { buttons: [[{ text: title, label: true }, ...buttons], [{ text: 'Cancel·la', strong: true }]] }
				: { targetEl: button, forceToPopover: true, backdrop: false, cssClass: 'menu', buttons },
		)
		.open();
}
