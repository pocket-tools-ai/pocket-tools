import { slotAt } from './slots.js';

export const slotKey = (thing, day, start) => [thing, day, start].join();

/** Of what `queries/slots-booked/` gives, each booking with the slot it is of. */
export const withSlots = bookings => bookings.map(booking => ({ ...booking, slot: slotAt(booking.thing, booking.start) }));
