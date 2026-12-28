# Error reports

What goes wrong on someone's device reaches us only if they send it.
[`tauri-plugin-sentry-reporting`](https://github.com/dash-chat/tauri-plugin-sentry-reporting),
which Dash Chat uses too, keeps two rules: nothing leaves the device until the
person presses Send, and the app says "sent" only once Sentry has it. Without a
connection the report waits on the device, across restarts, and goes when there
is one.

The app offers to send:

- **An error it tells them of.** `alertFailure` (`ui/src/lib/dialogs.ts`) puts
  "Send a report" in the dialog, unless the app refused what it was asked,
  which is an answer, or could not reach the relay, as with no connection:
  neither is for us to fix in the app.
- **A panic**, the next time the app starts. The plugin keeps one from the
  moment it happens, also when only a task of the app's broke and the app went
  on. Not those of a push handled before the app starts.
- **A crash outside Rust on Android**, also the next time it starts, in the same
  question: the stack running out, a fault in a library, an exception in Kotlin.
  No panic hook runs then, so `CrashesOutsideRust.kt` keeps the exception, or
  asks Android for the record it made of the crash, which has the stack from
  Android 12 on. A crash before the app was last updated is not offered. The
  stack is in the report's additional data.

A report carries the error, the system and the build it happened on, and the
app's latest log, as they are: nothing is redacted, and the question the person
answers says so. Leave out of the log what gives access to something, as a
tool's link does. The log is at most the last two files of 2 MB. The build is
named by its version and its commit.

## Turning it on

Create a project in Sentry (platform Rust) and set `SENTRY_DSN` to its DSN in
`.env.production`; the app is built with it, and keeps reports under the `ENV`
it was built with as Sentry's environment. A build without it offers no
reports. To try it in development, `SENTRY_DSN=… just dev`.
