import { toolName } from './__api.js';

const name = await toolName();
document.title = name;
document.getElementById('title').textContent = name;
