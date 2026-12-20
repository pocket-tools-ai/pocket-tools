import { offerApp, readOnly } from './__api.js';

const manifest = await (await fetch('manifest.json')).json();
document.title = manifest.name;
document.getElementById('title').textContent = manifest.name;
// Opened from its link on the web, where only looking is possible: the
// bar along the bottom says so, and tapping it offers the app.
const readOnlyBar = document.getElementById('read-only');
readOnlyBar.hidden = !readOnly;
readOnlyBar.addEventListener('click', offerApp);
