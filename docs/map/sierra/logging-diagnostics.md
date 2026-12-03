# 2021 GMC Sierra 1500 (LM2): live data and diagnostics map

Desk research, 2026-10-28. Nothing here was read from the truck. Monitoring only: decision 2 excludes defeating emissions equipment, and nothing in this file writes to a module. Confidence codes: 2+ two or more independent sources; 1 single source; inf inferred. "summary" means a fetch tool summarised the page.

## 1. Evidence classes and the central gap

| Class | Meaning | Applies to the 2021 LM2? |
|---|---|---|
| A | A 2021 capture in the OBDb signalset repos, seen answering on 0x7E0 or 0x7E2 | Partly. The 2021 captures in both repos include fuel trims and spark advance (the Silverado one also oxygen sensors), so they come from gasoline trucks. They prove the addressing and the DID format on the T1 platform, not that the LM2 answers the same DID. |
| B | A 2022 capture using 29-bit header DA11 (ECM), DA18 (TCM), DA28 (brakes), DA40 (body) | No. 2022 is Global B. The DIDs are the best available hint for diesel data, and the addressing differs. |
| C | Standard SAE J1979 mode 01 PID, scaling from the OBDb SAEJ1979 signalset | Yes in format. Whether the LM2 supports each PID is told by its own support bitmaps. |
| D | Inferred | Reason stated |

Sources for the classes: OBDb signalsets [Chevrolet-Silverado-1500](https://github.com/OBDb/Chevrolet-Silverado-1500) and [GMC-Sierra-1500](https://github.com/OBDb/GMC-Sierra-1500) (2021 command lists read from the repository trees and `command_support.yaml`), and [OBDb/SAEJ1979](https://github.com/OBDb/SAEJ1979). The OBDb data is CC-BY-SA-4.0 (see prior-art.md).

The gap the design depends on: no public source gives a mode 22 DID for the soot load, regeneration, DEF or NOx data of a 2021 LM2 on 0x7E0. The diesel DIDs below that are mode 22 come from 2022 Global B captures. The standard J1979 PIDs in section 3 are the dependable route for the first version, and the mode 22 DIDs in section 4 have to be probed on the truck.

Scaling notation: value = raw x mul / div + add, raw taken as an unsigned big-endian number of the stated width unless marked signed. `bix` is the bit offset of the field from the start of the data bytes (after the PID or DID echo), as OBDb defines it.

## 2. How the tool reads these

| Item | Value | Conf | Source |
|---|---|---|---|
| J1979 request | `01 <pid>` to 0x7DF functional or to 0x7E0 physical; reply `41 <pid> <data>` from 0x7E8 | 2+ | OBDb captures; [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs) |
| Support bitmaps | PIDs 0x00, 0x20, 0x40, 0x60, 0x80, 0xA0, 0xC0 return 32-bit masks of supported PIDs in the next block | 2+ | Wikipedia OBD-II PIDs |
| GM mode 22 request | `22 <hi> <lo>` to 0x7E0 (ECM) or 0x7E2 (TCM); reply `62 <hi> <lo> <data>` from 0x7E8 or 0x7EA | 2+ | 2021 captures `7E2.7EA.221940`, `7E0.7E8.22000D` in both OBDb repos |
| J1979 PIDs through mode 22 | The ECM also answers `22 00 <pid>` for several J1979 PIDs: a 2021 capture has `220042` returning module voltage with the same scaling as PID 0x42 (raw / 1000 volts). The 2022 diesel signalset reads `220078` with the J1979 0x78 exhaust gas temperature layout. | 1 | OBDb Silverado 2021 `7E0.7E8.220042`; signalset `DA11 220078` |
| Frames longer than 8 bytes | Need ISO-TP flow control. The OBDb capture file names carry `fc=1` on multi-frame replies, such as `2220E3` and `22328A`. | 1 | OBDb 2021 command list |
| Adapter | OBDLink MX+ or MX WiFi on `STP 33` (HS CAN, 11-bit, 500 kbit/s), `ATSH` per module, `STCFCPA` for the module response ID. Exact strings are in [network.md](network.md) section 6. | 2+ | network.md |

## 3. Standard mode 01 PIDs relevant to the LM2

Header 0x7E0 (or 0x7DF). Scaling from the OBDb SAEJ1979 signalset (class C). Which of these the LM2 supports is open question Q15.

| PID | Quantity | Field layout and scaling | Conf |
|---|---|---|---|
| 0x04 | Calculated engine load | 8-bit, raw x 100 / 255 percent | 2+ |
| 0x05 | Coolant temperature | 8-bit, raw - 40 C | 2+ |
| 0x0B | Intake manifold absolute pressure | 8-bit, kPa | 1 |
| 0x0C | Engine speed | 16-bit, raw / 4 rpm | 2+ |
| 0x0D | Vehicle speed | 8-bit, km/h | 2+ |
| 0x0F | Intake air temperature | 8-bit, raw - 40 C | 2+ |
| 0x10 | Mass air flow | 16-bit, raw / 100 g/s | 2+ |
| 0x23 | Fuel rail pressure (gauge) | 16-bit, raw x 10 kPa | 1 |
| 0x59 | Fuel rail pressure (absolute) | 16-bit, raw x 10 kPa | 1 |
| 0x33 | Barometric pressure | 8-bit, kPa | 2+ |
| 0x42 | Control module voltage (battery) | 16-bit, raw / 1000 volts | 2+ |
| 0x49 | Accelerator pedal position D | 8-bit, raw x 100 / 255 percent | 2+ |
| 0x5C | Engine oil temperature | 8-bit, raw - 40 C | 2+ |
| 0x5D | Fuel injection timing | 16-bit, raw / 128 - 210 degrees (Wikipedia); OBDb writes the same offset as -38665 before the divide | 2+ |
| 0x5E | Engine fuel rate | 16-bit, raw / 20 L/h | 2+ |
| 0x61 / 0x62 / 0x63 | Driver demand torque, actual torque (percent), reference torque | 8-bit raw - 125 percent; 8-bit raw - 125 percent; 16-bit N m | 2+ |
| 0x65 | Glow plug lamp, recommended gear, neutral and PTO status | bit field: glow plug lamp status at bix 12; supported flags bix 3 to 7 | 1 |
| 0x70 | Boost pressure control | supported flags bix 2 to 7; commanded boost A bix 8, 16-bit raw / 32 kPa; boost sensor A bix 24, 16-bit raw / 32 kPa; B values at bix 40 and 56; control status bix 76 and 78, 2 bits | 1 |
| 0x71 | Variable geometry turbo | commanded A position bix 8, 8-bit raw x 100 / 255 percent; actual A bix 16; B at bix 24 and 32 | 1 |
| 0x78 | Exhaust gas temperature bank 1 | supported flags bix 4 to 7 (sensor 4 to 1); sensor 1 bix 8, sensor 2 bix 24, sensor 3 bix 40, sensor 4 bix 56; each 16-bit, raw / 10 - 40 C | 1 |
| 0x79 | Exhaust gas temperature bank 2 | same layout as 0x78 | 1 |
| 0x7A | Particulate filter bank 1 pressures | delta pressure bix 8 (signed 16-bit, raw / 100 kPa); inlet pressure bix 24 (raw / 100 kPa); outlet pressure bix 40 | 1 |
| 0x7C | Particulate filter temperatures | bank 1 inlet bix 8, bank 1 outlet bix 24, bank 2 inlet bix 40, bank 2 outlet bix 56; each 16-bit raw / 10 - 40 C | 1 |
| 0x83 | NOx sensor concentrations | sensors 11, 12, 21, 22 at bix 8, 24, 40, 56; 16-bit; OBDb gives no unit scale, the unit is not confirmed | 1 |
| 0x85 | NOx reagent system | average reagent consumption bix 8 (16-bit raw / 200 L/h); demanded consumption bix 24; reagent tank level bix 40 (8-bit raw x 100 / 255 percent); NOx warning run time bix 48 (32-bit seconds) | 1 |
| 0x86 | Particulate matter sensor | bank 1 bix 8, bank 2 bix 24; 16-bit raw / 80; unit unconfirmed | 1 |
| 0x8B | Particulate filter regeneration | regen in progress bix 15; regen type bix 14; normalized trigger bix 16 (8-bit raw x 100 / 255 percent); average time between regens bix 24 (16-bit minutes); average distance bix 40 (16-bit km) | 1 |
| 0x9B | Diesel exhaust fluid | concentration bix 8 (8-bit raw / 4 percent); tank temperature bix 16 (raw - 40 C); tank level bix 24 (8-bit raw x 100 / 255 percent); type bits at the low nibble | 1 |
| 0xA1 | Corrected NOx | same layout as 0x83 | 1 |
| 0xA5 | Commanded DEF dosing | commanded dosing bix 8 (8-bit raw / 2 percent); DEF used this driving cycle bix 16 (16-bit raw / 2000 L) | 1 |

Evidence on the truck family: the 2021 Sierra capture lists these J1979 PIDs answering on 0x7E0 (a gasoline truck, so the diesel-only PIDs above are absent from it): 0x01, 0x03 to 0x0A, 0x0C to 0x0F, 0x10, 0x11, 0x1C, 0x1F, 0x21, 0x23, 0x2E to 0x33, 0x3C, 0x3D, 0x42 to 0x44, 0x46, 0x47, 0x49, 0x4A, 0x4C, 0x51, 0x5C to 0x5E, 0x61 to 0x63, 0x67 to 0x69, 0x6D, 0x70, 0x7F, 0x8E, 0x9D, 0x9E, 0xA2, 0xA6. The 2021 Silverado capture lists a similar set up to 0x65. Of the rows in the table above, 0x04, 0x05, 0x0C, 0x0D, 0x0F, 0x10, 0x23, 0x33, 0x42, 0x49, 0x5C to 0x5E, 0x61 to 0x63 and 0x70 appear in the Sierra list; 0x0B, 0x59 and the diesel PIDs do not. Conf 2+ for the format on the platform, none for the LM2. Source: [Silverado command_support.yaml](https://github.com/OBDb/Chevrolet-Silverado-1500/tree/main/tests/test_cases/2021), [Sierra commands](https://github.com/OBDb/GMC-Sierra-1500/tree/main/tests/test_cases/2021/commands).

## 4. Mode 22 data by system

Header is the module request ID. Class says which evidence stands behind the DID. Rows with class B are 2022 Global B captures and are candidates to probe on the 2021 LM2.

### 4.1 Particulate filter and regeneration

| DID | Header | Quantity | Length and scaling | Class | Conf | Source |
|---|---|---|---|---|---|---|
| 22 3375 | ECM | Regeneration status | 8-bit enumerated, values undocumented | B | 1 | OBDb Silverado signalset, DA11 |
| 22 303E | ECM | Regeneration reason | 8-bit enumerated, values undocumented | B | 1 | same |
| 22 3039 | ECM | Distance since last regeneration | 16-bit, km | B | 1 | same |
| 22 20F3 | ECM | Engine run time since last regeneration | 16-bit, raw x 8 / 60 minutes | B | 1 | same |
| 22 20F7 | ECM | Average distance between regenerations | 16-bit, km | B | 1 | same |
| 22 20F9 | ECM | Average regeneration duration | 16-bit, raw x 2040 / 65535 seconds | B | 1 | same |
| 22 304B | ECM | Number of completed regenerations | 16-bit count | B | 1 | same |
| 22 34D8 | ECM | Filter differential pressure | signed 16-bit, raw / 100 kPa | B | 1 | same |
| 22 34D9 | ECM | Filter corrected pressure | signed 16-bit, raw / 100 kPa | B | 1 | same |
| 22 3035 | ECM | Filter pressure sensor | 16-bit, raw x 100 / 65535 percent | B | 1 | same |
| 22 20F5 | ECM | Calculated flow resistance | 8-bit, raw / 100, unit kPa per (L/s) | B | 1 | same |
| 22 3635 | ECM | Particulate matter sensor soot accumulation | signed 16-bit, raw / 100 percent | B | 1 | same |
| 22 3372 | ECM | Particulate matter sensor temperature | 16-bit, raw / 10 C (OBDb scales it by 1000 / 10000) | B | 1 | same |

One OBDb row, 22 20F8 "average filter inlet temperature during regeneration", carries a unit of seconds and an offset of -40; the label and unit disagree, so the tool should not use it until a read settles it.

Soot load as a percent: the Banks iDash user thread reports the LM2 list lacks "DPF soot load percent", suggesting the differential pressure value is the unconverted data, and also lacks distance since last regeneration. One user reports the regeneration percent showing on the iDash "DMAX LM2" profile and then going blank after about a minute. Conf 1, owner reports on a 2022-2023 Tahoe and Yukon, not tested on a Sierra. Source: [Banks iDash parameters for the LM2](https://tahoeyukonforum.com/threads/banks-idash-parameters-for-the-lm2.136321/page-2) (summary). The J1979 0x8B PID in section 3 gives the regeneration flag and the normalized trigger, and is the first thing to try.

### 4.2 Exhaust gas temperature

| DID | Header | Quantity | Length and scaling | Class | Conf | Source |
|---|---|---|---|---|---|---|
| 22 303A | ECM | Exhaust gas temperature 1 (filter side naming in OBDb) | 16-bit, raw / 10 - 40 C | B | 1 | OBDb Silverado signalset, DA11 |
| 22 303B | ECM | Exhaust gas temperature 2 | same | B | 1 | same |
| 22 30A9 | ECM | Exhaust gas temperature 3 | same | B | 1 | same |
| 22 0078 | ECM | Exhaust gas temperature sensor 4, read through the J1979 layout at bix 56 | 16-bit, raw / 10 - 40 C | B | 1 | same |
| 22 30AB | ECM | Exhaust gas temperature 5 | same | B | 1 | same |

The Banks iDash thread says one catalyst temperature and EGT 1 to 3 are available on the LM2 SUVs and that an owner watches one catalyst temperature to judge regeneration. Conf 1 (same thread). J1979 PID 0x78 is the standard route.

### 4.3 DEF and SCR

| Item | Finding | Class | Conf | Source |
|---|---|---|---|---|
| DEF tank level | Read in GDS2 under Exhaust After-treatment Data for the LM2. The controller that owns the sensor is the reductant control module K115. GM bulletin 22-NA-150 says the level should read at least 35 percent before a sensor test and gives a GDS2 function named Reductant Fluid Tank Level Reset. | n/a | 2+ | GM bulletin 22-NA-150, August 2022 and October 2023 versions: [2022](https://static.nhtsa.gov/odi/tsbs/2022/MC-10217923-0001.pdf), [2023](https://static.nhtsa.gov/odi/tsbs/2023/MC-10244205-0001.pdf) (read as text) |
| DEF mode 22 DID | None found in any open source for K115 or the ECM. K115's request and response IDs are unknown for the 2021 truck (network.md Q3). | | | |
| DEF level, temperature and concentration via J1979 | PID 0x9B (section 3) | C | 1 | OBDb SAEJ1979 |
| Reagent use and dosing via J1979 | PIDs 0x85 and 0xA5 (section 3) | C | 1 | OBDb SAEJ1979 |
| Banks iDash | The thread does not mention DEF level, NOx or oil life as available. | | 1 | thread above |

### 4.4 NOx

No LM2 mode 22 DID for NOx was found. Use J1979 PIDs 0x83 and 0xA1 (section 3). The unit scale is not confirmed by the OBDb row; the SAE J1979 table was not obtained.

### 4.5 Boost, intake and fuel system

| DID | Header | Quantity | Length and scaling | Class | Conf | Source |
|---|---|---|---|---|---|---|
| 22 20E3 | ECM | Boost pressure, actual | 16-bit, raw / 100 kPa | A and B | 2+ for the DID existing on a 2021 turbo truck; engine not stated | OBDb Silverado signalset; 2021 command list (`7E0.7E8.2220E3`, flow control) and DA11 |
| 22 328A | ECM | Boost pressure, desired | 16-bit, raw / 100 kPa | A and B | same | same (`7E0.7E8.22328A`) |
| 22 30AD / 22 30AE | ECM | Charge air cooler temperature 1 and 2 | 8-bit, raw - 40 C | B | 1 | OBDb signalset, DA11 |
| 22 3218 | ECM | Fuel temperature | 8-bit, raw x 50 / 100 C as OBDb gives it, with no offset; this looks wrong for a temperature, verify before use | B | 1 | OBDb signalset |
| 22 36A7 | ECM | Air filter life remaining | 8-bit percent | A and B | 1 | OBDb signalset; 2021 command list |
| J1979 0x23 / 0x59 | ECM | Fuel rail pressure | 16-bit, raw x 10 kPa | C | 1 | section 3 |

Fuel rail pressure: the Banks iDash thread reports values from about 3,500 to 29,000 psi, around 5,000 at idle and up to 29,000 under load, on LM2 SUVs (conf 1, same thread). This confirms the quantity exists on the engine family and is consistent with J1979 0x23 in kPa; a unit check is needed on the truck. No mode 22 rail pressure DID was found.

### 4.6 Oil, battery and general engine

| DID | Header | Quantity | Length and scaling | Class | Conf | Source |
|---|---|---|---|---|---|---|
| 22 4DC0 | ECM | Engine oil life remaining | 8-bit, raw x 100 / 255 percent | B | 1 | OBDb Silverado signalset, DA11 (the DID is also in the 7E0 signalset; it is absent from the 2021 command list) |
| 22 119F | ECM | Remaining oil life (older layout) | 8-bit percent, no scale | signalset only | 1 | OBDb signalset |
| 22 115C | ECM | Engine oil pressure | 8-bit, raw x 3 / 5 - 21.6 psi; the Sierra signalset notes the 0.6 psi slope is not yet checked against a gauge | A (2021, both repos) | 2+ for existence; scaling 1 | OBDb 2021 captures `7E0.7E8.22115C`; Sierra signalset |
| 22 1470 | ECM | Engine oil pressure | 8-bit, raw x 4 kPa | A (listed in the signalset), B | 1 | OBDb signalset |
| 22 005C | ECM | Engine oil temperature (J1979 0x5C layout) | 8-bit, raw - 40 C | A and B | 2+ | OBDb 2021 command list (`7E0.7E8.22005C`) and 2022 DA11 |
| 22 0042 | ECM | Control module voltage | 16-bit, raw / 1000 volts | A | 2+ | OBDb 2021 capture `7E0.7E8.220042`, same scaling as J1979 0x42 |
| 22 1141 | ECM | Ignition 1 voltage | 8-bit, raw / 10 volts | A | 1 | OBDb 2021 command list |

The Banks iDash thread reports oil pressure missing on the LM2 SUVs ("Still no oil pressure" across 2022 and 2023 posts), so the DIDs above may not exist on the LM2. Conf 1.

Battery: use J1979 0x42 or `22 0042`. The 2021 Silverado test cases for `220042` include a reply decoding to 13.7 volts.

### 4.7 Transmission (10L80, TCM T93) and converter

| DID | Header | Quantity | Length and scaling | Class | Conf | Source |
|---|---|---|---|---|---|---|
| 22 1940 | TCM 0x7E2 | Transmission fluid temperature | 8-bit, raw - 40 C | A | 2+ | OBDb 2021 captures `7E2.7EA.221940` (Silverado, example response `7EA 04 62 19 40 67`, raw 0x67 = 103 gives 63 C), Sierra |
| 22 295A | TCM | Transmission fluid temperature, filtered | 8-bit, raw - 40 C | B | 1 | OBDb signalset DA18 |
| 22 280D | TCM | Transmission fluid temperature, variant | 8-bit, raw - 40 C | A | 1 | OBDb 2021 command list |
| 22 199A | TCM 0x7E2 | Current gear | 8-bit, raw value is the gear as the module reports it; mapping to gears 1 to 10 not documented | A | 2+ | OBDb 2021 captures, both repos |
| 22 1B30 | TCM | Current gear (second form) | 8-bit, raw - 3 | B | 1 | OBDb signalset DA18 |
| 22 3201 | ECM | Current gear (third form) | 8-bit | A | 1 | OBDb 2021 command list |
| 22 1991 | TCM | Torque converter clutch slip speed | signed 16-bit, raw x 1250 / 10000 rpm (raw / 8) | A | 2+ | OBDb 2021 captures; Silverado signalset |
| 22 1941 | TCM | Transmission input shaft speed | signed 16-bit, raw / 4 rpm | A | 1 | OBDb 2021 command list |
| 22 19D4 / 22 2851 | TCM | Clutch slip, C3 ring and C1 ring | signed 16-bit, raw / 4 rpm | A | 1 | OBDb 2021 command list and signalset |
| 22 199E / 22 199F | ECM | Pressure control solenoid current, actual and reference | 8-bit, mA | signalset only | 1 | OBDb signalset |

The Banks iDash thread reports gear and transmission temperature working on LM2 SUVs, transmission temperature disappearing on the "20-21 LM2" profile, and converter slip, 4WD state and clutch pressures missing from the 1500 list. Conf 1, same thread.

### 4.8 Other quantities seen on the platform

| DID | Header | Quantity | Length and scaling | Class | Source |
|---|---|---|---|---|---|
| 22 2344 / 22 2345 | ECM | Engine oil absolute and gauge pressure | 8-bit, raw x 4 kPa (the signalset has two scalings) | A | OBDb 2021 command list |
| 22 2364 / 22 2366 | ECM | Active grille shutter command and position | 8-bit, raw x 20 / 51 percent | A | same |
| 22 3812 / 22 13AF | ECM | Cooling fan command | 8-bit, raw x 100 / 255 percent | A | same |
| 22 203F | ECM | Engine torque | 16-bit, raw / 4 N m | A | OBDb signalset |
| 22 5005 to 22 5008 | BCM 0x241 | Tire pressure FL, FR, RR, RL | 16-bit, raw / 16 kPa | A | 2+ OBDb 2021 captures, both repos |
| 22 4005 to 22 4008 | BCM 0x241 | Tire sensor IDs | 32-bit | A | 2+ same |

## 5. Diagnostic trouble codes

The reading procedure, the GM symptom byte and the service set are in [protocol.md](protocol.md) section 7. For this truck add: GM bulletin PIP5888A is titled "3.0L LM2 Diesel setting DTC P2C7A" and 22-NA-168 covers LM2 exhaust leak checks for DTCs P11D5, P14D9, P20EE, P2C7A, P0421 and P0402. These are the aftertreatment codes the tool should expect to explain. Source: [PIP5888A](https://static.nhtsa.gov/odi/tsbs/2022/MC-10227657-9999.pdf), [22-NA-168](https://static.nhtsa.gov/odi/tsbs/2023/MC-10234171-0001.pdf) (read as text). Conf 2+ for the codes being LM2-relevant.

## 6. Open questions only the truck can settle

| # | Question | How the tool answers it |
|---|---|---|
| Q15 | Which J1979 PIDs does the LM2 ECM support, and does it answer functional and physical requests? | Read the support bitmaps 0x00, 0x20, 0x40, 0x60, 0x80, 0xA0 |
| Q16 | Do the class B diesel DIDs in section 4 answer on 0x7E0 on a 2021 truck, and with what scaling? | Probe each with `22 <hi> <lo>`; record any positive reply with the raw bytes and the displayed value |
| Q17 | What are the request and response IDs for K115 (reductant), K17 (brakes) and the other unlisted modules? | Network.md Q3 procedure |
| Q18 | What do the enumerated values of regeneration status (22 3375) and reason (22 303E) mean? | Log while a regeneration starts and ends; the J1979 0x8B flag gives the ground truth |
| Q19 | Is each oil-pressure and fuel-temperature scale right? | Compare with a gauge or a known reading at key-on engine-off |
