# This tool is who the person is

It has no page: the app asks for the name and the picture in a form of its own,
and writes them here. It is not among the person's tools in the launcher, and
can't be deleted.

- `identity`, the only topic, private, made the first time the app saves.
  Nothing of this tool goes in a topic in the open:
  - `set-identity` `{ name }`: all of it each time, the latest counts. The
    picture, a square JPEG, is the operation's only blob, if there is one.
- `functions/identity` tells other tools, and the app, the name and the picture.
  Its definition is word for word that of every tool that asks: never change it,
  add another function beside it.

The app writes `set-identity` and calls `identity` as they are here: keep both, and
the topic, as they are. Something else other tools could ask, such as a birthday,
has its own operation and its own function, since the person lets each tool know
each thing.
