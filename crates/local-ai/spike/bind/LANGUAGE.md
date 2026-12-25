# The vocabulary

Tools on a phone are written by authors who never see each other's tools.
They share no list of record kinds: each says what its records are in its
own words. What they share is this small vocabulary of **value types** and
**operations**, which the phone understands and checks.

## Value types

| type | a value is | may be |
|---|---|---|
| `money` | an amount of money | summed, averaged, compared |
| `amount` | a number that adds up: km run, units bought, minutes spent, people signed up | summed, averaged, compared |
| `level` | a number that does not add up: a weight, a rating, a price per unit, a temperature, an age, a percentage | averaged, compared, never summed |
| `date` | a day, "YYYY-MM-DD" | compared, earliest/latest |
| `time` | a time of day, "HH:MM" | compared |
| `flag` | true or false | tested |
| `category` | one of a few repeated values that group records (a type, a status, a genre) | tested, grouped |
| `person` | who: a person's name | tested, grouped |
| `text` | any other text: a title, a name of a thing, a note, a place | tested |
| `list` | several texts | tested (has an item) |

Every field has one type and a few words of description. A numeric field
may add `unit` ("km", "min", "EUR").

## Conditions

A condition is `[field, operator, value]`; `["not", condition]` negates one.
A list of conditions means all of them.

| operator | on | true when |
|---|---|---|
| `"is"` | flag | `["done", "is", true]` |
| `"about"` | category, person, text, list | the field's value means or mentions the value given: `["who", "about", "Marta"]`, `["what", "about", "sopar"]`. The phone matches it loosely against the real values (case, accents, plurals, "Marta Puig" for "Marta"). |
| `"in"` | date | within the two days given, both included: `["day", "in", ["2026-11-01", "2026-11-30"]]` |
| `"before"`, `"after"` | date, time | strictly before / after the value |
| `"on"` | date | that day |
| `">"`, `">="`, `"<"`, `"<="`, `"="` | money, amount, level | compared with a number |

## Operations

Each field of a result is worked out by one operation over one kind of
needed records, with optional conditions (`where`):

| operation | gives | example |
|---|---|---|
| `count` | how many records | `{ "count": "tasks", "where": [["done", "is", false]] }` |
| `count_distinct` | how many different values of a field | `{ "count_distinct": "who", "of": "tasks" }` |
| `sum` | total of a `money` or `amount` field | `{ "sum": "price", "of": "orders" }` |
| `avg`, `min`, `max` | of a `money`, `amount` or `level` field | `{ "avg": "rating", "of": "books" }` |
| `list` | the values of a field, each once | `{ "list": "title", "of": "books", "where": […] }` |
| `one` | a field of the single record that fits; with `by`, of the record with the largest (`"most"`) or smallest (`"least"`) value of another field (for dates: latest / earliest) | `{ "one": "title", "of": "books", "by": ["rating", "most"] }` |
| `any` | true when some record fits | `{ "any": "bookings", "where": [["day", "on", "2026-11-03"]] }` |

`sum` of a `level` field is refused, as is any operation on a field of the
wrong type, and a condition on a field that was not declared.
