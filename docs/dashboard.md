# Dashboard

`vt-dash` serves a dashboard for the F-150 and the Durango to a browser on the desktop or a phone. With nothing connected it shows the saved reads.

## Running it

| Want | Command |
|---|---|
| on this computer | `cargo run --release -p vt-dash`, then http://127.0.0.1:7320 |
| with the adapter filled in | add `--adapter relay:HOST/pixel-obd` (or `tcp:HOST:PORT`, `serial:PORT`) |
| from a phone | add `--bind 0.0.0.0:7320` and open the link it prints once on the phone, with the computer's address in place of 0.0.0.0 |
| without any vehicle data | `--data crates/vt-dash/demo`, invented data |

| Option | Default |
|---|---|
| `--data` | `data/source`: vehicle profiles, `reads/`, the as-built map, `factory.ab` ([README](../README.md#as-built-data)) |
| `--state` | `dashboard` inside the data folder: new reads, voltage history, backups, changes, the access key |
| `--token-file` | the relay token, `~/.console-bridge/cli-token` |

A vehicle's own profile, `<id>.json` in the data folder, replaces the built-in one. It should name the VIN, so that a read of another vehicle is never taken for this one.

Served on this computer alone, it answers only requests addressed to this computer. Bound wider, every request needs the access key, which is in the printed link; the page keeps it in the browser. From another device only the `--adapter` address, or a `tcp:` one, can be connected to, since a relay address is sent the relay token. The connection is plain HTTP, so bind it only on a network you trust. The page shows the last four characters of a VIN and no more.

## What it shows

| Page | Holds |
|---|---|
| Dashboard | battery voltage and what it says, voltage history, live values as gauges and a five-minute chart, the saved reads |
| Settings | every setting the vehicle's map describes, with its value, its options, the factory's value where it differs, and why it is locked |
| Modules | stored trouble codes, and each module by bus with its part numbers |
| Changes | every change made from here, its outcome, and Restore |

Each value says whether it is live, simulated or saved, and when it was read. A voltage of 13.2 V or more is the alternator's, so the page says nothing about the battery from it.

## Where settings come from

| Vehicle | Source | Values |
|---|---|---|
| F-150 | the as-built map, through `asbuilt::decode` (`crates/vt-dash/src/f150.rs`) | read from the module blocks |
| Durango | the tables of [map/durango/settings.md](map/durango/settings.md), built into the program (`durango.rs`) | not known: no byte of them has been located |

For the F-150, a field with an on and an off becomes a toggle, one with a list of values a selection, and one whose name gives a unit a number. A digit that packs several settings is split into one control each; a choice moves to the listed value that differs in that setting alone. `catalog.json` gives the well-known ones a plain name and a place at the top. It holds where to look and the map's own word for on and off, never a value.

Choices that would overwrite another setting in the same digits are not offered. `tests/choices.rs` applies every choice, decodes the block again and holds that the setting says what was chosen and nothing else moved; `cargo nextest run -p vt-dash --run-ignored all` does it for the real map.

A field stays read-only when the map marks it do not change, says it does not work on an F-150, disagrees with itself, spreads it over two lines, or gives no meaning for its values.

## Making a change

| Step | What stops it |
|---|---|
| the page asks, showing the old and new value and the lines that differ | the setting is locked |
| the engine computer names this vehicle | another VIN, or none |
| its speed reads 0 | a speed, or no answer |
| the block is read again | it no longer holds what the page showed |
| the block is saved to `backups/` and the change to `changes.jsonl`, on the disk | either fails |
| the block is written (0x2E) | the guard ([core.md](core.md#read-only-guard)): on a real vehicle, anything not in `PROVEN_WRITES` |
| the block is read back, and what it holds decides the outcome | |

| Outcome | Meaning | Restore |
|---|---|---|
| written and read back | it holds what was asked | puts back the setting's own digits, leaving the rest of the block as it is; refused once those digits have been changed again |
| not changed | it still holds the old value: refused, or accepted and not kept | nothing to restore |
| holds something else | neither value | puts back the whole saved block; refused once the block has changed again |
| not known | the connection went during the write, or the block could not be read back | settled the next time the block is read: at the next connection, or before the next write to it |

No write has been tried on a real vehicle. A first one needs the owner's yes for that write, sending of requests longer than one frame (the link does not do it yet), and an entry in `PROVEN_WRITES` (`crates/vt-link/src/guard.rs`) in a build made for the trial. The entry is landed only with the record of the write and its read-back.

## The simulated vehicle

Connect, then Use the simulated vehicle. It is a copy of the newest saved read behind a simulated adapter in the same program, driven through the same link, guard and write steps as a real one. Its changes stay in memory. Under Connection it can pretend to be moving, to have the ignition off, to refuse a write, to ignore or garble it, to drop the connection before or after it, or to have been changed by someone else. `crates/vt-dash/tests/dashboard.rs` runs each of these.
