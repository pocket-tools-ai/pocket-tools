# Error reports

What goes wrong on someone's device reaches us only if they send it.
[`tauri-plugin-sentry-reporting`](https://github.com/dash-chat/tauri-plugin-sentry-reporting),
which Dash Chat uses too, keeps two rules: nothing leaves the device until the
person presses Send, and the app says "sent" only once Sentry has it. Without a
connection the report waits on the device, across restarts, and goes when there
is one.

The app offers to send:

- **An error it tells them of.** `alertFailure` (`ui/src/lib/dialogs.ts`) puts
  "Send a report" in the dialog, unless the app refused what it was asked:
  that is an answer, not something for us to fix.
- **A panic**, the next time the app starts. The plugin keeps one from the
  moment it happens, also when only a task of the app's broke and the app went
  on. Not those of a push handled before the app starts.

A report carries the error, the system and the build it happened on, and the
app's latest log, with whatever matches `REDACTED`
(`src-tauri/src/error_reports.rs`) taken out: keys and hashes, links to tools,
session tokens, addresses, and names of files and of the computer's user. No
pattern finds a tool's name or what someone wrote in it: don't log them.

## Turning it on

Create a project in Sentry (platform Rust) and set `SENTRY_DSN` to its DSN in
`.env.production`; the app is built with it, and keeps reports under the `ENV`
it was built with as Sentry's environment. A build without it offers no
reports. To try it in development, `SENTRY_DSN=… just dev`.
