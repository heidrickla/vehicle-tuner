# Network map: 2015-2017 F-150 modules, IDs and buses

Desk research only, 2026-10-28. Nothing here was read from the truck. Target: 2016 F-150 XLT Sport, 2.7L EcoBoost (decision 1 in `docs/decisions.md`).

Confidence marks used in every table:

| Mark | Meaning |
|---|---|
| 2+ | confirmed by two or more independent sources |
| 1 | single source |
| inf | inferred from related facts, no source states it |

Several rows draw on the community FORScan spreadsheet in `data/source/` (decision 9). A public copy of that document is at [Scribd](https://www.scribd.com/document/586086720/FORScan-2015-2020-F150s-Livnitup); the local file is the one actually read, and it is the origin of the "sheet" evidence below.

## 1. Addressing rules

| Fact | Conf | Sources |
|---|---|---|
| Ford diagnostic IDs are 11-bit; the response ID is the request ID plus 8 (7E0/7E8, 720/728, 726/72E, 760/768, 764/76C, 737/73F, 751/759, 730/738) | 2+ | [OBDb Ford-F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json), [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), [open-obd-gui UDSService](https://github.com/nicremo/open-obd-gui/blob/main/Sources/DiagnosticEngine/UDSService.swift) |
| The node prefix of an as-built block (the `726` in `726-45-01`) equals the module's request CAN ID. Checked against independent ID sources for 720, 726, 730, 737, 760, 706, 7D0 | 2+ | [opendbc fingerprints](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/fingerprints.py), [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json), [consp asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py), sheet |
| For modules with no independent ID source (712, 714, 724, 727, 736, 740, 741, 744, 754, 776, 783, 791, 7A5, 7A7, 7B1, 7C4, 7C6) the request ID is the sheet prefix and the response is +8 | inf | sheet, rule above |
| OBD-II functional request 7DF; emissions ECUs listen on 7E0-7E7 and answer 7E8-7EF | 2+ | [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs), [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json) |
| Modules can be identified by Mode 09 PID 0A (ECU name) and DID F197 (system name) | 1 | [OBDb Ford-Expedition PR 222](https://github.com/OBDb/Ford-Expedition/pull/222) |
| ISO-TP flow control default in the OBDLink: transmit ID = receive ID minus 8, so Ford pairs need no custom flow-control pair | 2+ | [OBDLink FRPM rev F section 12](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [open-obd-gui UDSService](https://github.com/nicremo/open-obd-gui/blob/main/Sources/DiagnosticEngine/UDSService.swift) |

## 2. Physical buses and what the OBD port reaches

| Fact | Conf | Sources |
|---|---|---|
| HS-CAN is on OBD pins 6/14 at 500 kbps; the OBDLink presets for it are STP 31 to 36 (STP 33 is ISO 15765, 11-bit, 500 kbps) | 2+ | [OBDLink FRPM rev F section 8.6](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [MX protocol commands 2011](https://www.scantool.net/downloads/118/mx_protocol_commands.pdf) |
| The OBDLink MS-CAN presets (STP 51 to 54) are 125 kbps on the transceiver wired to pins 3/11; MS-CAN and HS-CAN cannot be active at the same time because the chip has one CAN peripheral muxed to different pins | 1 | [OBDLink FRPM rev F section 8.6](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| MX+ (STN2255, STN2256) and MX Wi-Fi (STN1152) both list MS-CAN support | 1 | [OBDLink FRPM rev F section 3.1](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| A 2019 F-150 carries traffic on pins 3/11 at 500 kbps and silence at 125 kbps (measured, DashDeck project); a 2015 Fusion Hybrid also carries HS2-CAN on pins 3/11 where older Fords carry MS-CAN | 2+ (for those vehicles) | [DashDeck PR 50](https://github.com/jasonPenner83/DashDeck/pull/50), [FORScan forum t=970](https://forum.forscan.org/viewtopic.php?t=970) |
| The speed on pins 3/11 of a 2015-2017 F-150 is not stated by any source found: generic pinouts say 125 kbps MS-CAN, the 2019 measurement says 500 kbps | inf | [OBDLink FRPM rev F](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [DashDeck PR 50](https://github.com/jasonPenner83/DashDeck/pull/50) |
| The way to reach pins 3/11 at 500 kbps with an OBDLink is the MS transceiver preset plus a baud change: `STP53` then `STPBR500000` | 2+ | [DashDeck PR 50](https://github.com/jasonPenner83/DashDeck/pull/50), [FORScan forum t=970](https://forum.forscan.org/viewtopic.php?t=970), [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) |
| FORScan's own MS-CAN path on an STN chip is `STPBR125000` after selecting protocol B (from a memory-dump analysis of FORScan 2.3.70) | 1 | [TheTom/elm327_obd_for_mac findings](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/forscan_decompile_findings.md) |
| FORScan carries bus names HS CAN, HSCAN2 to HSCAN5, MSCAN, MSCAN2 and "Ford MS CAN GW", so it knows more buses than the OBD port exposes | 1 | [TheTom/elm327_obd_for_mac findings](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/forscan_decompile_findings.md) |
| Ford service text (quoted on a 2022 truck forum, 2021+ platform) says the gateway module is the only module that translates between networks and that only one diagnostic network talks to the scan tool directly | 1 (other generation) | [f150forum 565435](https://www.f150forum.com/f129/computer-modules-gateway-module-565435/) |
| 2013+ Fords have four buses (three HS and one MS); the HS and MS buses were bridged in the instrument cluster on older platforms | 1 | [f150forum 218728](https://www.f150forum.com/f2/accessing-advanced-ford-pids-scan-tool-218728/) |
| On a 2019 F-150 the IPC, RCM, OCS and PSCM answer on HS-CAN1 (pins 6/14, 500 kbps, 11-bit) and the APIM is on a bus the OBDLink EX cannot reach with its HS preset (reported as HS-CAN3) while a J2534 tool reaches it | 1 (other model year) | [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) |
| On 2016 F-150 trucks (2.7L and 3.5L), an OBDLink MX plus FORScan found PCM, OBD-II, APIM, PAM and BdyCM (BCM) in its HS pass; one 2.7L log also listed DCDC. The ACM and IPC were not found, and the FORScan administrator said the ACM sits on MS-CAN | 2+ (for the 2016 truck) | [FORScan forum t=4770](https://forum.forscan.org/viewtopic.php?t=4770), [FORScan forum p=14787](https://forum.forscan.org/viewtopic.php?f=5&p=14787), [f150forum 394239](https://www.f150forum.com/f118/trouble-forscan-reading-ms-can-modules-394239/) |
| A forum member states the BCM is on HS-CAN and the first connection happens only on HS-CAN | 1 | [f150forum 493506](https://www.f150forum.com/f118/forscan-not-reading-all-modules-493506/) |
| The 2015-2018 F-150 gateway module is built into the OBD connector assembly under the dash; part numbers FL3T-14F642-AB (2015) and GL3T-14F642-AA (2016) were posted | 1 | [f150forum 376899](https://www.f150forum.com/f118/gateway-module-mod-asy-smart-data-link-conn-376899/) |
| A 2017 F-150 FORScan profile lists GWM software GL3T-14F642-AA, matching the 2016 posting | 1 | [TheTom/elm327_obd_for_mac modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md) |

Bus summary for the design: HS-CAN1 on pins 6/14 at 500 kbps is the confirmed diagnostic bus (STP 33). Pins 3/11 are a second diagnostic bus whose speed on this truck is unknown (try STP 53 at 125 kbps first, then STPBR 500000). The adapter can listen to one bus at a time. HS3 and MS-CAN behind the gateway are not directly reachable.

## 3. Modules

Request/response IDs are hex. Bus column: HS1 = pins 6/14; P3/11 = pins 3/11 (speed to be measured); unk = no source.

| Module | Name | Request/Response | Bus | Does | 2016 XLT Sport 2.7 | Conf (ID) | Sources |
|---|---|---|---|---|---|---|---|
| PCM | Powertrain Control Module | 7E0/7E8 | HS1 | Engine control; on 6R80 trucks also transmission control | certain | 2+ | [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json), [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py), [f150forum 562410](https://www.f150forum.com/f118/transmission-control-module-tcm-562410/) |
| TCM | Transmission Control Module | 7E1/7E9 | HS1 | Separate transmission controller on 10R80 trucks. The 2.7L has the 6R80 for 2015-2017 and the 10R80 from 2018 | not expected (6R80 is run by the PCM) | 2+ (ID), 1 (no TCM on 6R80) | [OBDb Expedition PR 220-222](https://github.com/OBDb/Ford-Expedition/pull/222), [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md), [f150forum 562410](https://www.f150forum.com/f118/transmission-control-module-tcm-562410/), [Wikipedia 13th gen](https://en.wikipedia.org/wiki/Ford_F-Series_(thirteenth_generation)) |
| BCM (BdyCM in FORScan) | Body Control Module | 726/72E | HS1 (reached in the HS pass) | Lighting, locks, TPMS values, battery state, tire size and axle ratio source for other modules, start-stop switch (726-48-02) | certain | 2+ | [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json), [FORScan forum t=24071](https://forum.forscan.org/viewtopic.php?t=24071), [FORScan forum t=4770](https://forum.forscan.org/viewtopic.php?t=4770), sheet |
| IPC | Instrument Panel Cluster | 720/728 | HS1 on a 2019 truck; not seen in the HS pass on one 2016 truck | Gauges, message center, trip screens, cluster settings | certain | 2+ | [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json), [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), [FORScan forum t=4770](https://forum.forscan.org/viewtopic.php?t=4770) |
| APIM | Accessory Protocol Interface Module (SYNC) | 7D0/7D8 | found in HS pass on 2016 trucks; HS3 on a 2019 truck | Infotainment, 9 as-built blocks, Sync 1, 2 or 3 variants | certain (generation to be read) | 2+ | [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py), [consp asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py), [FORScan forum t=4770](https://forum.forscan.org/viewtopic.php?t=4770) |
| ACM | Audio Control Module | 727/72F | MS per FORScan administrator (not in HS pass) | Radio and audio control; 8 blocks | very likely | 2+ (ID: sheet, Radzio442) | [Ford-UDS-Studio-MAC](https://github.com/Radzio442/Ford-UDS-Studio-MAC), [FORScan forum p=14787](https://forum.forscan.org/viewtopic.php?f=5&p=14787), sheet |
| ABS | Anti-lock Brake / stability module | 760/768 | HS1 | Brakes, stability; as-built holds ABS-side vehicle data | certain | 2+ | [opendbc fingerprints](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/fingerprints.py), [OBDb F-150](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json) |
| PSCM | Power Steering Control Module (EPAS) | 730/738 | HS1 | Electric power steering | certain (EPAS since 2015 is inferred from opendbc listing 0x730 as eps on later Fords) | 2+ | [opendbc fingerprints](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/fingerprints.py), [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) |
| RCM | Restraints Control Module | 737/73F | HS1 | Airbags and belt pretensioners | certain | 2+ | [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json) |
| OCS | Occupant Classification System | 751/759 | HS1 | Passenger seat weight sensing for airbag | very likely | 1 (the Mondeo catalog uses 765) | [Ol-Swamp-Donkey](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess), [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json) |
| IPMA | Image Processing Module A (front camera) | 706/70E | HS1 | Lane and sign camera | option dependent | 2+ | [opendbc fingerprints](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/fingerprints.py), sheet |
| IPMB | Image Processing Module B | 7B1/7B9 | unk | Second camera module, surround camera | unlikely on XLT | inf | sheet |
| PAM | Parking Aid Module | 736/73E | found in HS pass on two 2016 trucks | Rear parking sensors | likely (found on both logged 2016 trucks) | 1 (ID), 2+ (present on 2016) | sheet, [FORScan forum t=4770](https://forum.forscan.org/viewtopic.php?t=4770), [FORScan forum p=14787](https://forum.forscan.org/viewtopic.php?f=5&p=14787) |
| TCU | Telematics Control Unit | 754/75C | unk | Modem; J and K series part sheets | unlikely (modem trucks) | 1 | sheet, [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md) |
| SCCM | Steering Column Control Module | 724/72C | unk | Column stalks, steering wheel switch | very likely | 1 | sheet, [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json) |
| FCIM | Front Controls Interface Module | 7A7/7AF | unk | Center stack buttons and climate controls | very likely | 2+ (sheet, TheTom; the Mondeo catalog has 7A6) | sheet, [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md) |
| FCDIM | Front Controls Display Interface Module | 7A5/7AD | unk | Basic Sync with 4 inch display; reverse camera enable | likely if base 4 inch Sync | 1 | sheet |
| DDM | Driver Door Module | 740/748 | unk | Mirror fold and tilt, windows, locks | very likely | 2+ | sheet, [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json), [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md) |
| PDM | Passenger Door Module | 741/749 | unk | Same for passenger door | very likely | 1 (TheTom says 742; sheet and open-obd-gui say 741) | sheet, [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json) |
| DSM | Driver Seat Module | 744/74C | unk | Memory seat | option dependent | 2+ | sheet, [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json) |
| HSWM | Heated Steering Wheel Module | 714/71C | unk | Heated wheel timeout | unlikely on XLT | inf | sheet |
| GWM | Gateway Module A (in the OBD connector) | 716/71E | the gateway itself | Joins the buses | certain to exist; diagnostic address unverified for 2015-2017 | 1 | [f150forum 376899](https://www.f150forum.com/f118/gateway-module-mod-asy-smart-data-link-conn-376899/), [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md) |
| TRM | Trailer module (sheet: turn and stop lamp outage, trailer perimeter alarm) | 791/799 | unk | Trailer lighting monitor | option dependent (trailer tow) | 1 (expansion of the acronym unconfirmed) | sheet |
| SODL | Side Obstacle Detection, left (driver) | 7C4/7CC | unk | Blind spot and cross traffic | option dependent | 1 | sheet |
| SODR | Side Obstacle Detection, right (passenger) | 7C6/7CE | unk | Same | option dependent | 1 | sheet |
| SCME | Seat climate module (sheet: heat set points, blower voltage; expansion of the acronym unconfirmed) | 776/77E | unk | Heated or cooled seat | option dependent | 1 | sheet |
| SCMG | Seat control module, driver (multi-contour bladders) | 712/71A | unk | Multi-contour seat | unlikely on XLT | 1 | sheet |
| SCMH | Seat control module, passenger | 713/71B | unk | Same | unlikely on XLT | 1 | sheet |
| DSP | Digital signal processor (premium audio) | 783/78B | unk | 2018+ sheet only | not for 2016 | 1 | sheet |
| DCDC | DC/DC converter | unknown | HS pass | Start-stop 12 V support (inferred) | present in one 2.7L log | 1 | [FORScan forum t=4770](https://forum.forscan.org/viewtopic.php?t=4770) |

Addresses other tools list for other modules, not shown above because no F-150 source ties them to 2015-2017:

| Address | Module per source | Conf | Source |
|---|---|---|---|
| 732 | Gear shift module (shift-by-wire) on 2020+ platforms | 1 | [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py) |
| 764/76C | Forward radar / cruise control module (cameras and radar on later Fords) | 2+ | [opendbc fingerprints](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/fingerprints.py), [opendbc FORD_CADS.dbc](https://github.com/commaai/opendbc/blob/master/opendbc/dbc/FORD_CADS.dbc) |
| 703 | Answers in Expedition captures (power transfer unit per OBDb) | 1 | [OBDb Ford-Expedition PR 220](https://github.com/OBDb/Ford-Expedition/pull/220) |
| 733/73B | HVAC module in a 2017 3.5L FORScan profile; also in the Mondeo catalog | 1 | [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md), [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json) |
| 797 | Steering angle sensor module | 1 (EU catalog) | [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json) |

Address conflicts found (the sheet is trusted for F-150 as-built prefixes; the 2017 profile table is noted by its author as approximate):

| Module | Value A | Value B | Reading |
|---|---|---|---|
| FCIM | 7A7 (sheet, TheTom) | 7A6 (Mondeo catalog) | F-150 uses 7A7 |
| PDM | 741 (sheet, open-obd-gui) | 742 (TheTom) | 741 |
| OCS | 751 (Ol-Swamp-Donkey, 2019 F-150) | 765 (Mondeo catalog) | 751 on F-150 |
| ACM | 727 (sheet, Radzio442) | 754 (TheTom, which also lists TCU at 754) | 727 |
| Park aid | 736 (sheet) | 727 (TheTom labelled it PSCM/GPSM) | 736 |

Source: [TheTom modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md) states its address column is approximate; [open-obd-gui modules](https://github.com/nicremo/open-obd-gui/blob/main/Sources/FordKnowledge/Resources/modules.json) targets Mondeo and Focus.

## 4. Modules a 2016 XLT Sport 2.7 most likely has

| Tier | Modules | Basis |
|---|---|---|
| Seen on 2016 F-150 FORScan logs | PCM, OBD-II (functional), APIM, PAM, BdyCM (BCM), DCDC | [FORScan forum t=4770](https://forum.forscan.org/viewtopic.php?t=4770), [FORScan forum p=14787](https://forum.forscan.org/viewtopic.php?f=5&p=14787) |
| Near certain on any 2015-2017 F-150 | ABS, PSCM, RCM, OCS, IPC, SCCM, FCIM, DDM, PDM, ACM, GWM | IDs in sections above; presence inferred |
| Depends on build options (to be read from the truck) | IPMA, IPMB, SODL, SODR, TRM, DSM, SCME, FCDIM, TCU | sheet option descriptions |
| Not expected | TCM (6R80 is in the PCM), DSP (2018+ sheet), SCMG/SCMH (multi-contour seats), HSWM | [Wikipedia 13th gen](https://en.wikipedia.org/wiki/Ford_F-Series_(thirteenth_generation)), sheet |

The truck's actual module list is an open question until a scan (section 5).

## 5. Questions only a read from the truck settles

| Question | Why it matters |
|---|---|
| Which modules answer on pins 6/14 and which on pins 3/11, and at what speed on pins 3/11 | Decides whether STP 33 alone is enough and whether MS/HS switching is needed |
| Does the IPC answer on HS-CAN1 on a 2016 truck | One 2016 log did not show it; the 2019 truck did |
| Is the ACM reachable at all from the OBD port | The FORScan administrator says it is on MS-CAN |
| Gateway diagnostic ID on this truck | No 2015-2017 source gives it |
| Which options this truck has (IPMA, SOD, TRM, DSM, FCDIM, TCU) | Sets the module set to map |
| Address of the DCDC module | Not in any source found |
| Whether this PCM answers any ID other than 7E0 (a TCM at 7E1) | Confirms the 6R80 has no separate controller |
