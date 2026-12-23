import { offerApp, readOnly, toolName } from './__api.js';

const name = await toolName();
document.title = name;
document.getElementById('title').textContent = name;
// Opened from its link on the web, where only looking is possible: the
// bar along the bottom says so, and tapping it offers the app.
const readOnlyBar = document.getElementById('read-only');
readOnlyBar.hidden = !readOnly;
readOnlyBar.addEventListener('click', offerApp);
