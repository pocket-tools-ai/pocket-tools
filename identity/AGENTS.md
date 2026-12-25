# This tool is who the person is

Never change it while you edit another tool: the app puts its own files back each
time it starts, and what you added would be gone. Use the functions it has.

It comes with the app, which installs it, asks for it to be filled in before
anything else, and opens it from the account page, behind the person's picture
in the launcher. It is not among their tools there, and can't be deleted: see
`docs/identity.md` in the app's repository.

- `identity`, the only topic, private and made with `createSpace` the first
  time it is saved. Nothing of this tool goes in a topic in the open:
  - `set-identity` `{ name }`: all of it each time, the latest counts. The
    picture, a square JPEG, is the operation's only blob, if there is one.
- `functions/identity` tells other tools the name and the picture. Its
  definition is word for word that of every tool that asks: never change it,
  add another function beside it.

For whoever changes it in the app's repository: something else other tools could
ask, such as a birthday, has its own operation and its own function, since the
person lets each tool know each thing.
