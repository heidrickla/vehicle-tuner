# vehicle-tuner

Diagnostics, a dashboard, live data logging and as-built decoding for a 2016 Ford F-150 and a 2016 Dodge Durango through an OBDLink MX adapter, with an Android bridge app and module maps for both and a 2021 GMC Sierra 1500. It only reads: settings can be changed on a simulated vehicle, and on a real one once a write has been proven there.

| Dashboard | Settings, on a phone |
|---|---|
| ![Dashboard: battery gauge, voltage history, trouble codes, engine gauges](docs/screenshots/dashboard.jpg) | ![Settings: tire size selection, auto stop-start and Bambi mode toggles](docs/screenshots/dashboard-settings-phone.jpg) |

| Relay, paired devices, controls | Phone sensors and log |
|---|---|
| ![OBD Bridge: relay pairing, paired devices, Connect and Disconnect, link status](docs/screenshots/bridge-relay-and-devices.png) | ![OBD Bridge: phone sensor session, recording state and the log](docs/screenshots/bridge-sensors-and-log.png) |

## Install

```
cargo install --locked --git https://github.com/heidrickla/vehicle-tuner vt-dash vt-probe vt-log asbuilt
```

This installs `vt-dash`, `vt-probe`, `vt-log`, `asbuilt-import`, `asbuilt-factory` and `asbuilt-diff`. The phone app builds from `android/` ([android/README.md](android/README.md)).

## Example

A first read played back from the recorded fixture, which touches no hardware (run from a clone of this repository):

```
$ vt-probe crates/vt-probe/tests/fixtures/fixture-profile.json replay:crates/vt-probe/tests/fixtures/first-read.replay.jsonl --no-record
adapter: ELM327 v1.4b / STN1151 v4.2.1 / OBDLink MX r2.1
VIN: 1FTEW1CP4GKF12345
  FCIM 7A7: on hs, 2 identification reads, 1 as-built blocks, 1 stored DTCs U3000-49 (1 supported)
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

The Android bridge links the adapter and phone sensors to the console relay. Use direct TCP or serial when the desktop can reach the adapter. The core applies the same [read-only command guard](docs/core.md) to all transports.

## Use

| Job | Command |
|---|---|
| Dashboard, on saved reads and a simulated vehicle | `vt-dash`, then open http://127.0.0.1:7320 |
| Dashboard, with the adapter and for a phone | `vt-dash --adapter relay:192.0.2.10/pixel-obd --bind 0.0.0.0:7320`, then open the link it prints |
| Dashboard, on invented data | `vt-dash --data crates/vt-dash/demo` |
| First read of a vehicle | `vt-probe ford-f150-2016 relay:192.0.2.10/pixel-obd --token-file <file>` |
| First read over the MX Wi-Fi | `vt-probe ford-f150-2016 tcp:<adapter address>:35000` |
| Log live data with the phone's sensors | `vt-log record ford-f150-2016 relay:192.0.2.10/pixel-obd --phone relay:192.0.2.10/pixel-sensors --pids 0D,0C` |
| Speedometer and tire size from a log | `vt-log speedo <recording> --tire-mm <circumference>` |
| Rebuild the as-built map from the spreadsheet | `asbuilt-import [xlsx] [json]` |
| Decode Ford's factory as-built file for a VIN | `asbuilt-factory [ab] [map json] [markdown]` |
| Compare a snapshot's as-built lines with the factory file | `asbuilt-diff <snapshot json> [ab] [map json]` |

`ford-f150-2016` is the built-in example profile. For a real truck, copy `crates/vt-diag/profiles/ford-f150-2016.json`, set its `vin` and `tire_circumference_mm`, and pass the copy by path. The relay token defaults to `~/.console-bridge/cli-token`. The probe and logger exit with 0 on completion, 1 on an early stop or VIN mismatch, and 2 on a usage or connection error.

| Tool | What it does |
|---|---|
| `vt-dash` | Shows both vehicles in a browser: battery, live values, modules, trouble codes, and every setting the maps describe ([docs/dashboard.md](docs/dashboard.md)) |
| `vt-probe` | Identifies the adapter, reads the VIN, finds each bus's bit rate, then reads every profile module's identification DIDs, as-built blocks and stored DTCs; writes a JSON snapshot and a replayable recording |
| `vt-log record` | Logs mode 01 PIDs at a set interval, beside the phone's GNSS, motion and barometer stream |
| `vt-log speedo` | Compares the PCM's speed with GNSS over steady stretches and derives the rolling circumference |
| As-built tools | Import the 55-sheet FORScan map, decode factory settings and checksums, and compare snapshot lines against the factory file for the same VIN. |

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

## Docs

| Doc | Covers |
|---|---|
| [docs/core.md](docs/core.md) | the diagnostic core: transports, guard, command and diagnostic layers, logger, probe, formats |
| [docs/dashboard.md](docs/dashboard.md) | the dashboard: running it, where its settings come from, how a change is made |
| [docs/decisions.md](docs/decisions.md) | the project's settled decisions |
| [docs/map/](docs/map/) | module, network, protocol and as-built maps per vehicle |
| [android/README.md](android/README.md) | the phone app: pairing, the service, the sensor stream, installs |
| [docs/development.md](docs/development.md) | contribution guide: gates and conventions for changes |

## License

MIT, see [LICENSE](LICENSE).
