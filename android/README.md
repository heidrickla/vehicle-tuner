# OBD Bridge (Android)

An Android app that joins the paired OBDLink MX (Bluetooth Classic, SPP) to the console-bridge relay, a Home Assistant add-on (`192.0.2.10` in the examples). The phone dials out to the relay's phone port, so the desktop's diagnostic core reaches the vehicle from any network that reaches the relay, with no adb in the data path.

| Relay, paired devices, controls | Phone sensors and log |
|---|---|
| ![OBD Bridge: relay pairing, paired devices, Connect and Disconnect, link status](../docs/screenshots/bridge-relay-and-devices.png) | ![OBD Bridge: phone sensor session, recording state and the log](../docs/screenshots/bridge-sensors-and-log.png) |

The bridge copies bytes both ways unchanged. It never reads, filters or rewrites the stream; the desktop's read-only guard does that.

While the adapter link is up, the app also records the phone's sensors (GNSS, motion, barometer) and sends them over a second relay session, `pixel-sensors`, so a calibration or tuning run logs them beside the vehicle's data (`vt-log record`, docs/core.md).

## Path

```
OBDLink MX ── RFCOMM (SPP) ── Pixel, OBD Bridge app
                                 │ outbound TCP, console-bridge frames
                                 ▼
                       console-relay (HA add-on, 192.0.2.10:7300 phones, :7301 clients)
                                 ▲
                                 │ CLI client: pixel-obd as writer, pixel-sensors read-only
                       vehicle-tuner core on the desktop (vt-probe, vt-log)
```

The sensor stream takes the same route as a phone session of its own: the phone dials out with the `pixel-sensors` token and sends newline-delimited JSON as DATA; nothing comes back.

## What it does

| Part | Behaviour |
|---|---|
| Adapter | Chosen from the phone's paired (bonded) devices; the choice is remembered, and each attempt checks it is still paired. RFCOMM to SPP UUID `00001101-0000-1000-8000-00805F9B34FB`. |
| Relay link | One TCP stream to the relay, with the console-bridge frame format and phone HELLO (`role` phone, `token`, `name`, `app_version`). PING after 15 s idle, closed after 45 s silent, redialled with backoff from 1 s to 30 s. |
| Pairing | Built in or scanned, and optional. A build made by `tools/install-phone-app.sh` carries its pairing and installs it on first launch and again whenever its token changes; a QR scan (`console-relay:pair?relay=<host:port>&name=<name>&token=<hex>`) replaces it until the next such build, and a running bridge takes the new pairing at once, with a new relay link and the adapter link made again. Unpaired, the adapter link still comes up for use on the phone and nothing is relayed. Stored encrypted (EncryptedSharedPreferences); the token is never shown or logged. |
| Start | Launching the app starts the service: the relay session opens at once, as console-bridge keeps its session with no cable, and the adapter link is joined to it when the adapter answers. With one bonded device named OBDLink, it is chosen without asking. |
| Bytes | Adapter bytes go to the relay as DATA; DATA from the relay goes to the adapter. Unchanged both ways. |
| STATUS | `{"usb":"connected","driver":"<adapter name>","transport":"bluetooth","paused":false}` while the adapter link is joined, sent when the session opens and when the adapter connects; `usb` is `none` with no adapter. The relay requires `usb` and ignores fields it does not know. |
| LINE, BREAK | Ignored and logged: RFCOMM has no baud rate, framing or break signal, since the adapter's serial side is inside it. Nothing reaches the adapter and nothing is sent back. |
| Relay drops | The Bluetooth link stays up and the relay is redialled. Adapter bytes with no session, and relay bytes with no adapter, are discarded and counted, so neither side gets a stale reply. |
| Bluetooth drops, or the adapter is out of reach | The relay session stays and reports `usb` `none`; the service retries the adapter with backoff from 5 s to 60 s. Disconnect stops both. |
| Service | Foreground service of type `connectedDevice`. Its state changes on one owner thread (`BridgeController`); each relay link and its adapter retry form a run, and a stopped or replaced run is retired whole, so nothing it reports later changes the next. A stop finishes within 2 s even when the relay has stopped reading: the relay link is closed if the last STATUS cannot go, and the bridge stops on a thread of its own. A partial wake lock and a low-latency Wi-Fi lock are held only while the adapter link and the relay session are both open. Android honours the Wi-Fi lock while the screen is on, so the screen is best left on for a long read. |
| Sensors | A recorder runs while the adapter link is up (the vehicle is on) and stops when it drops, so the phone is not streaming all day. It has its own relay link, session `pixel-sensors`, redialled like the adapter's; STATUS reports `usb` `connected` while recording, with driver `phone sensors`. Samples are batched into a few lines a second and queued for about two minutes, so a relay outage loses nothing; past that the oldest go and the next line says how many. A sensor the phone lacks or Android refuses is reported off with the reason, and the rest carry on. |
| Screen | Relay pairing with Scan pairing QR and Wireless debugging (opens Android's Wireless debugging screen, for adb pairing to install a build), paired devices, Connect and Disconnect, Bluetooth link, relay session, bytes each way, discarded bytes, the phone sensors (session, recording, lines sent and dropped, each sensor on or off with why, and Allow location while GNSS lacks it) and a short log. Dark by default, with a Light toggle. |

## Sensors

| Id | Android sensor | Rate | Why |
|---|---|---|---|
| `gps` | GNSS provider, fixes at its fastest (`LocationRequest` interval 0, high accuracy) | as fast as the chip gives, about 1 Hz | Ground speed with its accuracy for the speedometer and tire size; position, altitude and bearing. Each fix carries its own GNSS time. |
| `gnss` | GNSS status | at most 1 Hz | Satellites in view and used, and the mean C/N0 of those used: how far to trust a fix. |
| `accel` | accelerometer | 100 Hz | Launch, braking and the torque dip at each shift. |
| `gyro` | gyroscope | 100 Hz | Body pitch under launch and braking on the lifted truck; turns, to leave out of straight-line runs. |
| `linear_accel` | linear acceleration | 50 Hz | Android's acceleration with gravity removed, read as the truck's acceleration on a tilted mount. |
| `gravity` | gravity | 10 Hz | How the phone sits in its mount, and road grade. Slow-changing, so a low rate. |
| `pressure` | barometer | 10 Hz | Ambient pressure: the boost reference (MAP less ambient) beside the PCM's PID 33, and climbs. |

Left out: the magnetometer (the truck's steel and the mount distort it, and GNSS bearing gives heading when moving), ambient temperature and humidity (a Pixel has neither), the microphone (it would need a recording permission, and RPM is a PID), and the uncalibrated and rotation-vector variants (the calibrated sensors and gravity carry the same). Motion sensors stay at 200 Hz or less, so no high-rate permission is needed. At these rates the stream comes to about 9 KB/s while recording (reckoned from the line format). The relay keeps every session's DATA in its 30-day transcripts, so an hour of driving adds about 30 MB there.

Each registration with Android (a motion sensor's listener, the GNSS fix listener, the GNSS status callback) is held on its own in `Registrations`: whatever Android took is undone when recording stops, and the two GNSS registrations are taken together, so if the status callback throws or is declined the fix listener is removed again and GNSS is reported off with why. `RegistrationsTest` runs this against a fake `LocationPort` whose second registration throws.

## Permissions

| Permission | Why |
|---|---|
| `BLUETOOTH_CONNECT` (shown as Nearby devices) | List bonded devices and open the RFCOMM socket. Asked at first launch. |
| `CAMERA` | Scan the pairing QR. Asked when the scan screen opens. Frames are decoded on the phone and kept nowhere. |
| `INTERNET` | The one outbound link to the relay. |
| `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_CONNECTED_DEVICE`, `WAKE_LOCK` | Keep the link while the app is in the background. Granted at install. |
| `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION` | GNSS speed and position for the sensor stream. Asked once at first launch, after Nearby devices, with the reason on the Sensors card; refused, or approximate only, GNSS is reported off with why and everything else carries on, and the card's Allow location asks again. |
| `FOREGROUND_SERVICE_LOCATION` | GNSS keeps recording with the screen off. The service adds the location type only once location is allowed, as Android refuses it before. Background location is not asked for. |

The motion sensors and the barometer need no permission. There is no scan permission: the app uses bonded devices only. Notification permission is not requested; the service still runs and shows under Active apps in the quick settings. `ACCESS_LOCAL_NETWORK` is not requested: the app expects a routed relay, off the phone's own Wi-Fi subnet, as the console-bridge app does.

## Pairing

The relay mints one token per phone name. `pixel-obd` is its own name, beside the console-bridge app's `pixel`, so pairing it leaves `pixel` alone; `pixel-sensors` is a third name, for the sensor stream. Each name is its own session on the relay with no change to it: the relay keeps phone tokens by name in `tokens.json` (`phones`), mints one with `swcon pair <name>`, and opens a session for each name that says HELLO with its token (console-bridge `relay/src/tokens.rs`, `state.rs`). Minting again replaces that name's token, so the phone needs the new pairing.

The phone keeps two pairings, encrypted: the adapter's under the first release's keys, so an update keeps it, and the sensor session's under `sensors.`. A QR scan replaces the adapter's pairing only; the sensor session comes with a build.

Built in, the usual route:

| Step | Where | What |
|---|---|---|
| 1 | Desktop | Once per name, or to replace a token: `swcon pair pixel-obd --save-token <tmp file>` and `swcon pair pixel-sensors --save-token <tmp file>`, then delete the files. |
| 2 | Desktop | `tools/install-phone-app.sh`: takes the relay's address and SSH login from `tools/install-phone-app.env` (gitignored; copy `tools/install-phone-app.env.example`) or the environment, reads the `pixel-obd` and `pixel-sensors` tokens (`SENSOR_RELAY_NAME=` builds without the sensor session) from the relay add-on's `tokens.json` over SSH, as console-bridge's `tools/fetch-cli-token.sh` reads the CLI token, builds with it in gradle's environment only, and runs `adb install -r` (adb only installs the app; it carries nothing to the relay). The build and gradle's project cache go to `vehicle-tuner/token-build` under `%LOCALAPPDATA%` or `~/.cache`, so no file in the checkout holds the token; the script refuses an output path inside the checkout. `--no-install` builds only. |
| 3 | Desktop | Builds in the checkout (`gradlew assembleDebug`, the tests) are unpaired. Gradle itself refuses `RELAY_TOKEN` or `SENSOR_RELAY_TOKEN` in its environment unless every project's build directory (`-PbuildRoot`) and its project cache (`--project-cache-dir`) are outside the checkout, so a hand build with a token left in the shell fails before it writes anything; `tools/check-token-guard.sh` checks each case with a throwaway token in a scratch copy. |

To share an APK (Dropbox, Play testing), use a build with no pairing: `tools/install-phone-app.sh --unpaired` builds one to `vehicle-tuner/unpaired-build` under the same folder with no SSH and no adb, marked `-Punpaired` so gradle refuses any token in its environment, and fails unless both token fields compiled into it are empty. Installed over a paired build it keeps both of the phone's pairings: a build without a pairing never writes the stored one (`PairingSlotTest`). Debug builds from one desktop are signed with its debug key (`~/.android/debug.keystore`), so either build updates the other in place.

By QR, without a new build:

| Step | Where | What |
|---|---|---|
| 1 | Desktop | `swcon pair pixel-obd --save-token pixel-obd.token` |
| 2 | Desktop | `{ printf 'console-relay:pair?relay=192.0.2.10:7300&name=pixel-obd&token='; tr -d '\r\n' < pixel-obd.token; } \| qrencode -t PNG -o pair.png` |
| 3 | Desktop | Open `pair.png` on the screen. |
| 4 | Phone | OBD Bridge, Scan pairing QR (or Pair again), allow the camera, point it at the code. The screen shows "Paired as pixel-obd with 192.0.2.10:7300". |
| 5 | Desktop | Delete `pair.png` and `pixel-obd.token`. |

## Using it

| Step | Where | What |
|---|---|---|
| 1 | Phone | Pair the OBDLink MX in Android's Bluetooth settings. |
| 2 | Phone | Open OBD Bridge and allow Nearby devices. The relay session shows "open" and the Bluetooth link connects when the truck's ignition powers the MX. Choose another adapter and press Connect only to change it. |
| 3 | Desktop | The core connects to `192.0.2.10:7301` as a CLI client (HELLO with `role` cli and the CLI token), sends `ATTACH {"session":"pixel-obd","write":true,"replay":false}`, then exchanges DATA frames with the adapter (ELM327/STN AT commands and replies). |

The relay keeps a transcript of every DATA byte per session for 30 days, as for console sessions (`transcripts/<session>/` in the add-on's config folder).

## Build and test

| Command (in `android/`) | Result |
|---|---|
| `gradlew testDebugUnitTest` | JVM tests for all three modules. |
| `gradlew assembleDebug` | `app/build/outputs/apk/debug/app-debug.apk` |

Needs JDK 17 and the Android SDK (`ANDROID_HOME`). Package `com.heidrickla.vehicletuner.bridge`, minSdk 31, targetSdk 37. `RelayInteropTest` runs against a real console-relay when `CONSOLE_RELAY_E2E=<data dir>|<phone port>|<cli port>` is set (a relay started with `--bind 127.0.0.1` and a scratch data directory), and is skipped otherwise.

## Modules

| Module | Role |
|---|---|
| `relay-client` | The console-bridge phone client: frames, HELLO, STATUS, pairing QR format, keepalive and redial. No Android types, so it can move into the console-bridge app. |
| `qr` | A QR decoder written for this app (versions 1 to 40, all levels, numeric, alphanumeric and byte), tested against output of two other encoders (qrencode and the Rust qrcode crate). No scanner library or Play service. |
| `app` | The adapter link (`BluetoothEndpoint`), the bridge (`Bridge`), the service's state (`BridgeController`), the foreground service, the pairing scan screen (CameraX) and the main screen. |
