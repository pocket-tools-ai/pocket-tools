// Draws a race in three.js: it reads where everyone is and changes nothing of it.
import { placeOnRoad } from './circuits.js';
import { FRONT_WHEELS, VIEW_METRES, carBodyGeometry, flatPaint, frontWheelGeometry, landscapeOf } from './landscape.js';
import {
	CircleGeometry,
	DirectionalLight,
	Fog,
	Group,
	HemisphereLight,
	Mesh,
	MeshBasicMaterial,
	MeshLambertMaterial,
	PerspectiveCamera,
	Scene,
	WebGLRenderer,
} from './lib/three/three.min.js';

const CAR_COLORS = ['#e5383b', '#2f7be8', '#f7b801', '#2fa866', '#9b4ddb', '#f27621'];

// More would only make the phone hot: the shapes are large and flat.
const MOST_PIXEL_RATIO = 1.75;
const METRES_BEHIND = 8.5;
const METRES_ABOVE = 3.9;
const TURNS_WITH_CAR_PER_SECOND = 5;

const shortestTurn = angle => Math.atan2(Math.sin(angle), Math.cos(angle));

function newCarModel(paint, bodyGeometry, wheelGeometry) {
	const model = new Group();
	const body = new Mesh(bodyGeometry, paint);
	const wheels = FRONT_WHEELS.map(place => {
		const wheel = new Mesh(wheelGeometry, paint);
		wheel.position.set(...place);
		return wheel;
	});
	model.add(body, ...wheels);
	// The slope and the lean are the car's own, once it faces where it goes.
	model.rotation.order = 'YXZ';
	return { model, body, wheels };
}

function newShadow() {
	const geometry = new CircleGeometry(1, 24).rotateX(-Math.PI / 2).scale(1.3, 1, 2.2).translate(0, 0.05, 0);
	return new Mesh(geometry, new MeshBasicMaterial({ color: '#000000', transparent: true, opacity: 0.28, depthWrite: false }));
}

/**
 * Opens the race on a canvas, or returns `null` where there is no WebGL.
 * `onLost` is called when the phone takes the drawing away, as it may do when
 * short of memory, and `onRestored` if it gives it back.
 */
export function openScene(canvas, race, { onLost, onRestored }) {
	const context = canvas.getContext('webgl2', { antialias: true, alpha: false, powerPreference: 'high-performance' });
	if (!context) return null;

	const { circuit } = race;
	const { colors } = circuit;
	const renderer = new WebGLRenderer({ canvas, context, antialias: true });
	const scene = new Scene();
	scene.fog = new Fog(colors.skyLow, 130, VIEW_METRES);
	const sun = new DirectionalLight(colors.sun, 2.4);
	sun.position.set(-60, 90, 50);
	scene.add(new HemisphereLight(colors.skyLow, colors.ground, 1.9), sun);

	const landscape = landscapeOf(circuit);
	scene.add(...landscape);
	const skyDome = landscape.find(({ name }) => name === 'sky');

	const [racersPaint, wheelGeometry] = [flatPaint(), frontWheelGeometry()];
	const addCar = (color, paint) => {
		const car = newCarModel(paint, carBodyGeometry(color), wheelGeometry);
		scene.add(car.model);
		return car;
	};
	const addRacer = slot => {
		const car = addCar(CAR_COLORS[slot], racersPaint);
		car.model.add(newShadow());
		return car;
	};
	const mine = addRacer(race.slot);
	const others = race.others.map(({ slot }) => addRacer(slot));
	const ghost = addCar('#ffffff', new MeshLambertMaterial({ vertexColors: true, flatShading: true, transparent: true, opacity: 0.38, depthWrite: false }));

	const put = ({ model, body, wheels }, { distance, offset, angle, wheel = 0, speed = 0 }) => {
		const { x, y, z, heading, slope } = placeOnRoad(circuit, distance, offset);
		model.position.set(x, y, z);
		model.rotation.set(-slope, heading - angle, 0);
		body.rotation.z = wheel * speed * 0.0016;
		for (const front of wheels) front.rotation.y = -wheel * 0.4;
	};

	const camera = new PerspectiveCamera(70, 1, 0.3, VIEW_METRES);
	let cameraHeading = placeOnRoad(circuit, race.car.distance).heading;

	const fit = () => {
		const { clientWidth, clientHeight } = canvas;
		if (clientWidth === 0 || clientHeight === 0) return;
		renderer.setPixelRatio(Math.min(devicePixelRatio, MOST_PIXEL_RATIO));
		renderer.setSize(clientWidth, clientHeight, false);
		camera.aspect = clientWidth / clientHeight;
	};
	const resized = new ResizeObserver(fit);
	resized.observe(canvas);
	fit();

	const follow = (car, seconds) => {
		const { x, y, z, heading } = placeOnRoad(circuit, car.distance, car.offset);
		cameraHeading += shortestTurn(heading - car.angle - cameraHeading) * (1 - Math.exp(-TURNS_WITH_CAR_PER_SECOND * seconds));
		const [ahead, aside] = [Math.cos(cameraHeading), Math.sin(cameraHeading)];
		camera.position.set(x - aside * METRES_BEHIND, y + METRES_ABOVE, z - ahead * METRES_BEHIND);
		// Held upright, a phone sees little to the sides: it opens more.
		camera.fov = (camera.aspect < 1 ? 74 : 56) + car.speed * 0.2;
		camera.updateProjectionMatrix();
		camera.lookAt(x + aside * 9, y + 1.2, z + ahead * 9);
		skyDome.position.copy(camera.position);
	};

	canvas.addEventListener('webglcontextlost', onLost);
	canvas.addEventListener('webglcontextrestored', onRestored);

	return {
		/** `ghostPlace` is where the ghost is, if there is one, and `isShown` says which of the others are. */
		draw(seconds, ghostPlace, isShown) {
			put(mine, race.car);
			race.others.forEach((other, index) => {
				others[index].model.visible = isShown(other);
				put(others[index], other.car);
			});
			ghost.model.visible = ghostPlace !== null;
			if (ghostPlace) put(ghost, ghostPlace);
			follow(race.car, seconds);
			renderer.render(scene, camera);
		},
		/** Where over the canvas a name goes to be over that car, or `null` if it is not in sight. */
		placeOfName(index) {
			const { model } = others[index];
			if (!model.visible) return null;
			const { x, y, z } = model.position.clone().setY(model.position.y + 2.4).project(camera);
			if (z > 1 || Math.abs(x) > 1 || Math.abs(y) > 1) return null;
			return { x: ((x + 1) / 2) * canvas.clientWidth, y: ((1 - y) / 2) * canvas.clientHeight };
		},
		// The phone gives a page only a few drawings at once: what this one took is
		// given back now, not when the browser gets to it.
		close() {
			canvas.removeEventListener('webglcontextlost', onLost);
			canvas.removeEventListener('webglcontextrestored', onRestored);
			resized.disconnect();
			scene.traverse(thing => {
				thing.geometry?.dispose();
				thing.material?.dispose();
				if (thing.isInstancedMesh) thing.dispose();
			});
			renderer.dispose();
			renderer.forceContextLoss();
		},
	};
}
