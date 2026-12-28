# tauri-plugin-foreground-service

Android takes the network from an app nobody sees, on some phones within
seconds, and soon stops it. This keeps the app running while work the person
began goes on, behind a notification that says so. The plugin knows nothing of
the work: the app says when it begins and ends, and what the notification says.

```ts
import { start, stop } from 'tauri-plugin-foreground-service-api';

await start({
	title: 'Working on your tool…',
	channelName: 'Work under way',
	icon: 'ic_notification',
});
try {
	await work();
} finally {
	await stop();
}
```

- `start` has to be called while the app is on screen. Called again, it changes
  the notification.
- There is one service: whoever calls `stop` ends it for all.
- It ends with the app: closing the app stops it, and Android never starts it
  again on its own.
- On other systems both calls do nothing.
- Without the permission to show notifications the service works all the same,
  unseen. The plugin doesn't ask for it.

The service is of Android's type `dataSync`: 6 hours a day at most while the app
is hidden, and Google Play asks for a declaration, with a video, of what it is
used for.

In the app: `.plugin(tauri_plugin_foreground_service::init())`, and
`foreground-service:default` in a capability.
