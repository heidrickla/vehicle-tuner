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
| `--data` | `data/source`: vehicle profiles, `reads/`, the as-built map, `factory.ab` ([README](usage.md#as-built-data)) |
| `--state` | `dashboard` inside the data folder: new reads, voltage history, backups, changes, the access key |
| `--token-file` | the relay token, `~/.console-bridge/cli-token` |

A vehicle's own profile, `<id>.json` in the data folder, replaces the built-in one. It should name the VIN, so that a read of another vehicle is never taken for this one.

Served on this computer alone, it answers only requests addressed to this computer. Bound wider, every request needs the access key, which is in the printed link; the page keeps it in the browser. From another device only the `--adapter` address, or a `tcp:` one, can be connected to, since a relay address is sent the relay token. The connection is plain HTTP, so bind it only on a network you trust. The page shows the last four characters of a VIN and no more.

## What it shows

| Page | Holds |
|---|---|
| Dashboard | battery voltage and what it says, voltage history, live values as gauges and a five-minute chart, the saved reads |
| Settings | every setting the vehicle's map describes, with its value, its options, the factory's value where it differs, why it is locked, and whether it has yet to be changed on the real vehicle from here |
| Modules | stored trouble codes, and each module by bus with its part numbers |
| Changes | every change made from here, its outcome, and Restore |

Each value says whether it is live, simulated or saved, and when it was read. A voltage of 13.2 V or more is the alternator's, so the page says nothing about the battery from it.

## Where settings come from

| Vehicle | Source | Values |
|---|---|---|
| F-150 | the as-built map, through `asbuilt::decode` (`crates/vt-dash/src/f150.rs`) | read from the module blocks |
| Durango | the tables of [map/durango/settings.md](map/durango/settings.md), built into the program (`durango.rs`) | not known: no byte of them has been located |

For the F-150, a field with an on and an off becomes a toggle, one with a list of values a selection, and one whose name gives a unit a number. A digit that packs several settings is split into one control each; a choice moves to the listed value that differs in that setting alone, and of two that mean the same to the one that changes the fewest bits. The guard is given only those bits of the digit, so a locked setting beside an open one stays as it is. `catalog.json` gives the well-known ones a plain name and a place at the top. It holds where to look and the map's own word for on and off, never a value.

Choices that would overwrite another setting in the same digits are not offered. `tests/choices.rs` applies every choice, decodes the block again and holds that the setting says what was chosen and nothing else moved; `cargo nextest run -p vt-dash --run-ignored all` does it for the real map.

An F-150 setting can be changed unless the table below locks it, on the truck and on the simulated one alike. A setting nobody has changed on the real truck from here yet says so in its row; that is information and locks nothing. The page takes it from the changes recorded for the real truck.

| Locked | Why |
|---|---|
| all settings of 730 (steering), 737 and 751 (airbags), 760 (brakes and stability) | a mistake there could hurt someone; the guard holds the same list |
| the steering column lock (ESCL, SCL) | it can lock the steering |
| which steering angle sensor is fitted (724) | it is a steering setting, though another module holds it |
| Brake Control Allow and Steer Control Allow in the parking aid (736) | they decide whether another computer may steer or brake |
| the immobilizer transceiver type (726) | a wrong value could keep the truck from starting |
| marked do not change, does not work on an F-150, not decoded correctly, or described in two ways that disagree | the map says so |
| the transit lock | reported to be written only once |
| a value over two lines, or in digits that hold other settings | a write would change something else |
| no meaning, or no other value, in the map | there is nothing to choose |
| everything on the Durango | no byte of it has been located |

On the owner's truck that leaves 954 of 1232 open. The rest of the steering column module (724) is open: it holds the stalks and the wheel buttons.

## Making a change

| Step | What stops it |
|---|---|
| the page asks, showing the old and new value and the lines that differ | the setting is locked |
| the engine computer names this vehicle | another VIN, or none |
| its speed reads 0 | a speed, or no answer |
| the block is read again | it no longer holds what the page showed |
| the module's extended session is opened (`10 03`) | it refuses, or does not answer |
| the module is unlocked, where it wants that and its key is known (`27 03`, `27 04`; [core.md](core.md#read-only-guard)) | it does not take the key |
| the block is saved to `backups/` and the change to `changes.jsonl`, on the disk | either fails |
| the block is written (0x2E) | the guard ([core.md](core.md#read-only-guard)): another VIN, a locked module, a block not just read, or a change outside the setting's own digits |
| the block is read back, and what it holds decides the outcome; after a write with no final answer it is read for up to 3 seconds, as the module may still be storing it | |

| Outcome | Meaning | Restore |
|---|---|---|
| written and read back | it holds what was asked | puts back the setting's own digits, leaving the rest of the block as it is; refused once those digits have been changed again |
| not changed | it still holds the old value: refused, with what the module's answer means, or accepted and not kept | nothing to restore |
| holds something else | neither value | puts back the whole saved block; refused once the block has changed again, or when that would change a digit no open setting owns; the original is then in `backups/` |
| not known | the connection went during the write, or the block could not be read back | settled the next time the block is read: at the next connection, or before the next write to it |

On the F-150 on 2026-12-23, with the engine idling, a full read took 70 seconds for 19 modules. Two others and one connection ended early on pauses of the phone's network ([core.md](core.md#command-layer)); the link now waits longer than those, and a read that still loses the adapter resets it and carries on.

No setting of the map is kept in more than one block, so each change is one write; one that would need several stays locked.

## The first write to a real vehicle

Made on the F-150 on 2026-12-23, with the owner's yes: Headlight off delay to 30 seconds, block DE0D of the BCM (726), engine idling, 14.4 V.

| Sent | Answer |
|---|---|
| the write, in the default session | `7F 2E 7F`, serviceNotSupportedInActiveSession; the block read back unchanged |
| `10 03` | `50 03 00 32 01 F4` |
| the write, `0001000002141414140A` to `00010000021E1E1E1E1E` | `7F 2E 78` (wait), then `6E DE 0D` |
| `22 DE0D`, at once and 7 seconds later | the new bytes, both times |

The BCM asked for no key. A full read afterwards showed no other block changed. The owner kept the 30 seconds, so putting the old value back has only been done on the simulated vehicle; whether the lamps stay on for 30 seconds was not timed.

Since then the BCM has taken changes to five more of its blocks the same way, and the instrument cluster (720) three changes to one block after its unlock, each read back. The page marks each setting that has yet to be changed on the real vehicle.

| If | Then |
|---|---|
| the module refuses it | nothing changed. `securityAccessDenied` (33) means it wants a key this tool does not have. On 2026-12-23 the steering column (724) and the instrument cluster (720) answered so; with the key added, 720 took three changes that evening, each read back; no key is known for 724 |
| the module does not open the session | nothing was written |
| the adapter could not send the rest of the message, or the module did not answer | the read-back says which value it holds |
| the connection drops, or the adapter stops answering | connect again: the block is read and the change settled |

## The simulated vehicle

Connect, then Use the simulated vehicle. It is a copy of the newest saved read behind a simulated adapter in the same program, driven through the same link, guard and write steps as a real one. Its changes stay in memory. Under Connection it can pretend to be moving, to have the ignition off, not to open the session a write needs, to refuse a write, to ignore or garble it, to change another part of the block as well, not to let a long one through, to have no room for it, to lose a frame of it or get them out of order, to store or answer it late, not to answer the read-back, to drop the connection before, during or after it, or to have been changed by someone else. `crates/vt-dash/tests/dashboard.rs` runs each of these.
