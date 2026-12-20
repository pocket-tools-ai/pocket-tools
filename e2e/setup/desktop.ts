import dbus from 'dbus-next';
import { type ChildProcess, spawn } from 'node:child_process';
import { writeFile } from 'node:fs/promises';
import path from 'node:path';

/** A notification the app asked the desktop to show. */
export type DesktopNotification = {
	appName: string;
	summary: string;
	body: string;
};

const { Interface } = dbus.interface;

/** The freedesktop notification service a desktop runs, as far as the app
 * uses it: it keeps what it is asked to show. */
class Notifications extends Interface {
	shown: DesktopNotification[] = [];

	Notify(
		appName: string,
		replacesId: number,
		_icon: string,
		summary: string,
		body: string,
	): number {
		this.shown.push({ appName, summary, body });
		return replacesId || this.shown.length;
	}

	GetCapabilities(): string[] {
		return ['body'];
	}

	GetServerInformation(): string[] {
		return ['eines-e2e', 'einesdebutxaca', '1', '1.2'];
	}

	CloseNotification(_id: number) {}
}

Notifications.configureMembers({
	methods: {
		Notify: { inSignature: 'susssasa{sv}i', outSignature: 'u' },
		GetCapabilities: { inSignature: '', outSignature: 'as' },
		GetServerInformation: { inSignature: '', outSignature: 'ssss' },
		CloseNotification: { inSignature: 'u', outSignature: '' },
	},
});

/** One person's desktop session: its own D-Bus session bus, with a
 * notification service on it, so what the app shows on it is known and kept
 * apart from every other device's. */
export class Desktop {
	readonly busAddress: string;
	private daemon: ChildProcess;
	private bus: dbus.MessageBus;
	private notifications: Notifications;

	private constructor(
		busAddress: string,
		daemon: ChildProcess,
		bus: dbus.MessageBus,
		notifications: Notifications,
	) {
		this.busAddress = busAddress;
		this.daemon = daemon;
		this.bus = bus;
		this.notifications = notifications;
	}

	/** Starts the session bus with its socket in `dir`. */
	static async start(dir: string): Promise<Desktop> {
		const busAddress = `unix:path=${path.join(dir, 'session-bus')}`;
		// A session bus of its own making: `--session` reads the system's
		// /etc/dbus-1/session.conf, which a CI runner may not have.
		const config = path.join(dir, 'session-bus.conf');
		await writeFile(
			config,
			`<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>${busAddress}</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
`,
		);
		const daemon = spawn(
			'dbus-daemon',
			[`--config-file=${config}`, '--nofork', '--print-address'],
			{ stdio: ['ignore', 'pipe', 'inherit'] },
		);
		// It prints the address once it listens; one that can't start says so.
		await new Promise<void>((resolve, reject) => {
			daemon.stdout!.once('data', () => resolve());
			daemon.once('error', reject);
			daemon.once('exit', code =>
				reject(new Error(`dbus-daemon exited with ${code}`)),
			);
		});
		const bus = dbus.sessionBus({ busAddress });
		const notifications = new Notifications('org.freedesktop.Notifications');
		bus.export('/org/freedesktop/Notifications', notifications);
		await bus.requestName('org.freedesktop.Notifications', 0);
		return new Desktop(busAddress, daemon, bus, notifications);
	}

	/** Everything the desktop was asked to show, oldest first. */
	get shown(): DesktopNotification[] {
		return [...this.notifications.shown];
	}

	stop() {
		this.bus.disconnect();
		this.daemon.kill();
	}
}
