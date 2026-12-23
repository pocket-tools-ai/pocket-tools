import { manifest } from './__api.js';

const { name } = await manifest();
document.title = name;
document.getElementById('title').textContent = name;
