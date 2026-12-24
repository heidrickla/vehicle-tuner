# vehicle-tuner

Reads, logs and changes settings on a 2016 Ford F-150 through an OBDLink MX adapter, from a browser dashboard on your computer or phone. It also reads a 2016 Dodge Durango.

| Dashboard | Settings, on a phone |
|---|---|
| ![Dashboard: battery gauge, voltage history, trouble codes, engine gauges](docs/screenshots/dashboard.jpg) | ![Settings: tire size selection, auto stop-start and Bambi mode toggles](docs/screenshots/dashboard-settings-phone.jpg) |

## Install

```
cargo install --locked --git https://github.com/heidrickla/vehicle-tuner vt-dash vt-probe vt-log asbuilt
```

## Try it without a vehicle

From a clone of this repository, on invented data:

```
vt-dash --data crates/vt-dash/demo
```

Open http://127.0.0.1:7320, choose Connection, then Use the simulated vehicle. Settings can be changed there, and the Options button makes the simulated truck refuse, garble or lose a write.

## What it does

| Feature | Details |
|---|---|
| Live dashboard | battery voltage and its history, engine gauges, trouble codes, and every module with its part numbers |
| F-150 settings | toggles, selections and numbers for what the as-built map describes: tire size, auto stop-start, Bambi mode, daytime running lights, door locks, remote start time, headlight delay, seat belt chime and more |
| Checked changes | a change needs the right VIN and a parked truck; the old value is saved first, the new one is read back, and Restore puts the old one back |
| Instrument cluster unlock | the cluster's security key is sent before a change to it |
| Safety locks | the steering, airbag and brake modules are never written to, nor are settings that could lock the steering or keep the truck from starting |
| Whole-vehicle read | identification, as-built blocks and stored codes of every module, saved as JSON with a replayable recording |
| Logging | live values beside the phone's GPS, motion and barometer, and a speedometer check that works out the tire's true rolling circumference |
| As-built tools | decode Ford's factory file for a VIN and compare it with what the truck holds |
| Phone app | OBD Bridge links the adapter over Bluetooth, and the phone's sensors, to a console-bridge relay ([android/README.md](android/README.md)) |
| Module maps | networks, modules and settings of the F-150, the Durango and a 2021 GMC Sierra 1500 ([docs/map/](docs/map/)) |

Settings on the Durango are listed with their options but cannot be read or changed.

## Connect to a vehicle

| Adapter reached by | Command |
|---|---|
| Wi-Fi | `vt-dash --adapter tcp:<adapter address>:35000` |
| USB or Bluetooth serial port | `vt-dash --adapter serial:<port>` |
| the phone app and a relay | `vt-dash --adapter relay:<relay address>/pixel-obd` |

To open the dashboard on a phone, add `--bind 0.0.0.0:7320` and use the link it prints, with the computer's address in place of 0.0.0.0. The link holds an access key. The connection is plain HTTP, so use it only on a network you trust.

The command-line tools are described in [docs/usage.md](docs/usage.md).

## Requirements

| Part | Needs |
|---|---|
| Computer | Rust 1.98 or newer; built and tested on Linux |
| Adapter | OBDLink MX (STN11xx, ELM327 command set) |
| F-150 settings | the as-built map, which you build from the community FORScan spreadsheet; it has no stated license, so it is not included ([As-built data](docs/usage.md#as-built-data)) |
| Phone app | Android 12 or newer with Bluetooth; JDK 17 and the Android SDK to build it |

A wrong setting can cause trouble codes or odd behavior. Change one at a time, on a vehicle you own.

## Docs

| Doc | Covers |
|---|---|
| [docs/dashboard.md](docs/dashboard.md) | running the dashboard, where its settings come from, how a change is made, what is locked |
| [docs/usage.md](docs/usage.md) | the command-line tools, as-built data, troubleshooting |
| [docs/core.md](docs/core.md) | transports, the guard every command passes, logging and file formats |
| [docs/map/](docs/map/) | module, network, protocol and as-built maps per vehicle |
| [docs/decisions.md](docs/decisions.md) | the project's settled decisions |
| [docs/development.md](docs/development.md) | building, gates and conventions for changes |

## License

MIT, see [LICENSE](LICENSE).
