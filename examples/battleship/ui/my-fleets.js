import { follow } from './my-matches.js';

// Where this person's ships are, by what they promised of them.
let fleets = {};
export const myFleet = promise => fleets[promise];
export const followMyFleets = () => follow('my-fleets', {}, given => (fleets = given));
