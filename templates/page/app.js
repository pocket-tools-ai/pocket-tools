import { readOnly } from './__api.js';

const manifest = await (await fetch('manifest.json')).json();
document.title = manifest.name;
document.getElementById('title').textContent = manifest.name;
// Opened from its link on the web, where only looking is possible.
document.getElementById('read-only').hidden = !readOnly;
