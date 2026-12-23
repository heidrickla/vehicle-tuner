# Decisions

Settled for this project.

| # | Decision |
|---|---|
| 1 | The truck: 2016 Ford F-150 XLT Sport, 2.7L EcoBoost, SuperCrew, 4x2, GVWR class 2E, Kansas City plant, 6 inch lift, 35 inch tires. The VIN in tests and fixtures, 1FTEW1CP4GKF12345, is invented. Tire size and speedometer are already set; the speedometer reads 1 to 2 mph below a GPS radar detector. |
| 1a | The second vehicle: a 2016 Dodge Durango (WD platform, FCA) with the 3.6L Pentastar V6, with the same selections as the truck (scope, adapter, AI, modes, map first). The core is vehicle-agnostic: transport, diagnostic stack, AI and UI are shared, and each vehicle is a profile of its modules, buses, configuration map and PIDs. |
| 1b | The third vehicle: a 2021 GMC Sierra 1500 with the 3.0L Duramax diesel (LM2), with the same selections. |
| 1c | Getting access to locked or encrypted modules on the user's own vehicles is in scope. The F-150 is not locked (it has been programmed before). The Durango is thought open and the Sierra probably encrypted, neither verified; the Sierra comes first. Access work starts after the map, and is best developed on a spare bench module from a salvage vehicle before the daily driver. |
| 2 | The first phase covers as-built feature coding, live data logging and diagnostics. Nothing is ruled out for later, powertrain calibration included; the architecture leaves room for it. Defeating emissions equipment is not a goal of this project. |
| 3 | The adapter is an OBDLink MX, the original model before the MX+ (STN11xx family, discontinued); the Bluetooth variant, paired with the phone. The phone app reads it over RFCOMM and carries the bytes through the console-bridge relay; adb is not in the data path. The transport is pluggable: the relay, Bluetooth serial, TCP, USB serial, and a replay transport for recorded sessions. |
| 4 | Hosts: an Android phone app (built on a Pixel 11 Pro XL) for data collection and programming, sharing the Rust core; and the desktop CLIs, used with the vehicle parked. |
| 5 | AI: Anthropic's API first, a local model selectable. Three operating modes chosen by the human: chat (read-only), advisor (each write approved by the human), closed loop (bounded, within an allowlist the human sets). |
| 5a | Programming is deterministic; the AI is an assistant. Every write is computed by the engine from the typed map: a named setting and value become block bytes and a checksum, and are validated, previewed, written and read back by code. The AI explains, searches the map, proposes settings and reads logs, but its output is never the bytes sent to a module. In every mode, including closed loop, a write is a plan the engine can check and replay. |
| 6 | Default write safeguards, settings the user can change: the truck parked at 0 mph, a backup of the module taken first, and a readback after. RCM, ABS and PSCM writes need the human's approval. |
| 6a | The dashboard offers every F-150 setting the map gives a meaning and another value for, without a trial write of each (2026-12-23). The settings of the RCM, ABS and PSCM, the steering column lock, and what the map warns about stay locked. |
| 7 | The system is fully mapped before anything is written to the truck. |
| 8 | New code is Rust. |
| 9 | Source data: `data/source/FORScan2015-2020F150s-Livnitup.xlsx` (community spreadsheet, no stated license) stays out of git, and so does the map derived from it, `data/source/f150-2015-2020.json`; the tools work without the map. |
