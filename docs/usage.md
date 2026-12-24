# Command-line tools

What each tool does, how to run it, and the data it reads. The dashboard has its own page: [dashboard.md](dashboard.md).

## Commands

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
| `vt-dash` | Shows both vehicles in a browser: battery, live values, modules, trouble codes, and every setting the maps describe ([docs/dashboard.md](dashboard.md)) |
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
