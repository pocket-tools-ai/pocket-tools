// How a car moves, by itself: no clock, no screen and nobody else.
import { BARRIER_OFFSET, ROAD_HALF_WIDTH, bendAt } from './circuits.js';

// Metres, seconds and radians.
const TOP_SPEED = 50;
const TOP_SPEED_ON_GRASS = 16;
const ACCELERATION = 17;
const BRAKING = 38;
const GRASS_DRAG = 30;
const GRIP = 24;
const SHARPEST_TURN_RADIUS = 11;
const WHEEL_SPEED = 6;
const SPEED_LOST_TURNING = 5;
const CAR_HALF_WIDTH = 1;
// It never faces backwards, so nobody gets lost or takes a lap the wrong way.
const MOST_ANGLE = 1.2;
const STRAIGHTENS_ITSELF = 0.9;
const STEP_SECONDS = 1 / 120;

export const newCar = ({ distance, offset }) => ({ distance, offset, angle: 0, speed: 0, wheel: 0 });

const limited = (value, most) => Math.max(-most, Math.min(most, value));

function step(car, circuit, { steering, isBraking }, seconds) {
	const isOnGrass = Math.abs(car.offset) > ROAD_HALF_WIDTH + CAR_HALF_WIDTH;
	car.wheel += limited(steering - car.wheel, WHEEL_SPEED * seconds);
	if (isBraking) car.speed -= BRAKING * seconds;
	else car.speed += ACCELERATION * (1 - car.speed / TOP_SPEED) * seconds;
	if (isOnGrass && car.speed > TOP_SPEED_ON_GRASS) car.speed -= GRASS_DRAG * seconds;
	car.speed = Math.max(0, car.speed - SPEED_LOST_TURNING * Math.abs(car.wheel) * (car.speed / TOP_SPEED) * seconds);

	// The faster it goes, the wider it turns: that is what the brake is for.
	const turn = car.wheel * Math.min(car.speed / SHARPEST_TURN_RADIUS, GRIP / Math.max(car.speed, 1));
	const bend = bendAt(circuit, car.distance);
	const forward = (car.speed * Math.cos(car.angle) * seconds) / (1 - bend * car.offset);
	car.distance += forward;
	car.offset += car.speed * Math.sin(car.angle) * seconds;
	car.angle = limited(car.angle + (turn - car.angle * STRAIGHTENS_ITSELF) * seconds - bend * forward, MOST_ANGLE);

	const room = BARRIER_OFFSET - CAR_HALF_WIDTH;
	if (Math.abs(car.offset) > room) {
		const side = Math.sign(car.offset);
		car.offset = side * room;
		if (car.angle * side > 0) {
			car.speed *= 1 - 0.8 * Math.sin(Math.abs(car.angle));
			car.angle = -side * 0.05;
		}
	}
}

/** Moves the car on. `steering` goes from -1, all to the left, to 1. */
export function drive(car, circuit, controls, seconds) {
	for (let left = seconds; left > 1e-9; left -= STEP_SECONDS) step(car, circuit, controls, Math.min(left, STEP_SECONDS));
}

/** What a car does once it has finished: follows the road and slows down. */
export function rollOut(car, circuit, seconds) {
	const slowed = Math.exp(-0.9 * seconds);
	car.speed *= slowed;
	car.angle *= slowed;
	car.wheel = limited(bendAt(circuit, car.distance) * 20, 1);
	car.distance += car.speed * seconds;
}
