# Diagnostic core

The core: the adapter link, the command and diagnostic layers, the first-read probe and the replay simulator. Every line sent to the adapter passes one guard. The guard admits reads, and as-built writes to the F-150 that change nothing but the digits it was granted.

## Crates

| Crate | Holds |
|---|---|
| `crates/vt-link` | transports (TCP, serial, relay, replay), the recorder, the read-only guard, the STN/ELM command layer, ISO-TP reassembly, an in-process fake relay for tests |
| `crates/vt-diag` | OBD and UDS reads and the as-built write, with positive and negative response parsing, NRC names, DTC codes, vehicle profiles (`ford-f150-2016` and `dodge-durango-2016` built in) |
| `crates/vt-probe` | the `vt-probe` binary, the probe run and the snapshot format |
| `crates/vt-dash` | the `vt-dash` binary: the dashboard, its simulated vehicle and the checked write ([dashboard.md](dashboard.md)) |
| `crates/vt-log` | the `vt-log` binary: a logging run of mode 01 PIDs beside the phone's sensor stream, the recording format, and the speedometer summary |

Layering: `vt-probe`, `vt-log` and `vt-dash` call `vt-diag`, which calls `vt_link::Link`, which writes only `Approved` lines to a `Transport`. An `Approved` can be made only by `ReadOnlyGuard::approve` and `approve_write`, so no layer can reach a transport with an unchecked line.

## Transports

| Address | Transport | Notes |
|---|---|---|
| `tcp:host:port` or `host:port` | TCP | the MX WiFi at 192.168.0.10:35000, or any TCP bridge; 10 s connect timeout |
| `serial:PORT[@baud]` | serial | USB or a Bluetooth serial port; default 115200 |
| `relay:host[:port]/session` | console-bridge relay | a phone session such as `pixel-obd`; default port 7301 |
| `replay:path` | replay | a recording played back; never touches hardware |

`vt_link::relay::RelayListener` attaches to a session read-only (ATTACH with write false, no replay) and has no write method; `vt-log` reads the phone's sensor session `pixel-sensors` with it, so nothing reaches the phone that way.

The `Transport` trait has four methods: `write(&Approved)`, `read(buf, timeout)` where `Ok(0)` is a timeout and a closed stream is an error, `describe()`, which never includes a credential, and `simulated()`, false unless a transport says otherwise. Only the dashboard's simulated vehicle says so.

## Relay transport

The phone app dials out to the console-bridge relay; this client connects to it as a CLI client. The frame format is the `console-proto` crate in `crates/console-proto`, vendored from console-bridge's `proto` crate at rev `b2e1775e5e1d`.

| Step | Frames |
|---|---|
| handshake | HELLO (role cli, client `vt-link <version>`, the token), then WELCOME or ERROR |
| attach | ATTACH (session name or id, write true, replay false), then ATTACHED, which must grant write |
| data | each approved line goes out as DATA; inbound DATA is the adapter's byte stream |
| keepalive | the relay's PING is answered with PONG in order; the client sends PING after 15 s idle |
| close | DETACH on drop |

| Relay error code | io::ErrorKind |
|---|---|
| auth | PermissionDenied |
| no_session | NotFound |
| writer_busy | ResourceBusy |
| phone_gone | ConnectionAborted |

The writer and the listener share one attachment type (handshake, reader, keepalive writer, DETACH on drop); only the writer has `write`. Both of its queues are bounded (`RelayOptions`): inbound DATA waits in a `vt_link::queue::Bounded` of 4 MiB, and DATA past it is dropped and counted; outbound frames wait in a tokio channel of 64, and a write that finds it full fails at once (a PONG then is skipped, as the writer is stuck anyway). The listener hands its drop count to its reader (`take_dropped`), and `quiesce` ends its reader task and waits for it, so the count taken after it is the last; the writer fails its next read, since adapter output with a gap cannot be framed. The CLI token is read at run time from `~/.console-bridge/cli-token` (or `--token-file`), trimmed, sent once in HELLO and not kept. Error messages name the token file's path, never its contents. The relay transport is tested only against `vt_link::fake_relay`, built from the same proto crate.

## Read-only guard

`vt_link::guard::ReadOnlyGuard` is the one boundary every outgoing line crosses. A line is normalised first: only ASCII letters, digits, space and comma are allowed, spaces are removed and letters uppercased. Lines starting with AT or ST are adapter commands; anything else must be even-length hex and is a vehicle request.

Vehicle requests (at most 7 bytes, and only after ATCAF1, since without auto formatting the first byte would go out as the PCI):

| Service | Allowed forms |
|---|---|
| OBD 01 | 01 and one to six PIDs |
| OBD 03, 07, 0A | the service byte alone |
| OBD 09 | 09 and one PID |
| UDS 0x22 | one to three 2-byte DIDs |
| UDS 0x19 | sub-functions 01 and 02 with a mask; 03 and 0A alone; 04 and 06 with a 3-byte DTC and a record number |

Everything else is refused, named by service: 0x02, 0x04, 0x05, 0x06, 0x08, 0x10, 0x11, 0x14, 0x23, 0x24, 0x27, 0x28, 0x2A, 0x2C, 0x2E, 0x2F, 0x31, 0x34 to 0x38, 0x3B, 0x3D, 0x3E, 0x85, 0x86 and 0x87. 0x3E (TesterPresent) is refused because every read runs in the default session and needs none.

Adapter commands without an argument:

| Purpose | Commands |
|---|---|
| reset and echo | ATZ, ATWS, ATE0, ATL0, ATS0, ATS1, ATH1 |
| CAN formatting, flow control and segmentation | ATCAF1, ATCFC1, STCFCPC, STCSEGT1 |
| identification | ATI, STI, STDI, STVR |
| protocol | STP33, STP53, STPBR125000, STPBR500000, STPBRR, STPR, STPRS, STPO, STPC |
| monitoring | STCMM0, STMA |

Adapter commands with an argument:

| Command | Argument |
|---|---|
| ATSH | a 3-hex-digit CAN ID |
| ATCRA | a 3-character pattern of hex digits and X |
| STCFCPA | a pair `hhh,hhh` |
| STPTO | decimal milliseconds, 1 to 5000 |

State rules: ATZ and ATWS clear auto formatting, receive-only mode and segmentation. STMA needs STCMM0 first, so the adapter never acknowledges frames while monitoring. While monitoring, every line is refused except the one-space interrupt, and the link lowers the flag when the prompt returns. The guard's state stays on the safe side of what the adapter may have been told: a line that narrows it (ATZ, ATWS, ATCAF0, STMA) narrows it when approved, and a line that widens it (ATCAF1, STCMM0, STCSEGT1, the interrupt) widens it only when `Link` reports the write delivered (`ReadOnlyGuard::delivered`), and only if no line was approved since. A failed write therefore leaves the narrower state: after a failed STMA or interrupt the adapter is taken as maybe monitoring.

Commands refused because they save to adapter memory (checked against the STN1100 family reference and programming manual, rev F): ATSP, ATPP (all forms), ATSD, STSATI, STSDI, STWBR, STRSTNVM, STSAVCAL, STVCAL, the STBT Bluetooth family and the STSL PowerSave family. ATM1 (memory of the detected protocol) and AT@3 are refused as unlisted. Protocol selection uses STP and STPBR, which do not persist.

As-built writes have a door of their own, `approve_write`, reached only through `Link::request_write`. `approve` still refuses 0x2E.

| A write is admitted when | Otherwise |
|---|---|
| it is 0x2E on DE00 to DEFF with at least one data byte | refused by service or DID |
| the header (ATSH) was delivered since the last reset, so the module it goes to is known | `NoHeader` |
| its module is not one of `LOCKED_MODULES`: 730 steering, 737 and 751 airbags, 760 brakes | `LockedModule` |
| a `WriteGrant` opens part of that module | `NotOpen` |
| the vehicle last answered OBD 09 02 on this link with the grant's VIN | `OtherVehicle` |
| the block was read on this link, from this module, since the last write | `NotRead` |
| it differs from what was read in open bits only, and in nothing of its length | `OutsideGrant` |
| it is at most 511 bytes, whose hex and carriage return fit the adapter's 1024-character command buffer | `TooLong` |
| it fits one frame (7 bytes), or STCSEGT1 was delivered since the last reset | `NoSegmentation` |

A `WriteGrant` names the vehicle's VIN and the bits of each digit of its blocks that may change. It exists only for a vehicle of `WRITABLE_VEHICLES`, which is the 2016 F-150, and never opens a locked module. The dashboard makes one for each change from the map's open settings, holding the bits of that one setting, and gives it to the link with `Link::grant_writes` for that write alone; a reset drops it, along with the VIN and the block. The guard takes the VIN and the block from the answers themselves and works out what would change, so it does not rely on what the dashboard believes. The simulated vehicle goes through the same checks.

The same door admits one session request, `10 03` (extended diagnostic session), to a module the grant opens, on the vehicle with its VIN. The module leaves the session by itself about 5 seconds after the last request, so nothing is sent to end it. Every other session stays refused.

Some modules take a configuration write only once unlocked, and `UNLOCKS` in the guard lists those whose key is known: the instrument cluster (720), with the secret published for a 2019 F-150 ([protocol.md](map/protocol.md#3-securityaccess-0x27)). For them the door also admits SecurityAccess level 3, on the same terms as the session: `27 03` for a seed, then `27 04` with the one key that answers the seed the module just gave. The guard computes that key itself and refuses any other (`WrongKey`), so keys cannot be guessed. One refused key ends it for that module on that connection (`KeyRefused`). Every other level, and a module with no known key (`NoKey`), stays refused.

Every as-built block makes a write of more than seven bytes, so it goes out as ISO 15765-2 frames: a first frame, the module's flow control, then consecutive frames spaced as the module asks. The adapter does the splitting and the waiting once STCSEGT1 is on (manual rev F, section 8.8; off by default, not among the settings it saves). `Link::request_write` checks that the write may go, sends STCSEGT1, then the whole request on one line. Reads stay within one frame, so segmentation changes nothing for them.

| The adapter then prints | The link's answer |
|---|---|
| the module's reply, with or without its flow control (`30` continue, `31` wait) before it; the manual does not say which | the reply |
| flow control alone, or NO DATA | `NoData` |
| FC RX TIMEOUT: no flow control within 75 ms, so the rest was not sent | an adapter error, in step |
| flow control `32` (no room), or flow control anywhere else | a frame error, in step |

The real adapter has sent such writes since 2026-12-23 ([dashboard.md](dashboard.md#the-first-write-to-a-real-vehicle)); the rest has run against scripted answers and the simulated vehicle.

The guard's tests cover each refused class. Removing a refusal turns a test red; see the red proof below.

## Command layer

`vt_link::Link` runs one exchange at a time: write a line, read to the `>` prompt, split lines (dropping echo, blanks and NULs). Every read keeps at most `BYTES_KEPT` (16 KiB; the longest answer parsed, a 4095-byte ISO-TP message, prints as about 11.7 KB) and counts the rest while it goes on looking for the prompt. An answer that runs past it is not parsed: the exchange ends with `TooLong` (the byte count and the kept start) and the link is out of step, as after a timeout, whose error keeps as little and says how many more bytes came.

| Step | Commands |
|---|---|
| init | ATZ (or ATWS with `--warm`), ATE0, ATL0, ATS0, ATH1, ATCAF1, ATCFC1, then ATI, STI, STDI, STVR; a `?` reply is recorded as unknown |
| bus | STP33 (HS-CAN, pins 6/14) or STP53 (MS-CAN, pins 3/11), then STPBR at the bit rate, then STPBRR and STPRS as readback |
| vehicle timeout | STPTO, 300 ms by default |
| target | ATSH, ATCRA to the response ID, STCFCPC and STCFCPA for flow control; cached per target |
| listen | STCMM0, STMA, read for the listen time, then the interrupt unless the prompt came first; every line is counted as it comes and only the first 40 kept for the log, so a listen of any length holds a bounded amount |

| Timeout | Default |
|---|---|
| adapter command | 10 s |
| reset | 10 s |
| vehicle request | 10 s |
| silence before a reset out of step | 500 ms |

An adapter command is answered in milliseconds, so its timeout is for the link. On 2026-12-23 the phone's link to the relay paused for 3.0 to 3.5 seconds about every two minutes, often with a second pause ten seconds later. The adapter's stream and the phone's sensor stream stopped together and the sensor samples taken meanwhile arrived in a burst, so it was the phone's network and neither the adapter nor a sleeping phone. The phone's Wi-Fi log agrees: in every one of 22 pauses its three-second poll got no statistics from the Wi-Fi hardware, which outside them happened twice in 28 minutes. Its Wi-Fi scans ran at other times. Why the hardware goes quiet is not known. The timeout was 3 seconds then: a pause during a vehicle request passed unseen, and three pauses during an adapter command ended two full reads and one connection, with the answer arriving a moment later.

The prompt is the only boundary between one exchange's answer and the next. An exchange that ends without it (a timeout, or a transport error on the read or the write) puts the link out of step: every later exchange is refused with `OutOfStep`, without writing, because whatever arrives next may answer the earlier line. Only `init` sends while out of step: if the adapter may be monitoring (a listen cut short, or an STMA or interrupt whose write failed), it first sends the guard's one-space interrupt, which an adapter that is not monitoring discards, and a failed interrupt leaves the next `init` to send it again; then it reads and discards until the line has been silent for 500 ms (`Timeouts::quiet`), keeping the first `BYTES_KEPT` of what it discards and counting the rest, logs that as an exchange with nothing sent, then resets, and the link is in step again only when the reset's reply carries the `ELM327` banner. A line that does not go silent within a request timeout plus the quiet time ends the drain with `NeverQuiet` (the byte count and the kept start), still out of step. This is in `Link`, so every caller (the probe, the logger, `vt_diag::pids`) has it.

Headers stay on (ATH1), so each reply line is a CAN ID and a frame of one to eight data bytes; a longer line is frames run together by a lost carriage return and is not a frame, so the exchange ends as an adapter error rather than a message built from them. ISO-TP is reassembled in code: single, first and consecutive frames, sequence wrap, flow-control frames rejected. A byte lost or doubled on the way leaves a line of whole bytes, so each frame's size is held to the protocol: a single frame is its PCI byte and its stated length, and a first or consecutive frame, the final one included, is 8 bytes, the final one padded (every F-150 module pads it: 196 of 196 short finals in the October reads, all with 00). A final frame holding exactly the rest of its message with no padding is refused: it is an ECU that does not pad or a padded frame that lost its padding's worth of bytes, which cannot be told apart. Every frame must come from the target's response ID. A line that breaks any of this ends the exchange as a frame error, never data. A single frame that loses the byte across its PCI digit can still print as a shorter single frame of its own stated length; the answer's echo of the request, checked by the response layer, refuses it. `crates/vt-diag/tests/frame_property.rs` corrupts generated answers of up to 300 bytes (a digit or carriage return lost or doubled, a frame lost, doubled or moved, sequence digits swapped, an ID digit printed as another) and holds that a read returns the answer sent or an error. Two corruptions in one line that cancel out (a digit lost and another doubled) keep its size and are not caught here; as-built lines carry their own checksum. Adapter error lines (NO DATA, CAN ERROR, BUFFER FULL, STOPPED and the rest of the manual's list) end the exchange as an adapter error; NO DATA is a reply of its own.

## Diagnostic layer

| Outcome | Meaning |
|---|---|
| Positive | the service byte plus 0x40, its echo checked, then the value |
| Negative | `7F <sid> <nrc>`, the NRC named |
| NoData | the adapter printed NO DATA |
| PendingUnresolved | only `7F <sid> 78` arrived before the timeout |

NRC 0x78 (response pending): the layer skips `7F sid 78` and takes the final reply from the same exchange. It never resends. The STN1100 manual does not say whether the STN11xx extends its timeout on 0x78 as the ELM327 v2.1 does, so a lone 0x78 is recorded as PendingUnresolved.

## Live PIDs

`vt_diag::pids` holds the mode 01 PIDs a logger reads, with SAE J1979 scalings: 04 load, 05 coolant, 0B MAP, 0C RPM, 0D speed (km/h), 0E timing, 0F intake air, 10 MAF, 11 throttle, 1F time since start, 21 distance with the check-engine light on, 2F fuel level, 31 distance since codes were cleared, 33 barometer, 42 module voltage, 46 ambient air, 5C oil temperature, A6 odometer. One request carries up to six (the guard's limit for mode 01) and the reply is split by the table's lengths; a PID not asked for, missing, repeated or cut short is a malformed reply. A profile may give `tire_circumference_mm`, the rolling circumference the vehicle is set to (the F-150: 2703 mm, BCM 726-12-01 `0A8F` in the baseline read); a profile that does names its vehicle's `vin`, since the value is that one vehicle's.

## Vehicle identity

A read, snapshot or recording is attributed to a vehicle, and given that vehicle's own facts (its factory as-built file, its tire value), only once the VIN read from it has been compared with the VIN the profile or file names (`vt_diag::identity`; letters compare without case). Garbled replies are the frame layer's to catch; identity judges each VIN answer only as a claim about the vehicle. An answer is a vote when it is well formed: 17 characters of the VIN alphabet (no I, O or Q) in either case, and not a placeholder of one character repeated, as a module that was never given a VIN stores. No check digit is required, since only North American VINs carry one. Every vote counts, the PCM's 09 02 included, and any two that differ name no vehicle, so a module from another truck, or a garbled answer that got through, can only make the vehicle unknown, never another one. The PCM's 09 02 names the vehicle alone; without it, at least two modules must give the VIN, each module counting once (the PCM's own F190 is one module among them), so one module from another truck never names its truck (`identity::vin_of`). The probe and `asbuilt-diff` decide from a snapshot, which holds the PCM's 09 02 and every module's F190. The logger runs `identity::identify` once its link is set up: it aims the link at the PCM and reads 09 02, and when that gives no well-formed VIN asks each module the profile places on the OBD bus for F190, then aims the link back at the PCM. Each step is asked once more when it fails on the reply's content alone (an adapter line no layer expected, frames that do not hold together, a message that is not the service's answer), with the adapter at its prompt; the probe reads 09 02 and F190 the same way. A module that cannot be reached or answered is recorded against that module and the rest are asked; only a failure that leaves the link unusable (the prompt lost, a timeout, the transport gone) ends the run, as does a link that cannot be aimed back at the PCM. The probe and logger say when the vehicle is not the profile's, or none was named, and exit 1, keeping what they read. `asbuilt-diff` refuses (exit 2) a snapshot whose VIN is not the factory file's, or names none. `vt-log speedo` takes the profile's tire value only for a recording whose VIN is the profile's; otherwise it says why and takes only `--tire-mm`. A profile that names no vehicle holds none of a vehicle's facts, so any vehicle may use it; a profile's VIN must be well formed and is kept in capitals. `crates/vt-diag/tests/identify_property.rs` runs `identify` against a reference model over random vehicles (VINs, placeholders, malformed and non-text answers, no data, refusals, modules from other trucks, garbled replies, targets refused, the transport lost) and holds that the VIN named is the model's and never the profile's for another truck, that the link is at the PCM whenever the model can put it there, and that only a lost transport ends identification.

## Logger

`vt-log record <profile> <transport> [--phone relay:HOST[:PORT]/SESSION] [--pids 0D,0C] [--interval-ms 100] [--duration-s N] [--out FILE] [--no-replay] [--token-file FILE] [--warm] [--vehicle-timeout-ms N]`

Init as the probe does, the profile's OBD bus at its one bit rate, the OBD ECU as target, the vehicle's VIN (`identity::identify`, kept as the `vehicle` entry), then rounds of mode 01 requests every interval until Enter, the duration, or a link failure. Every request passes the read-only guard; the logger adds no request kind. The phone's session is attached read-only on a thread of its own, tried once before the run so a wrong name or token stops it, and attached again every 2 s after it ends (noted once while it stays away). Each PID entry carries its request's round trip, measured on the desktop's monotonic clock, so a wall-clock step cannot make it negative. The phone's lines are stamped as they are read and then wait for the recording in a queue bounded by their bytes (4 MiB); while the recording or a vehicle request lags, what does not fit is dropped and counted, and the count goes into the recording as a `dropped` entry, as does the relay attachment's. When an attachment ends, or the run stops, its reader is quiesced before its last count is taken, so every relay drop is in the recording before its end entry. The recording is `<name>.log.jsonl` and the adapter's bytes go beside it as `<name>.replay.jsonl`, in the replay format; neither is overwritten. Exit 0 stopped or done, 1 the vehicle link failed (the recording ends saying why) or the VIN read is not the profile's vehicle, 2 usage or connection error.

`vt-log speedo <recording> [--profile P] [--tire-mm N] [--band-kmh 1] [--min-s 10] [--min-kmh 20] [--min-covered-s 5] [--max-fix-gap-s 2] [--clock-ms 100] [--max-pcm-spread-kmh 0.5]` finds steady stretches, where the PCM's speed (PID 0D) spreads at most 1 km/h for at least 10 s with no gap over 2 s and averages at least 20 km/h, found greedily from the earliest sample with no overlap. For each it gives the implied tire circumference, the set value times GNSS speed over PCM speed, only where the recording supports it, and otherwise says which input stopped it:

| Step | Rule | Without it |
|---|---|---|
| truck-side timing | a PCM reading was taken somewhere in its request's round trip, so the stretch counts from its first reply to its last request | no value: the recording gives no round trip, or a negative one |
| clocks | the phone's UTC (GNSS time) is taken as good; no fix arrives before it is taken, so the phone is at most the least arrival lag behind the desktop, and it may be `--clock-ms` ahead; a fix counts only when every desktop time it could have lies inside the stretch | no value: a fix arrived before its GNSS time by more than allowed |
| room | the timing bounds must leave at least `--min-covered-s` | no value: the bounds leave too little of the stretch |
| coverage | each run of those fixes with no gap over `--max-fix-gap-s` is judged on its span (`--min-covered-s`) and its fixes (5); the longest run that has both is the covered interval, and the GNSS mean is over it | no value: the nearest miss, a run long enough with too few fixes, else the longest run's span |
| PCM envelope | where the covered interval lies on the desktop's clock is known only within the clock bounds, and each reading's time only within its round trip; at every offset the bounds allow, the readings surely inside count and those maybe inside count or not, whichever moves the mean furthest, giving the lowest and highest the PCM's mean can be | no value: the envelope is wider than `--max-pcm-spread-kmh`, or at some offset no reading is surely inside |
| speed floor | the envelope's low edge must be above the PCM's half step (0.5 km/h): at or below it the PCM may have read zero, so no ratio bounds the tire | no value: the low edge |
| range | the envelope's edges with the PCM's whole-km/h step as half a km/h either way, GNSS as the mean of its fixes' speed accuracies (Android's 68 % figure), taken the worst way round; the value uses the envelope's middle | the value with no range: how many fixes give no accuracy |
| result | the value must be finite and positive and lie inside a finite range | no value: what came out |

`report` itself refuses a negative or non-finite setting and a set circumference that is not a positive number, so every caller gets the same bounds as the command line. A fix whose speed or speed accuracy is negative or not finite (in km/h) is left out, and the report says how many. The report also gives each stretch's longest round trip, the part fixes may fall in after the timing bounds, the covered interval with the GNSS mean and the PCM envelope, and the fixes' median and least arrival lag. The set value is `--tire-mm`, else the profile's (the recording's profile by default) when the recording's `vehicle` entry holds that profile's VIN; a recording made before the logger read the VIN has none, so it needs `--tire-mm`.

## Logger recording format

`format` is `vt-log`, `version` 2 (version 2 added the `vehicle` entry). A reader takes every version up to its own and refuses a later one at its start line, by its version. Version 1 files holding a `vehicle` entry, written by three local builds on 2026-11-16 before the bump, read like version 2: the entry is the same. Builds before version 2 did not check the version and refuse a version 2 recording at its `vehicle` entry. JSON Lines; each entry has `utc_ms`, the desktop's UTC in milliseconds when it was taken (a PID read at the middle of its request, a phone line when it arrived), and `kind`:

| kind | Fields |
|---|---|
| start | format, version, tool, profile, transport, phone (its address or null), pids, replay (the adapter bytes file or null) |
| vehicle | outcome (the PCM's answer to 09 02, as for a PID), vin (the VIN the recording names, the PCM's or the one its modules agree on), error, modules (each module asked for F190 when the PCM gave no VIN: id, vin or error); once, before the first PID |
| pid | request (such as `010D0C`), outcome (value, no-data, negative, pending-unresolved or error), values (pid, value, unit), nrc, error, rtt_ms (from the request going out to its reply; `utc_ms` is its middle) |
| phone | line: the phone's JSON object as it came, its own clocks inside |
| phone-bad | why, start (the first 80 characters): a phone line that was not a JSON object, over 1 MiB, or not UTF-8 |
| note | text: the phone stream attached, ended or not attached |
| dropped | queue (`relay`: DATA frames the relay attachment dropped; `recorder`: entries the recording's queue dropped), items, bytes, since the last such entry |
| end | why: null when stopped, else the link failure |

The vehicle's samples and the phone's are on one clock this way: the desktop's, for every entry. The phone's own clocks stay inside each phone line (`mono_ns`, and `utc_ms`, which for a fix is GNSS time), so a summary can line them up by the phone's time instead, as `speedo` does for fixes. A run killed mid-line leaves a recording that reads up to its last whole line.

## Phone sensor stream

`format` is `vt-phone-sensors`, `version` 1, sent by the bridge app on its `pixel-sensors` session while the adapter link is up. Newline-delimited JSON, one object per line, named by `type`. Every line has `mono_ns` (Android's elapsedRealtimeNanos, the base of sensor and fix times) and `utc_ms` (the phone's UTC for the same instant). The shared fixture `crates/vt-log/tests/fixtures/phone-sensors.jsonl` is written exactly by the app's encoder (`SensorLinesTest`) and parsed by this reader (`the_apps_stream_fixture_parses_line_by_line`).

| type | Fields |
|---|---|
| start | format, version, app, model; at each session open |
| sensors | sensors: id, state (on or off), hz, name, vendor, why; at start, on a change and every 10 s |
| batch | id, samples: `[dt_us, value...]`, dt from `mono_ns`, which with `utc_ms` is the first sample's time; about two a second per sensor |
| fix | lat, lon, acc_m, alt_m, vacc_m, speed_mps, speed_acc_mps, bearing_deg, bearing_acc_deg, sats (used in the latest status); absent values left out; `utc_ms` is the fix's GNSS time |
| gnss | in_view, used, cn0_used (mean C/N0 of those used, dB-Hz) |
| dropped | lines: how many lines the phone could not send since the last such line |

| Batch id | Values | Units |
|---|---|---|
| accel, linear_accel, gravity | x, y, z, 3 decimals | m/s2 |
| gyro | x, y, z, 4 decimals | rad/s |
| pressure | one value, 3 decimals | hPa |

Axes are the phone's (Android's sensor frame). A reader skips a type it does not know.

## Probe

`vt-probe <profile> <transport> [--out FILE] [--record FILE | --no-record] [--token-file FILE] [--warm] [--vehicle-timeout-ms N] [--listen-ms N]`

The profile is a built-in id (`ford-f150-2016`) or a JSON file. The default output is `vt-probe-<profile>-<UTC>.json` with the recording beside it as `.replay.jsonl`; recording is on unless `--no-record`. Neither file is ever overwritten. Exit status: 0 complete, 1 aborted (a partial snapshot is still written) or the VIN read is not the profile's vehicle, 2 usage or open error.

Run order:

1. Init and identify the adapter.
2. For each bus in the profile: select it. With one candidate bit rate it is used; with several, each is listened to and the first with frames and no errors wins. Read back the protocol and set STPTO.
3. On the OBD bus, target 7E0: read the VIN with 09 02 and follow the supported-PID bitmaps from 01 00.
4. For each module on this bus, or on an unknown bus and not yet found: read the first identification DID; NO DATA means the module is absent here. For a present module read every identification DID, as-built DIDs from DE00 upward until the first non-positive answer, and DTCs with 19 02 FF.

A module-level parse error is kept in that module's record. When the adapter does not answer in time, the probe resets it (three tries, up to five times in a read), goes back to the bus and reads the interrupted module again from its start; the reset shows in `exchanges`. A read may repeat a request because it changes nothing; a write is never sent again. Any other link error, or an adapter that stays quiet, stops the run and sets `aborted`.

## Snapshot format

`format` is `vt-probe-snapshot`, `version` 1.

| Field | Holds |
|---|---|
| taken_at | UTC, ISO 8601 |
| tool | `vt-probe <version>` |
| profile_id, profile_name | the profile used |
| transport | the transport's description |
| recording | the replay file, or null |
| adapter | reset_banner, elm, firmware, device, voltage |
| vin | a read record |
| pcm_supported_pids | outcome and the PID list |
| buses | id, name, pins, preset, candidate_bauds, baud, chosen_by (profile or listen), listens (baud, frames, errors), baud_readback, preset_readback |
| modules | name, request_id, response_id, profile_bus, tried_buses, found_on, identification (read records), as_built (blocks), as_built_end (the read that ended the run), dtcs |
| aborted | why the run stopped early, or null |
| exchanges | every exchange: index, at_ms, sent, lines (the adapter's raw output), lines_omitted, and for vehicle requests request_id, response_id, request_hex, the reassembled messages and a status |

A read record has `did`, `outcome` (positive, negative, no-data, pending-unresolved or error), `nrc` and `nrc_name` when negative, `error`, `value_hex` and `value_text` when the value is printable. An as-built block has `did`, `block` (DE00 is 1), `data_hex` and the derived `lines`. A DTC record has `code` (such as U3000-49, with the failure type byte) and `status`.

The snapshot is the module backup (decision 6): the raw lines in `exchanges` are what the adapter printed, so any decoded field can be re-derived from them.

## Replay format

JSON Lines, one event per line; `#` lines and blank lines are comments; unknown fields are refused.

| Event | Meaning |
|---|---|
| `{"tx":"ATZ\r"}` or `{"tx_hex":"..."}` | bytes the host wrote |
| `{"rx":"OK\r\r>"}` or `{"rx_hex":"..."}` | bytes the adapter sent |
| `ms` (optional) | milliseconds since the session began |

The replay transport is strict: each write must match the next `tx` exactly, and writing while adapter output is still unread is an error. The recorder writes `tx` before each write and `rx` after each read, flushed per chunk, so a dropped run leaves a usable recording. A logger's adapter recording (`<name>.replay.jsonl`) made before the logger read the VIN holds no 09 02 after its setup, so it no longer replays: the logger now sends 09 02 there and the replay stops at that write.

## As-built lines

The probe derives FORScan-style lines `NNN-BB-LL xxxx xxxx xxxx` from each as-built DID: five data bytes and a checksum per line, the last line shorter. The checksum is the low byte of the sum of the module ID's two bytes, the block, the line and the data bytes, where the block and line labels are decimal and enter the sum as BCD. Block 1 of the factory 7A7 file reproduces exactly, and so does block 2 (the VIN).

Open points, unverified until a truck is read:

| Point | Assumption |
|---|---|
| DID payload | carries data only, no checksum |
| DID to block | DE00 is block 1, DE01 block 2, and so on in decimal labels |
| PCM | derived lines are not comparable to the factory file's `PCM n` labels |
| module buses | 10 of the 19 F-150 modules have no bus in the profile and are tried on each bus |
| MS-CAN bit rate | 125k and 500k are both candidates, chosen by listening |

## Tests

| Crate | Tests |
|---|---|
| vt-link | 79: guard classes, a widening line counting only once delivered, monitoring ending only when the interrupt is delivered, address parsing, TCP, replay, recorder, ISO-TP, the command layer and its drained log, a late reply never taken for the next request's answer and the reset that brings the link back in step, init recovering a listen whose read failed while monitoring, a failed interrupt or STMA write leaving the adapter maybe monitoring, a line that never goes quiet costing a bounded drain and error, an answer past the read limit refused and out of step, a long listen counting every line, every read path holding a bounded heap while megabytes stream in (measured by a counting allocator, `tests/bounded_reads.rs`), the bounded queue, 12 relay tests against the fake relay (the read-only listener, a listener and a writer that fall behind, and a quiesced listener that drops nothing more) |
| vt-diag | 18: response parsing, NRC 0x78, OBD and UDS parsers, live PIDs (a full request is one the guard admits), profiles |
| vt-probe | 10: as-built lines against the factory file, timestamps, and end-to-end runs on the hand-written fixture over replay and over the fake relay, a recorded run replaying to the same snapshot, and a dropped link giving a partial snapshot |
| vt-log | 41: the phone stream's line types and splitter, the recording format, steady stretches, implied circumference and the report, settings and round trips the report refuses, a PCM edge at its half step and an unbounded result giving no value, a stationary stretch with drifting fixes, fixes with a negative or unbounded speed or accuracy left out, a round trip on the monotonic clock across a wall-clock step, arguments, the speedo class test (drives generated from a known circumference over clock skew, truck-side lag, clustered fixes, gaps, missing accuracy, a longer sparse run beside a shorter qualifying one, and a PCM step after fixes that arrive 20 s late, each giving a range that holds the true value or no range and why, a 180-drive grid and a 54-drive grid of the last two), and end-to-end runs: stopped, a failed vehicle link, the phone stream attached again, both sessions through the fake relay with the phone's read-only, a slow recording that bounds the phone queue and counts its drops, relay drops after the reader's last take reaching the recording before its end, and the app's stream fixture |

The fixture `crates/vt-probe/tests/fixtures/first-read.replay.jsonl` is hand-written from the documented formats; its adapter strings, part numbers and DTCs are invented.

## Red proof

The guard's tests were run against hand-applied mutants in a scratch copy of `vt-link`:

| Mutant | Failing test |
|---|---|
| `(0x2E, _) => Ok(())` added to `check_request` | write_data_by_identifier_is_refused |
| `(0x10, 2) => Ok(())` added | session_control_is_refused |
| the ATCAF1 requirement removed | requests_wait_for_auto_formatting |
| any digit may change once a module is open | only_open_digits_change |
| the VIN not compared | a_write_needs_a_grant_the_vin_and_a_read_of_its_own |
| a read of another block accepted | a_write_needs_a_grant_the_vin_and_a_read_of_its_own |
| the locked modules let through | no_grant_opens_a_locked_module_or_another_vehicle |
