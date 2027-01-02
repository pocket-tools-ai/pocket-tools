// Every sound is made here, from a few notes: there is no file to load.
let audio = null;
let isOn = true;

export const isSoundOn = () => isOn;
export const turnSound = on => (isOn = on);

/** Phones only let sound start from a touch, so call it from one. */
export function allowSound() {
	audio ??= new AudioContext();
	// Refused while a call has the sound, for instance: the game goes on without.
	if (audio.state !== 'running') audio.resume().catch(console.warn);
}

export const stopSound = () => audio?.suspend().catch(console.warn);

function note({ shape = 'triangle', from, to = from, seconds, volume = 0.2, after = 0 }) {
	if (!isOn || audio?.state !== 'running') return;
	const start = audio.currentTime + after;
	const wave = new OscillatorNode(audio, { type: shape, frequency: from });
	const loudness = new GainNode(audio, { gain: 0 });
	wave.frequency.setValueAtTime(from, start);
	wave.frequency.exponentialRampToValueAtTime(to, start + seconds);
	loudness.gain.setValueAtTime(volume, start);
	loudness.gain.exponentialRampToValueAtTime(0.001, start + seconds);
	wave.connect(loudness).connect(audio.destination);
	wave.start(start);
	wave.stop(start + seconds);
}

// Five notes that sound well in any order, higher with each in a row.
const SCALE = [0, 2, 4, 7, 9];
const pitch = step => 330 * 2 ** (Math.floor(step / 5) + SCALE[step % 5] / 12);

export const jumpSound = () => note({ from: 280, to: 720, seconds: 0.12, volume: 0.12 });

export function landingSound({ isCentred, centredInARow }) {
	const height = Math.min(centredInARow, 12);
	note({ from: pitch(height), seconds: 0.3 });
	if (isCentred) note({ shape: 'sine', from: pitch(height + 5), seconds: 0.5, volume: 0.12, after: 0.07 });
}

export function bleatSound() {
	for (let shake = 0; shake < 7; shake++)
		note({ shape: 'sawtooth', from: shake % 2 ? 390 : 450, to: 370, seconds: 0.09, volume: 0.09, after: shake * 0.07 });
}

export const missSound = () => note({ from: 520, to: 90, seconds: 0.6 });
