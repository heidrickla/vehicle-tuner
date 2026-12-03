# Durango configuration and diagnostic protocol (2016 WD)

Desk research, 2026-10-28. Nothing here was read from the vehicle. Neither AlfaOBD nor JScan publishes its wire protocol; what follows is what public sources show about the services, the configuration model and the security layer, with the gaps stated.

Confidence column: C = confirmed by two or more independent sources, S = single-source, I = inferred. The `yorch/pacifica-obd` documents describe a 2021 Pacifica, so any fact taken from them is a lead for a 2016 WD and is marked I for the Durango unless another source supports it.

## 1. Stack

| Layer | What the sources show | Conf | Sources |
|---|---|---|---|
| Link | Classic CAN, 11-bit IDs, 8-byte frames, ISO-TP (ISO 15765-2) segmentation. | C | [OBDb Durango signalset, all 11-bit](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json), [pacifica-obd technical.md](https://github.com/yorch/pacifica-obd/blob/main/docs/technical.md), [OBDLink FRPM STP 33 and STP 53 presets](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| Application on PCM and TCM | The Durango PCM and TCM answer both ISO 14230-style service 0x21 (read data by local identifier, one-byte ID) and UDS service 0x22 (two-byte DID). | S | [OBDb Durango signalset: commands 21 17, 21 18, 21 2D and 22 0174 and so on at 7E0, and 21 0A at 7E1](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json) |
| Application on body modules | UDS services 0x10, 0x14, 0x19, 0x22, 0x27, 0x2E, 0x2F, 0x31 on the 2021 Pacifica; the older KWP 0x3B (write by local ID) appears on older modules. | S (Pacifica) | [pacifica-obd fca-modules.md section 6.1](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Standard identification DIDs | 0xF190 VIN, 0xF187 part number, 0xF188 and 0xF189 software, 0xF191 hardware, plus the FCA-specific 0xF100 (CUSW id), 0xF110, 0xF154 (supplier id), 0xF1A5 (ISO or part code). Their presence on a 2016 WD modules is not confirmed. | S (Pacifica) | [pacifica-obd fca-modules.md section 4.1](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [pacifica-obd fca-seedkey-selector.md](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-seedkey-selector.md) |
| Generic OBD | Mode 01, 03, 07, 09 on 0x7DF to 0x7E0/0x7E1 as on any OBD-II car. | C | [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs), [OBDb SAEJ1979](https://github.com/OBDb/SAEJ1979) |
| Tool oracle | AlfaOBD (Windows and Android) and JScan (iOS and Android) exercise the real module behavior; both are closed source. Appcar DiagFCA (Windows) lists the same Durango module set. | C | [AlfaOBD home](https://alfaobd.com/), [JScan documentation](https://jscan-docs.readthedocs.io/en/latest/index.html), [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |

## 2. BCM vehicle configuration

What it is: the BCM (AlfaOBD's "Body Computer" control unit, labelled for this generation as MY2013-2017 / PowerNet) holds bit-packed configuration fields that say which hardware and features the car has and how it behaves. AlfaOBD presents them as named fields inside named groups under the procedure "Car Configuration Change". The BCM is the ECU that, on these cars, tells other modules what the vehicle is.

| Fact | Detail | Conf | Sources |
|---|---|---|---|
| Procedure name and entry | Active Diagnostics, procedure "Car Configuration Change", then pick an option and a value, then Start. | C | [Offroad Passport WK2 guide](https://offroadpassport.com/forums/topic/5690-how-to-calibrate-speedometer-change-tire-size-on-2021-jeep-grand-cherokee-wk2-using-alfaobd/), [Durango SRT forum post (Charger and Challenger, same BCM family)](https://www.durangosrt.org/goto/post?id=9265) |
| Control unit label | Body Computer, "MY2013-2017 PowerNet" for this generation, "2019" for the Ram DT module. | S | [Cummins Forum procedures thread via search summary](https://www.cumminsforum.com/threads/alfa-obd-procedures.2537926/), [ecodieselram thread](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Group names seen | VehConfig 1 to 8, ECUConfig 3, 4, 14 and 18, CBC Features, CBC Config I/O, CBC Config I/O Usage, 2014 CBC Config I/O and Features, CustSetMenu 1 and 2, Cust.Prog.Features, LIN and Misc, Doors, Cabin Net, P/T Chassis Net, Audio/Telemat Net, Seats A and B, Memory, Wireless AP. | C | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2), [5thGenRams CBC post](https://5thgenrams.com/community/goto/post?id=602568), [HDRams thread](https://hdrams.com/forum/threads/alfaobd.640/page-27), [pacifica-obd fca-modules.md section 4.3](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Field model (Pacifica) | Each field is {config DID, bit offset, bit size, name, group, enumerated values}. 901 fields in 49 groups over 51 config DIDs. Examples: VehConfig 1 is DID 0x0122, VehConfig 2 is 0x0123, VehConfig 3 is 0x0124, VehConfig 4 is 0x0125, VehConfig 5 is 0x0126, VehConfig 6 is 0x0127, VehConfig 8 is 0x0128, VehConfig 7 is 0x0145, Cabin Net is 0xF010, P/T Chassis Net is 0xF011. | S, and I for the WD | [pacifica-obd fca-modules.md section 4.3](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Write service | UDS 0x2E on the same DID the field reads from (0x22). | S (Pacifica), I for the WD | [pacifica-obd fca-modules.md section 6.1](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Field offsets for the WD BCM | Not public. The AlfaOBD catalogue is inside the closed application. The Pacifica table cannot be reused: the same label can sit at a different bit on another BCM generation. | S | [pacifica-obd pacifica-data.md](https://github.com/yorch/pacifica-obd/blob/main/docs/pacifica-data.md), [Ram forum: the same BCM pin does different things on different vehicles](https://www.ram-trx.com/threads/alfaobd-tips-and-tricks.15232/page-5) |
| Backup | AlfaOBD does not make a restorable backup; users save the "Read System ID" and "Read System Status" output and the Body_Chrysler_Info log. JScan snapshots settings on first connection and keeps a trace of changes for restore. | C | [HDRams thread](https://hdrams.com/forum/threads/alfaobd.640/page-27), [Offroad Passport WK2 guide](https://offroadpassport.com/forums/topic/5690-how-to-calibrate-speedometer-change-tire-size-on-2021-jeep-grand-cherokee-wk2-using-alfaobd/), [JScan modifying your vehicle](https://jscan-docs.readthedocs.io/en/latest/general/modifications.html), [JScan user manual](https://jscan-docs.readthedocs.io/en/latest/general/user_manual.html) |
| Dealer reflash overwrites changes | A WiTech reflash can revert BCM settings; they must be reapplied. | S | [ecodieselram thread](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |

Consequence for decision 5a: the typed map of the Durango BCM cannot be written from public data. It has to be built from the vehicle: read the config DIDs raw, change one setting at a time with a trusted tool or by reading a before and after pair, and diff the blocks. That is the same method the Ford as-built work replaces with a spreadsheet, and the FCA counterpart does not exist publicly.

## 3. Proxi configuration and proxi alignment

| Fact | Detail | Conf | Sources |
|---|---|---|---|
| Meaning | PROXI is FCA's term for a vehicle configuration held in the BCM as the master copy and distributed to other modules. Proxi alignment is the routine that copies it to them. After a module swap or a configuration mismatch the cluster may flash its odometer and features misbehave. | C | [JScan PROXI documentation](https://jscan-docs.readthedocs.io/en/latest/index.html), [Abrites proxi alignment article](https://abrites.com/news/proxi-alignment-for-fca-vehicles-by-abrites), [FCA PROXI Tool guide](https://fcaproxitool.com/proxi-alignment.html), [go-parts U2101 guide](https://www.go-parts.com/garage/obd-u2101-chrysler-200-2015-2017) |
| Where JScan documents it | Cherokee KL, Renegade BU, Compass MP, Chrysler 200 UF and Dodge Dart PF only. Its Grand Cherokee WK2 page has no PROXI content. | S | [JScan documentation index](https://jscan-docs.readthedocs.io/en/latest/index.html), [JScan Jeep page](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |
| Where AlfaOBD does it | An AlfaOBD announcement quoted on the Ram forum says that since April 2016 it performs proxy alignments, adds sales codes and enables dealer-level options, and that any sales code added or setting changed in the BCM configuration menu should be followed by an immediate alignment. Another forum member says AlfaOBD cannot change the sales code at all and only WiTech can. These conflict. | S each, conflicting | [Ram forum AlfaOBD thread via search summary](https://www.ramforum.com/threads/alfaobd.123982/post-1968883), [ecodieselram thread](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/) |
| Does a 2016 WD use PROXI | Unresolved. The WD BCM is of the older Powernet generation whose configuration is the VehConfig and CBC groups above; "proxy" and "sales code" appear in AlfaOBD for 2013 to 2017 BCMs; the Chrysler 200, Cherokee and Dart that JScan lists are CUSW cars. | I | sources above |
| Data format (Pacifica) | The proxi blob has a CRC-16 stored as 5 ASCII digits at a fixed offset; CRC-16/CCITT Kermit (reflected polynomial 0x8408) reproduces it. | S (Pacifica) | [pacifica-obd fca-modules.md section 6.2](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Risk if a write goes wrong | DTC U2101 "Control Module Configuration Incompatible" and a flashing odometer; an alignment or restoring the saved configuration clears it. | C | [pacifica-obd chrysler-sgw.md](https://github.com/yorch/pacifica-obd/blob/main/docs/chrysler-sgw.md), [go-parts U2101 guide](https://www.go-parts.com/garage/obd-u2101-chrysler-200-2015-2017), [JScan PROXI documentation](https://jscan-docs.readthedocs.io/en/latest/index.html) |
| Alignment order in JScan (Cherokee KL) | Run it for modules needing no cable, then with the grey cable, then with the blue cable, then cycle the ignition and refresh. Do not drop the adapter mid-write. The cables are bus adapters for a second CAN and do not bypass anything. | S | [JScan documentation index and PROXI page via fetch](https://jscan-docs.readthedocs.io/en/latest/index.html) |

## 4. Services the tool needs, and how they behave

| Operation | Service | Notes | Conf | Sources |
|---|---|---|---|---|
| Open an extended session | 0x10 0x03 | Probing with it is how module discovery works. | S (Pacifica) | [pacifica-obd enhanced-diagnostics.md](https://github.com/yorch/pacifica-obd/blob/main/docs/enhanced-diagnostics.md) |
| Read identification | 0x22 F190 and so on | Reads work in the default session on the Pacifica. | S | [pacifica-obd fca-modules.md section 8](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Read config block | 0x22 with a config DID (Pacifica: 0x0122 and others) | See section 2. | S | [pacifica-obd fca-modules.md section 4.3](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Write config field | 0x2E DID data | Needs the module's security level to be unlocked if the module requires it. | S | [pacifica-obd fca-modules.md section 6.1](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Actuator test | 0x2F DID 03 value | 03 is short-term adjustment; not stored. JScan says activations do not survive a restart. | S, C for the not-stored part | [pacifica-obd fca-modules.md](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [JScan modifying your vehicle](https://jscan-docs.readthedocs.io/en/latest/general/modifications.html) |
| Routine | 0x31 01 routine-ID | Used for ABS initialization, learn procedures and similar; the routine IDs for the WD are not public. | S | [pacifica-obd fca-modules.md](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar Durango procedure list](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| Read DTCs | 0x19 02 with a status mask, per module (fallback 0x19 01 or 0x19 0A) | Status classes shown by JScan: stored, active, permanent, pending. Generic emissions DTCs also come from modes 03, 07 and 0A. A 2016 WD module may still use the older KWP 0x18; not confirmed. | S for 0x19 (Pacifica), C for the status classes | [pacifica-obd enhanced-diagnostics.md](https://github.com/yorch/pacifica-obd/blob/main/docs/enhanced-diagnostics.md), [JScan user manual](https://jscan-docs.readthedocs.io/en/latest/general/user_manual.html) |
| Clear DTCs | 0x14 FFFFFF per module, or mode 04 for emissions | Allowed without a bypass on pre-2018 cars; not allowed through an SGW. | S | [pacifica-obd chrysler-sgw.md](https://github.com/yorch/pacifica-obd/blob/main/docs/chrysler-sgw.md) |
| Keep session alive | 0x3E tester present | Standard UDS; no FCA-specific source found. | I | none |
| Module reset | 0x11 | No source found naming it on FCA. AlfaOBD and JScan rely on key cycling (section 6). | I | none |

## 5. SecurityAccess (0x27)

| Question | Answer | Conf | Sources |
|---|---|---|---|
| Which modules on a 2016 WD need it for writes? | Not established. AlfaOBD edits BCM configuration on 2014 to 2017 cars over a plain OBDLink MX+ with no bypass and no extra step users mention, so either the BCM does not gate those writes or the tool unlocks silently. AlfaOBD's key dispatcher has branches for BCM, IPC, RFH, ABS, ORC, ESM, radio, ICS, blind-spot, EPS and more, with named IPC entries for the WD Durango and Grand Cherokee. | S plus I | [pacifica-obd fca-seedkey-selector.md sections 2 and 3](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-seedkey-selector.md), [Durango SRT forum post](https://www.durangosrt.org/goto/post?id=9265) |
| How AlfaOBD chooses the algorithm | By module type, security level and a device ID or variant ID read from the module (DIDs 0xF100, 0xF110, 0xF154, 0xF1A5). No VIN or per-vehicle secret is an input. Levels seen: 1, 3, 5, 7, 9, 61 and 65. Seed lengths vary by module family (4-byte and 8-byte shapes appear). | S (recovered from a decompile) | [pacifica-obd fca-seedkey-selector.md](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-seedkey-selector.md) |
| Are the algorithms publicly documented in open source? | Partly. `yorch/pacifica-obd` (MIT) ships a generated Python module with algorithms for 2017+ Pacifica "PowerNet" modules (IPC, ABS, ORC, ESM, ICS, OCM, blind-spot, ANC, CVPM, some refusals) and a selector. It has no BCM entry and targets the 2021 Pacifica. | S | [pacifica-obd fca-keys.md](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-keys.md) |
| Provenance and licence of that open-source module | Its own documents say the algorithms were mechanically translated from the author's licensed copy of a commercial FCA diagnostic application, decompiled, and that the repository is MIT. Copyright and licence terms of the source application are a risk for any project that vendors it. The 374-algorithm repositories an earlier document pointed to (`grantUser/seedkey-fca-stellantis`, `grantUser/fca-ecu-diagnostics`, `grantUser/obd2-pids`) return 404 today. | S, C for the 404 | [pacifica-obd fca-keys.md provenance note](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-keys.md), [GitHub API, grantUser/seedkey-fca-stellantis](https://api.github.com/repos/grantUser/seedkey-fca-stellantis) |
| Other open-source seed-key work | `ludwig-v/psa-seedkey-algorithm` (GPL-3.0) covers Peugeot, Citroen, DS and Opel only. CaringCaribou has UDS seed fuzzing helpers and no FCA algorithms. | C | [psa-seedkey-algorithm](https://github.com/ludwig-v/psa-seedkey-algorithm), [CaringCaribou UDS fuzz doc](https://www.github.com/CaringCaribou/caringcaribou/blob/master/documentation/uds_fuzz.md) |
| PIN-based unlocks | RFH key programming and erasing for 2014 to 2017 needs the vehicle PIN (a SKIM or key PIN that has no seed-key algorithm behind it). A PIN was used for RF hub resets on older Rams and later dropped. | C | [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/), [HDRams thread](https://hdrams.com/forum/threads/alfaobd.640/page-27) |
| Method for decision 1c (access work) | Not reproduced here. A conservative route is to read the seed, record module identification, and derive the function from the user's own modules and legitimately obtained documentation. Do not vendor the generated module without a licence decision. | I | none |

## 6. Resets and follow-up after a change

| Change | Follow-up reported | Conf | Sources |
|---|---|---|---|
| Lighting and DRL fields in CBC groups | Key off for about 30 seconds. | S | [ram-trx thread](https://www.ram-trx.com/threads/alfaobd-tips-and-tricks.15232/page-5) |
| Tire size (JScan) | Engine off, ignition on while writing; afterwards disconnect and wait a few minutes; no ECU reset. If errors: clear codes, correct the size, restart; if they persist run "ABS Static Init". | S | [JScan tire size page](https://jscan-docs.readthedocs.io/en/latest/general/tiresize.html) |
| Tire size (AlfaOBD, WK2 2020-21) | Back up the Body Computer log, write the circumference, then in the ABS module run ABS Initialization, Static ECU Initialization, Longitudinal acceleration sensor calibration and Clearing Rolls information, read and clear all faults, switch the vehicle fully off 30 seconds, restart. | S | [Offroad Passport WK2 guide](https://offroadpassport.com/forums/topic/5690-how-to-calibrate-speedometer-change-tire-size-on-2021-jeep-grand-cherokee-wk2-using-alfaobd/) |
| Tire size on Ram | ABS light and check-engine light cleared by ABS initialization; large sizes can disable park assist. | S | [Ram forum AlfaOBD thread page 454 via search summary](https://www.ramforum.com/threads/alfaobd.123982/page-454), [5thGenRams post via search summary](https://5thgenrams.com/community/goto/post?id=488754) |
| Passive entry fields | Disconnect the battery for 15 to 30 minutes so the RF hub re-reads the BCM configuration. | S | [5thGenRams passive entry post](https://5thgenrams.com/community/threads/adding-passive-entry-how-to.22274/post-646632) |
| Radio and cluster features | Up to 24 hours for the radio to pick up a change, or a fuse pull. | S | [JScan Jeep page](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |
| Any configuration write | Check the cluster for new warnings and compare speed against GPS after a full power cycle. | S | [Offroad Passport WK2 guide](https://offroadpassport.com/forums/topic/5690-how-to-calibrate-speedometer-change-tire-size-on-2021-jeep-grand-cherokee-wk2-using-alfaobd/) |

## 7. Procedures listed for the Durango WD by Appcar

These are the module-level service procedures Appcar names for the WD (2014 to 2022). The routine IDs are not public. Source for all rows: [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/), single-source.

| Module | Procedure |
|---|---|
| ABS | Initialize; Bleed Brakes |
| ACC | Auto Alignment; Auto Alignment (VIN Reset) |
| DTCM | Reset Adaptives |
| ELSD | Quicklearn; System Test |
| EPS | Clear Steering Pull Compensation |
| FFCM | VIN Reset |
| HVAC | Actuator Calibration |
| IPC | Self Test; Seat Belt Minder Enable and Disable |
| MSM | Seat Calibration |
| ORC | Initialize |
| PCM | Learn ETC (throttle and pedal); Cam Crank Relearn |
| RFH | Door Handle Verification Test; Locate Learned Keys; Immobilizer Antenna Test; Clear TPM Sensor Rolls Test Results; Rolls Test; Program and Erase Ignition FOBIKs (2014 to 2017, PIN required) |
| TCM (no module named) | ZF 8HP Quick Learn |
| Not assigned a module | TPMS sensor ID; Auto Headlamp On/Off Thresholds; Combined Rear Lights EU/US Conversion; Front Fog Lamps Dropout; Rear Fog Lights Configuration; Mirrors Configuration; Tire Size - Tire Circumference; Headlamps Configuration |
