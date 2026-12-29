# tauri-plugin-install-referrer

A link to an app on the Play Store can carry a text for it:

```
https://play.google.com/store/apps/details?id=<the app>&referrer=<the text, percent-encoded>
```

This plugin reads that text once the app is installed, through Google's [Play
Install Referrer](https://developer.android.com/google/play/installreferrer).
It goes from the link to the app within the phone: no server takes part.

```rust
use tauri_plugin_install_referrer::InstallReferrerExt;

if let Some(referrer) = app.install_referrer().pending().await? {
    // … use it, and once it is of no more use:
    app.install_referrer().mark_as_handled().await?;
}
```

- `pending` gives the same text each time the app starts, until
  `mark_as_handled`: an app closed before it used it has it the next time.
- An app installed without such a link gets `None`, or a text that the store
  makes up, such as `utm_source=google-play&utm_medium=organic`.
- It is an error when the store can't be asked now: ask again the next time.
- That it was handled is kept where Android's backups don't reach. An app
  installed again from another link gets that one's text.
- The store keeps the text for 90 days.
- On other systems there is never one.

In the app: `.plugin(tauri_plugin_install_referrer::init())`. It has no
commands, so no capability names it.

## Tests

`just test-install-referrer`, in the `androidDev` shell, runs the plugin with
Google's own library on this computer, against a made-up Play Store that
answers as the real one does: over the same service, by the interface that
Google [documents](https://developer.android.com/google/play/installreferrer/igetinstallreferrerservice).
That the real store hands over what a link carried is Google's part, and is
tried by hand: see [docs/deploying.md](../../docs/deploying.md).
