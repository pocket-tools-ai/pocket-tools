# Reserves

What several people share, such as a laundry room, a car or a court, booked by slots.

- Anyone adds something to book, with when it opens and closes and how long each slot is; only who added it removes it
- Each day's slots: free, yours, or whose, with their picture
- A tap books a free one, and another frees yours
- If two people book the same slot at once, the first has it and the other is told
- All that you have booked, in one place

With the person's other tools:

- **Gives** the slots that the person has booked (`events`), who has booked what (`bookings`), and what there is to book (`resources`)
- **Lets** them book a free slot (`add-booking`) and add something to book (`add-resource`)
- **Asks** them what the person already has at that time, to warn before booking (`events`)
- **Asks** who the person is (`identity`)
- **Brings in**, when it is a clone just made, the things there are to book, with their hours, from the tool it was cloned from (`export-things-to-book`)
