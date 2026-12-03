# Durango logging and diagnostics PIDs (2016 WD, 3.6L Pentastar, 8-speed automatic)

Desk research, 2026-10-28. Nothing here was read from the vehicle. Scope per `docs/decisions.md` item 1a: the 3.6L Pentastar V6. Hemi-only items (the multi-displacement system and anything tied to a V8) are left out.

Confidence column: C = confirmed by two or more independent sources, S = single-source, I = inferred. For enhanced PIDs the only public source is the OBDb community signalset, so most rows are S; where another vehicle's signalset in the same OBDb family uses the same ID with the same layout it is counted as a second source only if noted.

## 1. Powertrain identification

| Fact | Conf | Sources |
|---|---|---|
| The 2016 Durango 3.6L uses the 845RE eight-speed, which is Chrysler's name for the ZF 8HP45-based automatic; the 5.7L Hemi uses the 8HP70. | S (parts catalogs and forum posts, no factory document) | [AutoParts 2016 Durango transmission listing (search summary)](https://autoparts.com/c/automatic-transmission-assembly/v/dodge-durango-2016/8556_40_303), [Ram forum 845RE vs 850RE vs 8HP70 thread (search summary)](https://www.ramforum.com/threads/transmissions-845re-vs-850re-vs-8hp70-vs-8hp75.195089/post-2913892), [Go-Parts 845RE note (search summary)](https://www.go-parts.com/garage/transmission-assembly-dodge-charger-2016-2017) |
| The Durango's transmission is a ZF 8HP family unit (Appcar lists "ZF 8HP Quick Learn" for the Durango). | C | [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/), [OBDb Durango generations: eight-speed from 2014](https://github.com/OBDb/Dodge-Durango/blob/main/generations.yaml) |
| The 2016 3.6L is the updated Pentastar: two-stage variable valve lift on the intake side, revised valve timing, cooled EGR, 11.3:1 compression. Output 295 hp and 260 lb-ft is the most cited figure. | S (Wikipedia, with trim figures disagreeing) | [Wikipedia Pentastar engine](https://en.wikipedia.org/wiki/Pentastar_engine) |
| Two knock sensors and two cylinder banks (a V6), so fuel trims exist for banks 1 and 2. | I | [OBDb Durango knock sensors 1 and 2](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json) |
| Addresses: PCM 0x7E0 / 0x7E8, TCM 0x7E1 / 0x7E9 on CAN-C. | C | [OBDb Durango](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json), [opendbc fingerprints](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py) |

## 2. Standard mode 01 PIDs

Request 0x7DF (functional) or 0x7E0 (PCM) with service 01 and the PID; the PCM replies from 0x7E8. Send 0100, 0120, 0140, 0160, 0180, 01A0 and 01C0 first: each returns a four-byte bitmap of the PIDs the module supports, and that bitmap decides which rows below are real on this car. No source states which of these the 3.6L Durango supports. All source URLs for this section: [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs) and [OBDb SAEJ1979](https://github.com/OBDb/SAEJ1979). A, B, C, D are the data bytes after the PID echo.

| PID | Name | Bytes | Formula | Unit | Conf |
|---|---|---|---|---|---|
| 0x04 | Calculated engine load | 1 | 100/255 x A | % | C |
| 0x05 | Coolant temperature | 1 | A - 40 | degrees C | C |
| 0x06 | Short-term fuel trim, bank 1 | 1 | 100/128 x A - 100 | % | C |
| 0x07 | Long-term fuel trim, bank 1 | 1 | same as 0x06 | % | C |
| 0x08 | Short-term fuel trim, bank 2 | 1 | same as 0x06 | % | C |
| 0x09 | Long-term fuel trim, bank 2 | 1 | same as 0x06 | % | C |
| 0x0B | Intake manifold absolute pressure | 1 | A | kPa | C |
| 0x0C | Engine speed | 2 | (256A + B) / 4 | rpm | C |
| 0x0D | Vehicle speed | 1 | A | km/h | C |
| 0x0E | Timing advance | 1 | A/2 - 64 | degrees before TDC | C |
| 0x0F | Intake air temperature | 1 | A - 40 | degrees C | C |
| 0x10 | MAF air flow | 2 | (256A + B) / 100 | g/s | C |
| 0x11 | Throttle position | 1 | 100/255 x A | % | C |
| 0x33 | Barometric pressure | 1 | A | kPa | C |
| 0x42 | Control module voltage (battery) | 2 | (256A + B) / 1000 | V | C |
| 0x43 | Absolute load value | 2 | 100/255 x (256A + B) | % | C |
| 0x44 | Commanded air-fuel equivalence ratio | 2 | 2/65536 x (256A + B) | ratio | C |
| 0x46 | Ambient air temperature | 1 | A - 40 | degrees C | C |
| 0x5C | Engine oil temperature | 1 | A - 40 | degrees C | C for the formula; support on this car unknown |
| 0x5E | Engine fuel rate | 2 | (256A + B) / 20 | L/h | C for the formula; support unknown |
| 0xA4 | Transmission actual gear | 4 | (256C + D) / 1000 | ratio | C for the formula; support unknown |

Battery has a second reading that needs no module: the adapter's own ATRV (voltage at the OBD connector), calibrated with STVCAL ([OBDLink FRPM](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf)). The two disagree by the wiring drop and are both worth logging.

## 3. FCA enhanced PIDs (OBDb Durango signalset)

How to read the table. Source for every row: [OBDb Dodge-Durango default.json](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json). The signalset covers the whole WD run (2011 to 2023) and every engine, so a row can belong to a different engine or transmission generation than a 2016 3.6L.

| OBDb field | Meaning here |
|---|---|
| Service and ID | 0x21 takes a one-byte local ID (request 21 xx, reply 61 xx); 0x22 takes a two-byte DID (request 22 xxxx, reply 62 xxxx). Both go to the same module address. |
| bix and len | Start bit and width in the reply payload. The reference point for bix (start of data after the echoed ID or start of the whole message) is not stated; it must be settled from a capture. |
| Scaling | value = raw x mul / div + add, with the defaults mul 1, div 1, add 0. Signed when marked. Checked against two oil-temperature entries: raw x 9 / 5 - 83 in Fahrenheit and raw - 64 in Celsius describe the same sensor with a 64-degree Celsius offset. |
| dbg | The OBDb authors mark the layout as still under debug. Treat as unverified. |
| dbgfilter | Model-year ranges and years for which the entry is in debug. Entries with a range ending at 2016 or starting before it include 2016 in debug, so OBDb's own test data has not confirmed them for MY2016. This reading of the field is inferred from the schema (the schema only says the field is a model-year filter for debugging). |
| fc | Flow control must be enabled (multi-frame reply). |

### 3.1 Requested items

| Item | Module (request / response) | Service and ID | Length and layout | Scaling | Status in OBDb | Conf |
|---|---|---|---|---|---|---|
| Engine oil temperature | PCM (0x7E0 / 0x7E8) | 21 2D | bix 56, len 8 | F = raw x 9/5 - 83 | no dbg flag; debug for 2016 and earlier, 2019 to 2021, 2025 and later | S |
| Engine oil temperature (alternate) | PCM | 21 D2 | bix 56, len 8 | C = raw - 64 | debug for 2017 and earlier, 2019 to 2021, 2025 and later | S |
| Engine oil pressure | PCM | 22 022A | len 8 | psi = raw x 29 / 50 | debug for 2016 and earlier, 2019 to 2021, 2025 and later | S |
| Transmission fluid temperature | TCM (0x7E1 / 0x7E9) | 22 08DF | len 8 | C = raw - 40 | dbg | S |
| Transmission fluid temperature | TCM | 22 5043 | len 8 | C = raw - 40 | debug for 2016 and earlier, 2019 to 2021, 2025 and later | S |
| Transmission fluid temperature | TCM | 22 04FE | len 8 | F = raw x 1.8 - 40 | debug for 2016 and earlier, 2019 to 2020, 2027 and later | S |
| Transmission fluid temperature | TCM | 21 18 | len 16 | F = raw / 64 - 40; fc | dbg | S |
| Transmission fluid temperature | TCM | 21 5C | bix 32, len 8 | C = raw - 50; fc | dbg | S |
| Transmission fluid temperature | TCM | 21 30 | bix 88, len 8 | C = raw - 50 | dbg | S |
| Transmission fluid temperature | TCM | 21 72 | bix 32, len 16 | F = raw / 64 | dbg | S |
| Transmission temperature | TCM | 21 0A | bix 128, len 8 | F = raw x 9/5 - 58 | dbg | S |
| Transmission sump temperature | TCM | 21 3A | bix 72, len 16 | F = raw / 64 | dbg | S |
| Transmission fluid temperature | PCM | 21 18 | len 16 | F = raw / 64 | dbg | S |
| Transmission fluid temperature | PCM | 22 B010 | len 16 | F = raw / 64 | dbg | S |
| Transmission sump temperature | PCM | 21 3A | bix 80, len 8 | F = raw x 4 | dbg | S |
| Torque converter temperature | PCM | 21 3A | bix 96, len 16 | F = raw x 9/320 + 32 | dbg | S |
| Current gear | TCM | 22 5503 | bix 4, len 4, enumerated | 0 neutral, 1 to 10 gears, 11 reverse, 13 park | debug for 2016 and earlier, 2019 to 2020, 2027 and later; fc | S |
| Target gear | TCM | 22 5504 | bix 4, len 4, enumerated | same map as 22 5503 | same as above; fc | S |
| Current gear (alternate) | TCM | 22 3C22 | len 8 | gear = raw / 10 | dbg | S |
| Torque converter slip | PCM | 22 B028 | len 16, signed | rpm, raw as is | dbg | S |
| Torque converter lock status | PCM | 22 B09B | len 8 | scalar, no map | dbg | S |
| Transmission output shaft speed | PCM | 21 CA | bix 64, len 16 | rpm = raw / 8 | debug for 2016 and earlier, 2019 to 2021, 2025 and later | S |
| Knock sensor 1 | PCM | 22 01A9 | len 16 | V = raw / 13107 | debug for 2016 and earlier, 2019 to 2021, 2025 and later | S |
| Knock sensor 2 | PCM | 22 01AA | len 16 | V = raw / 13107 | same | S |
| Short-term knock retard | PCM | 22 01AE | len 16 | degrees = raw / 2 | dbg | S |
| Battery temperature | PCM | 21 23 | bix 48, len 16 | F = raw / 64 | dbg | S |
| Battery voltage | PCM | mode 01 0x42 (section 2) or the adapter's ATRV | 2 bytes | (256A + B) / 1000 V | standard | C |
| Short-term and long-term fuel trims | PCM | mode 01 0x06 to 0x09 (section 2) | 1 byte each | 100/128 x A - 100 | standard | C |
| Multi-displacement state | not applicable | OBDb has 22 0ECA for the Hemi; excluded from this map | | | | |

Observations that bear on the tool:

| Observation | Conf | Source |
|---|---|---|
| Several ID variants exist for the same quantity (eleven transmission temperature layouts), which shows the signalset merges contributions from different transmission controller generations. The 2016 8HP45 will answer some and reject others, so the profile must record which ones respond with a plausible value. | I | [OBDb Durango default.json](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json) |
| Gear enumeration runs to ten gears and park/reverse codes 13 and 11; an 8-speed uses 1 to 8. | S | [OBDb Durango default.json](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json) |
| Torque converter slip is exposed by the PCM in this signalset as a raw signed rpm; the sign convention is not stated. | S | [OBDb Durango default.json](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json) |
| ZF 8HP adaptation values (as opposed to live values) were not found in any public source. | S | none |

### 3.2 Other entries the signalset has for the PCM and TCM

| Quantity | Service and ID | Layout | Scaling | Status | Source |
|---|---|---|---|---|---|
| Intake manifold pressure | 22 0174 | len 16 | kPa = raw / 5 | debug-ranged | [OBDb Durango](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json) |
| Intake manifold air temperature | 22 01FF | bix 8, len 8 | C = raw - 64 | debug-ranged | same |
| Barometric pressure | 22 0109 | len 16 | kPa = raw / 5 | debug-ranged | same |
| Ambient temperature | 22 0127 | len 8 | F = raw x 9/5 - 83 | debug-ranged | same |
| Catalyst modeled temperature | 22 012B | len 16 | C = raw | debug-ranged | same |
| Variable valve timing oil pressure | 22 069E | len 8 | kPa = raw x 4 | debug-ranged | same |
| Variable valve timing oil temperature | 22 069F | len 8 | C = raw - 64 | debug-ranged | same |
| Intake cam 1 to crank offset | 22 06C2 | len 16, signed | degrees = raw / 10 | debug-ranged | same |
| Exhaust cam 1 to crank offset | 22 061B | len 16, signed | degrees = raw / 10 | dbg | same |
| Brake booster pressure | 22 0944 | len 16, signed | kPa = raw / 100 | debug-ranged | same |
| Fuel level | 22 0227 (len 8, % = raw x 100 / 255) and 21 A8 (bix 96, len 16, % = raw / 256) | | | debug-ranged and dbg | same |
| Wheel speeds, four corners | 22 1737 to 173A | len 16 | km/h = raw / 64 | debug-ranged | same |
| Radiator fan speed | 21 B3 | bix 80, len 8 | rpm = raw x 520 | debug-ranged | same |
| A/C high-side pressure | 22 0329 (len 8, kPa = raw x 14) and 21 A7 (bix 48, len 16, psi = raw / 55) | | | debug-ranged and dbg | same |
| Injector pulse width, cylinders 1 to 4 only | 22 0234 to 0237 | len 32 | ms = raw / 1000 | debug-ranged | same |
| Transmission line pressure and duty | 21 17 | duty len 16, psi at bix 16 len 8 | duty % = raw / 655 | dbg | same |
| Transmission main cylinder pressure | 22 5034 (TCM) | len 16 | bar = raw / 10 - 40 | debug-ranged | same |
| Tire pressure and temperature, four wheels | 22 A0F1 to A0F4 (RFH 0x740 / 0x4C0) | pressure len 8; temperature bix 8 len 8 | psi = raw x 0.398; C = raw - 50 | debug for 2016 and earlier, 2019 to 2020, 2027 and later; fc | same |
| Tire pressure altitude-compensated and validity flags | 22 A0A1, 22 A0A5 (RFH) | four bytes, then four flag bits | psi = raw | same | same |
| High beam state, rear wiper state | 22 032D (SCCM 0x763 / 0x4E3) | bix 3 and bix 4 (len 4), bix 12 (len 4) | enumerated | same; fc | same |

The signalset keeps injector entries for four cylinders only, so a 3.6L's six injectors are incomplete there.

## 4. How the signalset is maintained

| Fact | Conf | Source |
|---|---|---|
| The Durango set is updated by automated pushes several times a day (last commit 2026-10-28), so its content will change. Pin a commit when importing. | S | [OBDb Dodge-Durango commits](https://github.com/OBDb/Dodge-Durango/commits/main) |
| License CC-BY-SA-4.0: share-alike applies to a derived data set. Copying rows into the repository would likely carry the share-alike obligation; a map built from the user's own vehicle captures would not (a reading, not legal advice). | S (licence text) | [OBDb Dodge-Durango LICENSE](https://github.com/OBDb/Dodge-Durango/blob/main/LICENSE) |
| The schema supports a test harness: each command can be paired with a recorded response and an expected decoded value. | S | [OBDb .schemas](https://github.com/OBDb/.schemas) |

## 5. What a read from the vehicle must settle

| Item | How |
|---|---|
| Which mode 01 PIDs the car supports (0x5C and 0xA4 in particular) | the 0x00, 0x20, 0x40 and later bitmap PIDs |
| Which of the eleven transmission temperature layouts and the oil temperature layouts this 2016 answers, and the bix reference point | request each ID, record the raw reply, compare against the scan tool's reading at the same moment |
| Whether OBDb's debug-flagged entries are right for MY2016 | the same comparison against a scan tool or the cluster |
| Torque converter slip sign and units | log with the vehicle moving against engine and output-shaft speed |
