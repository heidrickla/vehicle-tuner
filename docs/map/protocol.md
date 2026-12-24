# Protocol map: UDS, as-built, DTCs and the OBDLink command set

Desk research only, 2026-10-28. Nothing here was read from the truck. Confidence marks: 2+ = confirmed by two or more independent sources, 1 = single source, inf = inferred. Module IDs are in `network.md`. Scope per the decision register: PCM and TCM are mapped in full (section 7); anything that defeats emissions equipment is not covered.

## 1. As-built on the wire: DIDs, blocks, lines

| Fact | Conf | Sources |
|---|---|---|
| As-built data is read with UDS service 0x22 on data identifier 0xDE00 plus (block number minus 1): block 1 is DE00, block 2 is DE01. openpilot's Ford code builds the request as 0x22 followed by that sum and uses it to fingerprint modules | 2+ | [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py), [consp apim-asbuilt-decode README](https://github.com/consp/apim-asbuilt-decode/blob/master/README.md) ("7D0-01 or DE00"), [CyanLabs APIM decoder](https://cyanlabs.net/?p=25919) (headings like DE00/7D0-01-01), sheet (`TCU Optional Configuration DE00 754-01-xx`) |
| The as-built address format is `NNN-BB-LL`: NNN = module request ID, BB = block number, LL = line number inside the block | 2+ | [consp asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py), [FORScan forum p=13596](https://forum.forscan.org/viewtopic.php?p=13596), sheet |
| Block numbers are decimal: the BCM sheet runs 01 to 74 with no hex letters, and openpilot uses decimal block ids 1 to 9, 16, 18, 20, 21. So block 10 is DE09, block 16 is DE0F, block 74 is DE49 | inf | sheet, [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py) |
| Each line holds 5 data bytes plus 1 checksum byte (printed as three 4-hex groups, for example `8AF8 6F70 3DC8`); the DID value holds the data bytes of all lines of that block in order | 2+ | [consp asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py), [FORScan forum p=16895](https://forum.forscan.org/viewtopic.php?p=16895) |
| The last line of some blocks is shorter than 5 bytes: APIM Sync 3 blocks are 10, 12, 5, 7, 6, 1, 16, 10, 20 and 20 bytes | 1 | [consp asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py) |
| The checksum is not part of the DID value: the decoder reads UCDS XML blocks tagged DExx as pure data and strips two hex characters per line from FORScan files | 1 (inference from code) | [consp asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py) |
| FORScan files: `.ABT` backups (older style `7D0-01-01 xxxx xxxx xx`, newer style with `G` in place of the dashes), `.AB` factory XML from Ford, `.XML` UCDS | 1 | [consp asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py) |
| Per-module as-built span in the 2015-2020 community sheet (highest block / highest line): BCM 74/5, DDM 22/5, IPC 10/2, SCMG 10/2, SODL 10/2, DSM 11/2, TCU 16/2, APIM 9/4, ACM 8/6, SCME 8/1, RCM 6/4, PAM 5/1, IPMB 5/2, ABS 4/4, IPMA 4/2, PSCM 2/3, FCIM 2/2, TRM 2/1, HSWM 2/1, SCCM 9/1, DSP 3/1, FCDIM 1/1. No PCM or TCM entries | 1 | sheet |
| BCM as-built size is disputed: FORScan shows 68 lines while the Ford download shows 47 (another vehicle). Ford's factory file for this truck holds 134 BCM lines in blocks 01 to 63 | 1 (search summary of a forum post); this truck measured | [fordescape.org BCM tutorial](https://www.fordescape.org/threads/bcm-replacement-reprogramming-a-forscan-tutorial-for-the-technically-inclined.120488/) |

### Checksum rule

| Fact | Conf | Sources |
|---|---|---|
| Checksum = low byte of the sum of: the two bytes of the module ID (for 7D0: 0x07 and 0xD0), the block number, the line number, and the 5 data bytes | 2+ | [consp asbuilt.py checksum()](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py), worked example in [FORScan forum p=16895](https://forum.forscan.org/viewtopic.php?p=16895) |
| Verified by hand on the forum's published lines for module 720: `8A F8 6F 70 3D` gives 0x2C8 so checksum C8, and the modified line `BA F8 6F 73 3D` gives 0x2FB so FB; both match what the poster printed. The first-byte change 8A to BA (plus 0x30) and 70 to 73 (plus 3) move the checksum C8 to FB | 2+ | [FORScan forum p=16895](https://forum.forscan.org/viewtopic.php?p=16895) checked on 2026-10-28 |
| Checked on Ford's factory file for this truck's VIN: all 300 module lines fit the rule when the block and line enter as the label's digits read as one hex byte each, although the labels count in decimal (09 is followed by 10, no A to F). Block 10 adds 0x10, a binary-coded decimal byte; read as decimal (0x0A) only 151 of 300 fit. The file's 9 PCM lines (labelled PCM 1 to 9, no module address) fit 0x10 + n + data, and its vehicle data line fits the data alone | 1 (measured) | `crates/asbuilt/src/factory.rs`, 2026-10-28 |
| FORScan recomputes the checksum itself when it writes; a wrong checksum in a typed line gives a checksum error | 2+ | [FORScan forum p=16895](https://forum.forscan.org/viewtopic.php?p=16895), [FORScan forum t=2012](https://forum.forscan.org/viewtopic.php?f=16&t=2012&start=100) |
| Whether the module itself validates anything beyond DID length is not documented | inf | none |

### Writing as-built

| Fact | Conf | Sources |
|---|---|---|
| FORScan's two views: "Module Configuration (As Built format)" for backup, restore and hex editing (Save All, Load All, Write All, per-block write, load factory `.AB`), and "Module Configuration" for named parameters (edit, Write; no import or export) | 1 | [FORScan forum t=17208](https://forum.forscan.org/viewtopic.php?t=17208) |
| The write unit is a block. A save only reads and writes a file; modules are changed only by the Write button | 1 | [FORScan forum t=17208](https://forum.forscan.org/viewtopic.php?t=17208), [fordescape.org BCM tutorial](https://www.fordescape.org/threads/bcm-replacement-reprogramming-a-forscan-tutorial-for-the-technically-inclined.120488/) |
| Some bytes are write-once or locked: a 2015 Mustang BCM returned "Irreversible data change detected" for block 726-22-02 byte 3 | 1 | [FORScan forum p=83352](https://forum.forscan.org/viewtopic.php?p=83352) |
| The write service is 0x2E (WriteDataByIdentifier, response 0x6E) on the same DExx DID. This is ISO 14229 behaviour; no Ford source states the exact request FORScan sends | inf | [Wikipedia UDS](https://en.wikipedia.org/wiki/Unified_Diagnostic_Services), [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html) |
| Writes need FORScan's extended license, Windows only | 2+ | [FORScan home](https://forscan.org/home.html), [FORScan license page](https://forscan.org/support/show_content.php?lang=en&product_id=fswf&issue=el_what_is_it) |

## 2. Diagnostic sessions and keep-alive

| Fact | Conf | Sources |
|---|---|---|
| 0x10 values: 01 default, 02 programming, 03 extended; 0x3E 00 tester present (3E 80 suppresses the reply); ECUs often refuse a session change while the vehicle is moving (NRC 0x22) | 2+ (ISO 14229) | [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html), [Wikipedia UDS](https://en.wikipedia.org/wiki/Unified_Diagnostic_Services) |
| Ford reads: default session works for standard DIDs; some Ford PCM DIDs are "extended only" and need `10 03` | 2+ | [sniff-ford-pids](https://github.com/thisisbalu/sniff-ford-pids), [TheTom ford_f150_diagnostics](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_diagnostics.md) |
| Which session FORScan opens for as-built reads and writes is not documented in any source found | inf | none |
| Slow replies come as NRC 0x78 (response pending); the client keeps waiting and must not resend | 2+ | [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html), [open-obd-gui UDSService](https://github.com/nicremo/open-obd-gui/blob/main/Sources/DiagnosticEngine/UDSService.swift) |
| Read-only policy used by one open tool: OBD 01, 02, 03, 06, 07, 09, 0A; UDS 22, 19 (01, 02, 03, 04, 06, 0A), 3E, 10 01 | 1 | [open-obd-gui README](https://github.com/nicremo/open-obd-gui) |

## 3. SecurityAccess (0x27)

Algorithm tables and secrets are described here, not reproduced.

| Fact | Conf | Sources |
|---|---|---|
| Legacy Ford SecurityAccess: 3-byte seed, 3-byte key, computed with a 24-bit Galois LFSR cipher keyed by a 5-byte per-module, per-level secret | 2+ | [JJTech0130 gist](https://gist.github.com/JJTech0130/3ff9b5c0b348326f12f7c41d30464158) (cites the "Beneath the Bonnet" paper), [Ol-Swamp-Donkey repo](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), [Ford-ECU-Bruteforcer](https://github.com/jakka351/Ford-ECU-Bruteforcer) |
| Newer modules use a different scheme: HMAC-SHA1 over a 16-byte seed with a 12-byte secret (two variants), reversed from a library on a Ford gateway. Not expected on 2015-2017 | 1 | [JJTech0130 gist](https://gist.github.com/JJTech0130/3ff9b5c0b348326f12f7c41d30464158) |
| The algorithm is public in open source (gist, Ol-Swamp-Donkey, a C# brute-forcer, Radzio442's Ford-UDS-Studio-MAC). The secrets are the hard part: they differ per module and level | 2+ | [Radzio442 Ford-UDS-Studio-MAC](https://github.com/Radzio442/Ford-UDS-Studio-MAC), [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), [Ford-ECU-Bruteforcer](https://github.com/jakka351/Ford-ECU-Bruteforcer) |
| Published secrets exist for a small set: level-3 (configuration) for IPC 720, RCM 737, OCS 751 and PSCM 730 on a 2019 F-150; level-1 examples for IPC 720, ACM 727, APIM 7D0 and IPMA 706 in Ford-UDS-Studio-MAC; a keybag of about 349 known secrets behind the brute-forcer | 2+ | [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), [Radzio442](https://github.com/Radzio442/Ford-UDS-Studio-MAC), [Ford-ECU-Bruteforcer](https://github.com/jakka351/Ford-ECU-Bruteforcer) |
| One captured (seed, key) pair leaves 2^16 equivalent secrets, and any one unlocks that module and level for all seeds, so a missing secret can be derived once from a sniffed FORScan unlock | 1 | [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) |
| Level naming: level 1 (`27 01` seed, `27 02` key) is firmware programming; level 3 is configuration and as-built. Level 3 using `27 03` / `27 04` follows ISO odd/even numbering and is inferred | 1 (naming), inf (sub-function numbers) | [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html) |
| Wrong key gives NRC 0x35, repeated wrong keys NRC 0x36, then a lockout delay NRC 0x37; a wrong key length gives NRC 0x13 | 2+ | [Wikipedia UDS](https://en.wikipedia.org/wiki/Unified_Diagnostic_Services), [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) |
| The brute-forcer repository states one tested module set (audio control module, audio interface module, instrument cluster) and says "pre 2011" with a 3-byte seed and 5-byte secret | 1 | [Ford-ECU-Bruteforcer](https://github.com/jakka351/Ford-ECU-Bruteforcer) |
| Powertrain modules that need it may need FEPS (about 18 V on OBD pin 13) before an unlock; FORScan's own thread tells users about FEPS where pin 13 has a metal contact | 2+ | [Ford-ECU-Bruteforcer](https://github.com/jakka351/Ford-ECU-Bruteforcer), [FORScan forum t=17208](https://forum.forscan.org/viewtopic.php?t=17208) |
| A forum report says the brute-forcer's keybag matched FORScan's output on a 2018 cluster, and that secret bytes sit in a contiguous block across several modules | 1 (search summary; page returned 403) | [pcmhacking.net t=8542](https://pcmhacking.net/forums/viewtopic.php?t=8542) |
| UnlockECU (MIT, C#) has 3038 definitions and no Ford provider, so it covers none of this | 2+ | [jglim/UnlockECU db.json](https://github.com/jglim/UnlockECU/blob/master/UnlockECU/db.json) checked 2026-10-28 |

### Which modules need a key to write as-built (2019 F-150, one tester)

On this truck the BCM (726) took writes on 2026-12-23 with no key, in the extended session (`10 03`), and refused it in the default one with NRC 0x7F ([dashboard.md](../dashboard.md#the-first-write-to-a-real-vehicle)). The instrument cluster (720) and the steering column module (724) refused theirs with NRC 0x33, so both want a key. The cluster then took the level-3 key made with the 2019 secret (`27 03`, `27 04`, 3-byte seed) and three writes of DE00, so the sub-function numbers hold and the 2016 truck shares that secret. The steering column's secret is not known.

| Module | Needs a key for a config write | Notes | Conf |
|---|---|---|---|
| IPC 720 | yes, legacy scheme | The one comfort module that gates config | 1 |
| RCM 737 | yes, legacy scheme | Airbags | 1 |
| OCS 751 | yes, legacy scheme | Airbags | 1 |
| PSCM 730 | yes, legacy scheme | Steering | 1 |
| ABS 760 | yes, a longer different scheme (NRC 0x13 on a short key) | Brakes | 1 |
| IPMA 706 | yes, same longer scheme | Camera | 1 |
| DDM 740, PDM 741, RTM, FCIM 7A7 | no seed issued; config writes accepted | | 1 |
| BCM 726, APIM 7D0, PCM 7E0 | no seed issued during as-built writes | | 1 |

All from [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), who sniffed FORScan guided writes on a 2019 truck. Whether the 2016 truck behaves the same is an open question. Decision 6 already requires human approval for RCM, ABS and PSCM writes, which matches this list.

## 4. Module reset after a write

| Fact | Conf | Sources |
|---|---|---|
| ISO 11 01 is a hard reset; many ECUs refuse it in the default session (10 02 first); 11 81 suppresses the reply | 1 | [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html) |
| FORScan lists "Module Reset/Configuration" as an extended-license function and, separately, "reset learned PCM parameters" | 2+ | [FORScan license page](https://forscan.org/support/show_content.php?lang=en&product_id=fswf&issue=el_what_is_it), [FORScan forum t=16540](https://forum.forscan.org/viewtopic.php?t=16540) |
| Which Ford modules need a reset or an ignition cycle after an as-built write is not documented in any source found | inf | none |

## 5. Reading DTCs

| Method | Request | Notes | Conf | Sources |
|---|---|---|---|---|
| OBD mode 03 stored, 07 pending, 0A permanent | `03`, `07`, `0A` (no PID), functional 7DF or physical 7E0/7E1 | 2 bytes per code; top two bits give P, C, B, U; mode 0A holds permanent codes | 2+ | [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs), [open-obd-gui README](https://github.com/nicremo/open-obd-gui) |
| UDS reportNumberOfDTCByStatusMask | `19 01 FF` | Count of codes with any status | 2+ | [open-obd-gui UDS.swift](https://github.com/nicremo/open-obd-gui/blob/main/Sources/OBDCore/UDS.swift), [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html) |
| UDS reportDTCByStatusMask | `19 02 FF` | Reply `59 02 <availability mask>` then 4-byte records: 3-byte DTC (the third byte is the failure type, for example P0401-00) plus status byte | 2+ | [open-obd-gui UDS.swift](https://github.com/nicremo/open-obd-gui/blob/main/Sources/OBDCore/UDS.swift), [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html), [TheTom ford_f150_diagnostics](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_diagnostics.md) |
| Snapshot and extended data | `19 04 <DTC> FF`, `19 06 <DTC> FF` | Freeze-frame style data per code | 1 | [open-obd-gui UDS.swift](https://github.com/nicremo/open-obd-gui/blob/main/Sources/OBDCore/UDS.swift) |
| Mask 04 selects pending codes in the status byte | `19 02 04` | | 1 | [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html) |
| Clearing | OBD mode 04; UDS 0x14 | Not on the read-only list of the open tools; needs a human approval path in this project | 1 | [open-obd-gui README](https://github.com/nicremo/open-obd-gui) |

Ford sets many body and chassis DTCs only in the owning module, so the full picture is the OBD codes from 7E0 plus `19 02 FF` against every responding module. A module scan is TesterPresent (`3E 00`) to each candidate address, falling back to `22 F188` on catalog addresses ([open-obd-gui ModuleDiscovery](https://github.com/nicremo/open-obd-gui/blob/main/Sources/DiagnosticEngine/ModuleDiscovery.swift), 1).

## 6. Live data

| Fact | Conf | Sources |
|---|---|---|
| Ford "mode 22" PIDs are UDS ReadDataByIdentifier (22 plus 2-byte DID) addressed to one module; one DID per request on the OBDb and sniffing tools | 2+ | [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json), [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html) |
| The OBDb F-150 signal set has 116 read commands: 93 on 7E0, 9 on 726, 9 on 760, 3 on 720, 1 on 764, 1 on 7DF (a transmission temperature DID 1E1C sent functionally) | 1 | [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json) counted 2026-10-28 |
| BCM serves tire pressures (2813 to 2818), battery age, charge and temperature; 760 serves parking brake; 720 serves odometer | 1 | [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json) |
| Ford reuses DIDs differently across model, year, engine and even plant; the vehicle is the only ground truth for which DIDs answer. Negative replies: 7F 22 31 or 12 or 11 mean absent, 78 means retry | 1 | [sniff-ford-pids](https://github.com/thisisbalu/sniff-ford-pids) |
| Standard OBD data: mode 01 PIDs and mode 09 (PID 02 VIN, 04 calibration ID, 06 CVN) | 2+ | [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs) |

## 7. PCM and TCM in full

| Item | Finding | Conf | Sources |
|---|---|---|---|
| IDs | PCM 7E0/7E8; TCM 7E1/7E9 (10R80 trucks) | 2+ | see `network.md` |
| Transmission on this truck | 2016 2.7L has the 6R80, which the PCM controls; no TCM expected | 2+ (PCM runs the 6R80), 1 (year pairing) | [f150forum 562410](https://www.f150forum.com/f118/transmission-control-module-tcm-562410/), [Wikipedia 13th gen](https://en.wikipedia.org/wiki/Ford_F-Series_(thirteenth_generation)) |
| Session for reads | Default session for most DIDs; extended session (10 03) for "extended only" PIDs | 2+ | [sniff-ford-pids](https://github.com/thisisbalu/sniff-ford-pids), [TheTom ford_f150_diagnostics](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_diagnostics.md) |
| Session for flashing | Programming session plus level-1 SecurityAccess; the Ford software only starts a flash if the module is behind on calibration and computes the key on Ford's server | 1 | [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) |
| SecurityAccess for as-built | The PCM issued no seed during FORScan as-built writes on a 2019 truck | 1 | [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) |
| FEPS | Some PCM unlocks and VID programming need FEPS on pin 13; FORScan's guidance: version 2.4 or later with Module Firmware Update for certain PCM VID changes | 2+ | [FORScan forum t=17208](https://forum.forscan.org/viewtopic.php?t=17208), [Ford-ECU-Bruteforcer](https://github.com/jakka351/Ford-ECU-Bruteforcer) |
| PCM as-built | The PCM file has a VID block handled separately; blocks 7E0-02 and 7E0-03 are internal data, not factory as-built. VIN, axle ratio and tire size live in the BCM and are loaded by the other modules | 1 | [FORScan forum t=24071](https://forum.forscan.org/viewtopic.php?t=24071) |
| PCM replacement flow | Write VIN to the VID block, reset learned parameters, program PATS keys, check cruise, gear ratio and tire size | 1 | [FORScan forum t=16540](https://forum.forscan.org/viewtopic.php?t=16540) |
| As-built never clears a tune; clearing needs a reflash to stock | 1 | [FORScan forum t=24071](https://forum.forscan.org/viewtopic.php?t=24071) |
| Tuned PCM in FORScan | Reports of a "custom tune detected" message and of connection trouble after flashing back to stock | 1 | [f150forum 513805](https://www.f150forum.com/f118/forscan-custome-tune-513805/) |
| Live-data DIDs | OBDb has 93 PCM DIDs for F-150 (cam position, fuel pressure, lambda, misfire counters, octane adjustment, throttle inlet pressure, torque request) | 1 | [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json) |
| Transmission DIDs (10R80 trucks) | 1E1C temperature (also on OBDb), 1E12 current gear (one hobby profile) | 1 | [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json), [TheTom ford_f150_diagnostics](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_diagnostics.md) |
| Caution on actuator commands | One project warns that repeated coil-output commands on 2015-2017 3.5L PCMs can damage the coil drivers. Unverified, 3.5L only | 1 | [TheTom ford_f150_diagnostics](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_diagnostics.md) |

### Identifiers the PCM and TCM report (strategy, calibration, hardware)

| DID or request | Reports | Conf | Sources |
|---|---|---|---|
| F188 | Manufacturer ECU software number, which Ford calls the strategy. Format: letter, 3 characters, dash, 5 or 6 characters, dash, 2 or more letters (PCM software base 12A650, for example `HL3A-12A650-BBB`) | 2+ | [f150forum 513805](https://www.f150forum.com/f118/forscan-custome-tune-513805/), [open-obd-gui dids.json](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/dids.json), [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py) (firmware version regex) |
| F111 | Hardware or core assembly number | 2+ | [f150forum 513805](https://www.f150forum.com/f118/forscan-custome-tune-513805/), [open-obd-gui dids.json](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/dids.json) |
| F113 | Part number or delivery assembly number | 2+ | [f150forum 513805](https://www.f150forum.com/f118/forscan-custome-tune-513805/), [FORScan forum t=2478](https://forum.forscan.org/viewtopic.php?t=2478), [open-obd-gui dids.json](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/dids.json) |
| F124 | Calibration identifier (PCM calibration base 14C204, for example `HL3A-14C204-BMN`). One thread says F124 holds the strategy, which conflicts with F188 | conflict | [open-obd-gui dids.json](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/dids.json), [FORScan forum t=2478](https://forum.forscan.org/viewtopic.php?t=2478), [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md) |
| F190 | VIN | 2+ | [open-obd-gui dids.json](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/dids.json), [RAMN UDS examples](https://ramn.readthedocs.io/en/latest/userguide/diag_tutorial.html) |
| F197 | System name or engine type | 1 | [OBDb Ford-Expedition PR 222](https://github.com/OBDb/Ford-Expedition/pull/222), [open-obd-gui dids.json](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/dids.json) |
| Mode 09 PID 02, 04, 06, 0A | VIN, calibration IDs, calibration verification numbers, ECU name | 2+ | [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs), [OBDb Ford-Expedition PR 222](https://github.com/OBDb/Ford-Expedition/pull/222) |
| FORScan profile fields (2017 3.5L, PCM and TCM) | Software P/N, calibration P/N, strategy or serial, VIN, config P/N (PCM config base 12B684, TCM config base 14F106) | 1 | [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md) |
| After a dealer calibration update the encoded part number prefix and suffix, the strategy and the tear tag code change | 1 (search summary) | [f150forum 513805](https://www.f150forum.com/f118/forscan-custome-tune-513805/) |

## 8. The OBDLink side

Primary source: [OBDLink Family Reference and Programming Manual, revision F, 2025-08-29](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) (also reached through https://www.obdlink.com/frpm/). Read in full for this map. Section numbers below are its own. The 2011 [MX protocol commands sheet](https://www.scantool.net/downloads/118/mx_protocol_commands.pdf) is the older MX list with the same presets. All rows are conf 1 (one vendor manual) unless a second source is named.

### Devices

| Device | Chip | Link | Status in manual | MS-CAN |
|---|---|---|---|---|
| OBDLink MX+ | STN2255 (out of production), STN2256 (active) | Classic Bluetooth | listed | yes |
| OBDLink MX Wi-Fi | STN1152 | Wi-Fi | obsolete | yes |
| OBDLink MX Bluetooth | STN1150, STN1151 | Classic Bluetooth | obsolete | yes |
| OBDLink EX | STN2230 to STN2232 | USB | active | yes |

### Start-up and framing

| Command | Documented behavior |
|---|---|
| `ATZ` | Reboot. Prints `ELM327 v1.4b` then the `>` prompt; wait for `>` before the next command. Every command ends in carriage return; spaces are ignored; a bare carriage return repeats the last command |
| `ATWS` | Warm start, skips the LED test and keeps the chosen UART baud |
| `ATD` | Restore runtime defaults without reboot |
| `ATE0`, `ATL0`, `ATS0`/`ATS1`, `ATH1` | Echo off, no line feeds, spaces off or on, headers on. ATH1 plus ATCAF1 is the manual's recommended setting for most applications |
| `ATCAF1` | CAN auto formatting: PCI byte generated for requests, PCI and padding removed from replies, multi-frame replies print a length line then `0:`, `1:` sequence lines. With ATH1 raw frames print with their IDs (the manual's example shows `7E8 10 14 49 02 ...`) |
| `ATCAF0` | No PCI generated, all frames printed raw; requests are still padded unless ATV1 |
| `ATAL` / `ATNL` | Allow long messages (more than 7 bytes) or normal length (default). The limit is on what is received: the manual says it is not enforced for requests, so a long write does not need it |
| `ATV1` / `ATV0` | Variable or fixed DLC on CAN (default fixed, 8) |
| `ATD1` | Print the DLC between ID and data (needs ATH1) |
| `ATAT0/1/2` | Adaptive timing off, normal (default), aggressive |
| `ATI`, `STI`, `STDI`, `STDIX`, `STSN`, `STMFR` | ELM version string, firmware ID, hardware ID, extended info, serial number, manufacturer |
| `ATRV` or `STVR` | Battery voltage (STVR is the preferred form) |

Second source for the init sequence (ATZ, ATE0, ATL0, ATS1, ATH1, ATCAF1, ATAT1, then `STI`, `STDI`, `STMFR`, `STSN`, `ATRV`): [open-obd-gui AdapterDriver.swift](https://github.com/nicremo/open-obd-gui/blob/main/Sources/AdapterKit/AdapterDriver.swift) (2+).

### Protocol selection (section 8.6)

| Command | Documented behavior |
|---|---|
| `STP p` | Select a preset by number; returns `?` if unsupported. Does not open the channel; `STPO` or sending a request does |
| `STPR`, `STPRS` | Print the preset number, print the preset string |
| `STPO`, `STPC` | Open, close the current protocol |
| `STPBR baud`, `STPBRR` | Set the protocol baud rate (decimal bps, rounded to the nearest achievable), print the actual rate. Only ISO and CAN presets allow it |
| Presets | 31 ISO 11898 11-bit 500 kbps; 32 same 29-bit; 33 ISO 15765 11-bit 500 kbps DLC 8; 34 29-bit; 35 and 36 at 250 kbps; 51 to 54 MS-CAN at 125 kbps (51 and 52 ISO 11898 11-bit and 29-bit, 53 and 54 ISO 15765 11-bit and 29-bit); 61 to 64 SW-CAN 33.3 kbps; 41 and 42 J1939 |
| `ATSP p` | ELM-compatible preset setter that also saves it to non-volatile memory; the manual recommends STP for everything except automatic |
| One channel at a time | The chip has one CAN peripheral mapped to different pins by software, so HS-CAN (pins 6/14), MS-CAN (pins 3/11) and SW-CAN (pin 1) cannot run together |
| STP and filters | Using STP overwrites the CAN hardware filter, mask and flow-control filters set earlier; reissue `ATCRA`/`ATCF`/`ATCM` after STP |
| `STPTO ms`, `STPTOT ms`, `STPTRQ ms` | OBD request timeout (default 102 ms), bus-access timeout (default 50 ms on CAN), minimum gap between response and next request (default 0) |
| `STPX h:<id>, d:<data>, t:<ms>, r:<count>, x:<ext>` | Send an arbitrary message with per-message header, data, timeout, expected response count and extended address; `l:<length>` prompts `DATA>` for long payloads. Maximum size: MX+ 4k, MX and LX 2k. The MX Wi-Fi is not listed (shares the MX firmware family, so 2k is inferred) |

### To switch to MS-CAN (MX+ and MX Wi-Fi)

| Step | Command | Note |
|---|---|---|
| 1 | `STP 53` | MS-CAN, ISO 15765, 11-bit, 125 kbps |
| 2 | `STPBR 500000` | Only if the bus on pins 3/11 turns out to be a 500 kbps HS2 bus (reported on a 2019 F-150 and on a Fusion Hybrid; unmeasured on this truck) |
| 3 | `STPR`, `STPBRR` | Verify preset and actual baud |
| 4 | `ATSH`, `ATCRA` or `STFPA` again | STP wiped the filters |
| 5 | `STPO` or the first request | Opens the channel |
| Back | `STP 33` | Returns to HS-CAN pins 6/14 |

Second source for STP 53 plus STPBR: [DashDeck PR 50](https://github.com/jasonPenner83/DashDeck/pull/50), [FORScan forum t=970](https://forum.forscan.org/viewtopic.php?t=970), [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) (2+). That repo also reports that `ATSP6` captured zero frames in monitor mode on an EX while the STN-native `STP53`, `STPBRxxxxxx`, `STPO` setup worked. FORScan's own MS-CAN path on STN chips is `STPBR125000` ([TheTom findings](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/forscan_decompile_findings.md), 1).

### Headers and receive filters

| Command | Documented behavior |
|---|---|
| `ATSH 7E0` (or `ATSH 00 07 E0`) | Set the request ID. 11-bit accepts the 3-nibble shorthand; 29-bit takes 4 bytes, or 3 bytes plus `ATCP` for the top 5 bits |
| `ATCRA pattern` | Set the CAN hardware filter pattern with mask all ones; `X` is don't-care (`ATCRA 7EX`). `ATAR` or `ATCRA` with no argument resets it to automatic |
| `ATCF pattern`, `ATCM mask` | Set pattern and mask separately (the older form) |
| `STFA` | Enable automatic filtering (set from the current header); `STFAC` clears all filters |
| `STFPA pattern,mask` / `STFPC` | Add or clear pass filters (0 to 5 bytes; for 11-bit CAN the first two bytes are the ID with the top 5 bits don't-care). Replaces the deprecated `STFAP`, `STFCP` |
| `STFBA`, `STFBC` | Block filters |
| `STFFCA`, `STFFCC` | Flow-control filters; with 11-bit addresses also add matching `STCFCPA` pairs |
| Memory | Each filter allocates RAM; expect an `OUT OF MEMORY` error and keep the message buffer in mind |
| Automatic mode | While automatic, filters follow the header: 11-bit CAN gets pattern `7E8` mask `7F8` for flow control by default, 29-bit gets `18DAF100`/`1FFFFF00`. Setting any custom filter turns automatic mode off |

### ISO-TP flow control and addressing

| Command | Documented behavior |
|---|---|
| `ATCFC1` / `ATCFC0` | Automatic CAN flow control on or off (never sent while monitoring) |
| `ATFCSM 0/1/2` | 0 automatic, 1 user-defined ID and data, 2 automatic ID with user data |
| `ATFCSH id`, `ATFCSD bytes` | Flow-control header and data (1 to 5 bytes). Example in the manual: `ATFCSD 30 02 10` sets block size 2 and STmin 16 ms |
| `STCFCPA tx,rx` / `STCFCPC` | Add or clear flow-control address pairs (`STCFCPA 7E0, 7E8`). Adding a pair disables automatic pair generation. Replaces the deprecated `STCAFCP` |
| Default pair | Flow-control frames go to the receive ID minus 8, so a Ford 11-bit module at 7E8 receives flow control on 7E0 with no setup |
| `STCAF fmt[,tt]` | Addressing format: 0 normal (default), 1 extended with target address, 2 mixed |
| `ATTA hh` | Tester address (extended addressing); close the protocol with STPC before changing it mid-session |
| `STCSEGT 1`, `STCSEGR 1` | Turn on segmentation for transmitted and received multi-frame messages (default off). On transmit the separation time follows the ECU's STmin, and `STCSTM ms` adds to it (up to 127 ms) |
| `STCTOR fc,cf` | Flow-control and consecutive-frame receive timeouts; defaults 75 ms and 150 ms |
| `ATCS` | Print CAN error counters; transmit count above 255 means bus-off |
| ISO-TP rules (generic) | First frame PCI 1, consecutive 2, flow control 3; FS 0 continue, 1 wait, 2 overflow; BS 0 means no further flow control; STmin 0x00 to 0x7F is milliseconds, 0xF1 to 0xF9 is 100 to 900 microseconds | [Wikipedia ISO 15765-2](https://en.wikipedia.org/wiki/ISO_15765-2) |

A request over 7 bytes on an ISO 15765 preset needs `STCSEGT 1`: the adapter then splits it into frames, inserts the PCI bytes and waits for the module's flow control. `STPX` turns segmentation on for its own message and back afterwards. If no flow control comes, the adapter prints `FC RX TIMEOUT`; the manual gives a filter that blocks it, or a missing `STCFCPA` pair, as the causes. Not documented: whether the flow control frame is printed with ATH1, and what a long request does with segmentation off.

### Monitoring

| Command | Documented behavior |
|---|---|
| `STM [n]` | Monitor using the current filters; stops on any character. `STMA [n]` monitors all traffic |
| `STCMM 0/1/2` | Monitor mode: 0 receive only, no ACK (default, the right choice for a passive tap), 1 normal node with ACKs, 2 receive all frames including errors |

### Bluetooth serial and Wi-Fi TCP

| Topic | Bluetooth SPP (MX+) | Wi-Fi TCP (MX Wi-Fi) | Conf |
|---|---|---|---|
| Command set | Same AT and ST sets; both are STN devices | Same | 1 (FRPM lists both chips in one family) |
| UART baud | Fixed by the device and not changeable, so `STBR` and `STSBR` do nothing useful | Not applicable on the wire | 1 ([FRPM section 6](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf)) |
| Extra commands | `STBTCOD`, `STBTDN`, `STBTI`, `STBTIX`, `STBTPM` (classic Bluetooth only; need a power cycle to take effect) | None listed: section 8.12 names only MX+, MX, LX (classic) and CX, Carbyte (BLE) | 1 |
| Address | Pair and open a serial port | `192.168.0.10` port `35000` in the adapter's own network; infrastructure mode through `obdconfig.com` joins an existing router | 2+ ([OBDLink troubleshooting](https://www.obdlink.com/mxwf/troubleshooting-guide/), [OBDLink infrastructure guide](https://www.obdlink.com/mxwf/advanced-guides/access-infrastructure-mode/)) |
| Sleep | Voltage and protocol-activity triggers per section 15.6.8 | Default: sleeps after 2 hours of UART inactivity, wakes on a Wi-Fi connection or a voltage change | 1 ([FRPM section 15.6.9](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf)) |
| Reported rough edge | iOS access to the MX+ is by an Apple accessory path, not plain SPP | A forum user could not make Windows FORScan connect to an MX Wi-Fi at that address although iOS apps could | 1 ([FORScan forum t=3003, search summary](https://forscan.org/forum/viewtopic.php?f=4&t=3003)) |
| Windows FORScan guidance | FORScan names the OBDLink EX (USB) for Windows configuration and the MX+ (Bluetooth) for mobile; the independent guide site says Bluetooth links dropped during writes in some reports | | 2+ ([FORScan home](https://forscan.org/home.html), [FORScan forum t=394239 via f150forum](https://www.f150forum.com/f118/trouble-forscan-reading-ms-can-modules-394239/)) |

Both links expose the same ELM-style text stream, so the Rust transport layer (decision 3) can treat them as a byte pipe with one command parser. A link that drops during an as-built write is the main risk: decision 6 already requires a backup first and a readback after.

## 9. Open questions that only the truck can settle

| Question | Settles with |
|---|---|
| Exact request FORScan sends for an as-built write, and the session it uses | A read-only scan first; a writes trace is not possible without writing |
| Whether this truck's pins 3/11 carry 125 or 500 kbps | `STP 53` listen test at both rates |
| Which modules besides the BCM need a key on a 2016 truck | A guarded `27 01` seed request per module (no key sent) |
| Whether the DID value length includes or excludes a checksum | Compare `22 DE00` on a module with a FORScan backup of the same block |
| The F124 versus F188 meaning on this PCM | Read F111, F113, F124, F188 and Mode 09 PID 04 side by side |
| Whether the 2016 truck reports an extra block count beyond the sheet's span | Read DE00 upward until NRC 0x31 |
