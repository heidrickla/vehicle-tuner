# vehicle-tuner

Read-only diagnostics, live data logging and as-built decoding for a 2016 Ford F-150 through an OBDLink MX adapter, with an Android bridge app and module maps for the F-150, a 2016 Dodge Durango and a 2021 GMC Sierra 1500.

| Relay, paired devices, controls | Phone sensors and log |
|---|---|
| ![OBD Bridge: relay pairing, paired devices, Connect and Disconnect, link status](docs/screenshots/bridge-relay-and-devices.png) | ![OBD Bridge: phone sensor session, recording state and the log](docs/screenshots/bridge-sensors-and-log.png) |

## Install

```
cargo install --locked --git https://github.com/heidrickla/vehicle-tuner vt-probe vt-log asbuilt
```

This installs `vt-probe`, `vt-log`, `asbuilt-import`, `asbuilt-factory` and `asbuilt-diff`. The phone app builds from `android/` ([android/README.md](android/README.md)).

## Example

A first read played back from the recorded fixture, which touches no hardware (run from a clone of this repository):

```
$ vt-probe crates/vt-probe/tests/fixtures/fixture-profile.json replay:crates/vt-probe/tests/fixtures/first-read.replay.jsonl --no-record
adapter: ELM327 v1.4b / STN1151 v4.2.1 / OBDLink MX r2.1
VIN: 1FTEW1CP4GKF12345
bus HS-CAN (pins 6/14): 500000 bit/s
bus MS-CAN (pins 3/11): 500000 bit/s
  FCIM 7A7: on hs, 2 identification reads, 1 as-built blocks, 1 stored DTCs U3000-49 (1 supported)
  ACM 727: on ms, 2 identification reads, 1 as-built blocks, 2 stored DTCs B1A01-00 U0155-13 (2 supported)
  DDM 740: no answer on ["hs", "ms"]
  PCM 7E0: on hs, 2 identification reads, 0 as-built blocks, no stored DTCs (0 supported)
snapshot: vt-probe-fixture-f150-<UTC time>.json
```

The VIN in the fixtures is invented.

## Requirements

| Part | Needs |
|---|---|
| CLIs | Rust 1.98 or newer; built and tested on Linux |
| Vehicle link | An OBDLink MX (STN11xx, ELM327 command set), reached over TCP (the Wi-Fi model), a serial port (USB or Bluetooth SPP), or the phone app through a console-bridge relay |
| Phone app | Android 12 (API 31) or newer with Bluetooth; JDK 17 and the Android SDK to build it |
| As-built decoding | Optional: an as-built map built from the community FORScan spreadsheet, and the vehicle's factory as-built file ([As-built data](#as-built-data)) |

## Path

```
OBDLink MX ── Bluetooth SPP ── Android phone, OBD Bridge app
                                 │ outbound TCP: pixel-obd (adapter bytes), pixel-sensors (GNSS, motion, barometer)
                                 ▼
                       console-relay (Home Assistant add-on, <relay-host>)
                                 ▲
                                 │ pixel-obd as writer, pixel-sensors read-only
                       vt-probe, vt-log on the desktop
```

The phone joins the adapter to the console-bridge relay, so the desktop reaches the vehicle from any network that reaches the relay. A direct TCP or serial link needs no phone. Every line the desktop sends passes one read-only guard ([docs/core.md](docs/core.md), Read-only guard).

## Use

| Job | Command |
|---|---|
| First read of a vehicle | `vt-probe ford-f150-2016 relay:192.0.2.10/pixel-obd --token-file <file>` |
| First read over the MX Wi-Fi | `vt-probe ford-f150-2016 tcp:<adapter address>:35000` |
| Log live data with the phone's sensors | `vt-log record ford-f150-2016 relay:192.0.2.10/pixel-obd --phone relay:192.0.2.10/pixel-sensors --pids 0D,0C` |
| Speedometer and tire size from a log | `vt-log speedo <recording> --tire-mm <circumference>` |
| Rebuild the as-built map from the spreadsheet | `asbuilt-import [xlsx] [json]` |
| Decode Ford's factory as-built file for a VIN | `asbuilt-factory [ab] [map json] [markdown]` |
| Compare a snapshot's as-built lines with the factory file | `asbuilt-diff <snapshot json> [ab] [map json]` |

`ford-f150-2016` is the built-in profile; it names the example VIN, so a real truck needs a copy of `crates/vt-diag/profiles/ford-f150-2016.json` with its own `vin` and `tire_circumference_mm`, passed by path. The `asbuilt` tools default to `data/source/FORScan2015-2020F150s-Livnitup.xlsx`, `data/source/factory.ab`, `data/source/f150-2015-2020.json` and `data/source/factory.md`, run from the repository's top. Without `--token-file`, the relay token is read from `~/.console-bridge/cli-token`. `vt-probe` and `vt-log` exit 0 when done, 1 when the run stopped early or the VIN read is not the profile's vehicle, and 2 on a usage or connection error.

| Tool | What it does |
|---|---|
| `vt-probe` | Identifies the adapter, reads the VIN, finds each bus's bit rate, then reads every profile module's identification DIDs, as-built blocks and stored DTCs; writes a JSON snapshot and a replayable recording |
| `vt-log record` | Logs mode 01 PIDs at a set interval, beside the phone's GNSS, motion and barometer stream |
| `vt-log speedo` | Compares the PCM's speed with GNSS over steady stretches and derives the rolling circumference |
| `asbuilt-import` | Parses all 55 sheets of the FORScan spreadsheet into a typed as-built map |
| `asbuilt-factory` | Decodes a factory `.ab` file against the map: sheet choices, checksums, tire, axle and drivetrain fields, every decoded field |
| `asbuilt-diff` | Lists the as-built lines a snapshot changed against the factory file of the same VIN |

## As-built data

The as-built tools read data this repository does not ship; it goes in `data/source/`, which git ignores.

| File | Where to get it |
|---|---|
| `data/source/factory.ab` | Ford's factory as-built file for your VIN, from the as-built data page of the [Motorcraft service site](https://www.motorcraftservice.com/AsBuilt) |
| `data/source/FORScan2015-2020F150s-Livnitup.xlsx` | The community FORScan spreadsheet for 2015-2020 F-150s, shared on the FORScan forum and elsewhere (a public copy is on [Scribd](https://www.scribd.com/document/586086720/FORScan-2015-2020-F150s-Livnitup)); it has no stated license, so it and the map built from it are not distributed here |
| `data/source/f150-2015-2020.json` | Built from the spreadsheet: `asbuilt-import` |

Without the map, `asbuilt-factory` and `asbuilt-diff` still read the factory file and compare lines, say on stderr that no map was found, and list changed lines without field names.

## Troubleshooting

| Symptom | Fix |
|---|---|
| `vt-probe: cannot open tcp:...: Connection refused` or a timeout | The adapter or bridge is not reachable at that address: join the MX's Wi-Fi network, or use `serial:` for a Bluetooth or USB port |
| `cannot read the CLI token at ...` | The relay transport needs the relay's CLI token: pass `--token-file <file>` or place it at `~/.console-bridge/cli-token` |
| Exit 1 with a VIN mismatch | The profile names another vehicle: use a profile file with this vehicle's VIN |

## Layout

| Path | Holds |
|---|---|
| `crates/vt-link` | transports (TCP, serial, relay, replay), the recorder, the read-only guard, the STN/ELM command layer, ISO-TP |
| `crates/vt-diag` | OBD and UDS reads, NRC names, DTC codes, vehicle profiles |
| `crates/vt-probe` | `vt-probe`, the first read of every module |
| `crates/vt-log` | `vt-log`, live logging and the speedometer and tire check |
| `crates/asbuilt` | the as-built map and the factory-file decoder |
| `crates/console-proto` | the console-bridge relay's frame format, vendored from console-bridge ([its README](crates/console-proto/README.md)) |
| `android/` | the OBD Bridge app and its `relay-client` and `qr` modules |
| `data/source/` | local inputs, reads and the as-built map (gitignored; [As-built data](#as-built-data)) |
| `tools/install-phone-app.sh` | builds the app with its relay pairings and installs it over adb; `--unpaired` builds one with none |

## Docs

| Doc | Covers |
|---|---|
| [docs/core.md](docs/core.md) | the diagnostic core: transports, guard, command and diagnostic layers, logger, probe, formats |
| [docs/decisions.md](docs/decisions.md) | the project's settled decisions |
| [docs/map/](docs/map/) | module, network, protocol and as-built maps per vehicle |
| [android/README.md](android/README.md) | the phone app: pairing, the service, the sensor stream, installs |
| [docs/development.md](docs/development.md) | contribution guide: gates and conventions for changes |

## Build and gates

| Part | Command |
|---|---|
| Rust | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run`, `cargo deny check` |
| Rust, with the local data | `cargo nextest run --run-ignored all` where `data/source/` holds the spreadsheet, the map and `factory.ab` |
| Android | `cd android && ./gradlew testDebugUnitTest assembleDebug` |

## License

MIT, see [LICENSE](LICENSE).
