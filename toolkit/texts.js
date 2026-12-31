/* global window, document */
// After `window.toolTexts = { language, name, messages }`, which whoever
// serves the page writes: what the tool says, in the language of who looks.
// The rest of the page's own `<html lang>` leaves this one as it is.
if (window.toolTexts.language)
	document.documentElement.lang = window.toolTexts.language;
