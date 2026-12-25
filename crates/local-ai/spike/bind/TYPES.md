# Standard record types

Every tool author knows this list. A tool that holds records of one of
these types says so, and a tool that needs them asks for the type by name:
the phone then joins the two with no guessing. Fields marked * are always
present; the others are `null` when a tool doesn't keep them.

| type | one record is | fields |
|---|---|---|
| `despesa` | money that was paid or spent | `import`* (number), `data`, `concepte` (what for), `categoria`, `qui` (who paid), `lloc` |
| `ingres` | money that came in | `import`*, `data`, `concepte`, `de_qui` |
| `saldo` | how much money someone or some account has or owes now | `titular`*, `import`* |
| `tasca` | something to do, done or not | `nom`*, `fet`* (true/false), `per_a` (due date), `feta_el` (date done), `qui` (who does or did it), `categoria` |
| `esdeveniment` | something that happens on a day: an appointment, class, outing, booking, delivery, birthday | `nom`*, `data`*, `hora`, `lloc`, `qui` (who it is with or for), `categoria` |
| `compra` | a thing on a shopping list, bought or still to buy | `nom`*, `comprat`* (true/false), `quantitat`, `preu`, `data`, `qui`, `botiga` |
| `existencia` | a thing kept in stock or owned, and how many | `nom`*, `quantitat`*, `unitat`, `lloc`, `categoria` |
| `mesura` | one log entry of an activity or measurement: 5 km run, 3 glasses of water, 7 h slept | `que`* (what was done or measured), `quantitat`*, `unitat`, `data`*, `qui`, `nota` |
| `persona` | someone the user knows | `nom`*, `telefon`, `aniversari` (date), `relacio`, `nota` |
| `nota` | a piece of free text: a note, a diary entry | `text`*, `data`, `titol` |
| `prestec` | a thing or money lent | `que`*, `a_qui`*, `data`, `retornat` (true/false), `data_retorn`, `import` |
| `obra` | a book, film, series, game… read, seen or wanted | `titol`*, `autor`, `estat` (e.g. "llegit", "pendent"), `data`, `valoracio` (number), `categoria` |
| `recepta` | a dish and how to make it | `nom`*, `minuts`, `persones`, `ingredients` (list), `categoria` |
| `encarrec` | a job or order placed with or by someone: a repair, a commission, a supplier order | `que`*, `qui` (the client or supplier), `preu`, `data_entrega`, `fet` (true/false), `urgent` (true/false), `detall` |

Dates are "YYYY-MM-DD".
