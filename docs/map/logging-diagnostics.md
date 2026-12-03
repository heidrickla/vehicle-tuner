# Logging and diagnostics map

Desk research only, 2026-10-28. Nothing here was read from the truck. Scope follows `docs/decisions.md`: PCM and TCM configuration is in scope for mapping, emissions-defeat material is not.

## How to read the grades

| Grade | Meaning |
|---|---|
| 2+ | Two or more independent sources agree. The platform each source covers is named, because almost none are a 2016 F-150 2.7. |
| 1 | One source only. |
| inferred | Derived by me from a pattern or arithmetic; the basis is stated. |

Every PID row below is unverified on a 2016 F-150 2.7 EcoBoost. No source I could read lists the F-150 2.7 PCM DIDs directly. The DIDs come from Ford PCMs of the same family on other vehicles (Focus RS, Transit, F-350, Mazda 3). The tool must probe each DID on the truck and keep only the ones that answer (service 0x22 returning 0x62), then compare against FORScan's live readout.

## Sources that could not be read

The f150ecoboost.net forum answers automated requests with a TollBit payment-required gate (HTTP 402) and f150gen14.com, ecoboostownerforums.com, 2gfusions.net and parts of ford-trucks.com return 403. I did not work around either. Facts taken only from search-result excerpts of those pages are marked "excerpt" and graded 1 at best.

## 1. Which transmission

| Fact | Grade | Source |
|---|---|---|
| The 2016 F-150 with the 2.7L EcoBoost has the 6R80 six-speed. The 2.7 was paired with the 6R80 for 2015 to 2017 and moved to the 10R80 for 2018 to 2020. | 2+ | https://en.wikipedia.org/wiki/Ford_F-Series_(thirteenth_generation) ; https://www.f150hub.com/specs/2.7-ecoboost.html ; https://en.wikipedia.org/wiki/Ford_6R_transmission |
| The 10R80 first appeared in the 2017 model year behind the 3.5L EcoBoost; the 2017 model year is the overlap year for the two gearboxes. | 1 (excerpt) | https://www.motorauthority.com/news/1103761_details-of-2017-ford-f-150s-new-ecoboost-3-5-v-6-10-speed-automatic |
| The 2016 truck being a 6R80 is consistent with Ford's own 2016 bulletin for the 2016 F-150 2.7L GTDI, which describes an adaptive shift strategy that relearns after a reset. | 1 | https://static.nhtsa.gov/odi/tsbs/2016/SB-10095956-2532.pdf |
| Cobb states that all 2.7L F-150s use a combined engine and transmission module, but its supported range is 2018 to 2020 (10R80 era). So a separate 6R80 TCM on the 2016 truck is expected but unconfirmed. | 1 | https://cobbtuning.atlassian.net/wiki/x/FAA7V (search excerpt of the Cobb TCM map notes; the page itself returned empty) |
| Confirm on the truck: transmission tag on the case starting 6R80, and a response from 0x7E1 to a tester-present. | inferred | https://www.f150forum.com/f118/another-fitment-leveling-question-394196-next-thread/ (6R80 tag mentioned in search excerpt) |
| 6R80 gear ratios: 1st 4.17 to 6th 0.69. The ratio is what a TCM gear-ratio PID reports. | 1 (excerpt) | https://forum.hptuners.com/showthread.php?p=779318 |

## 2. Modules and diagnostic CAN IDs

Physical request ID, response ID is request plus 8. None of these were verified on a 2015 to 2017 F-150 except where noted; the 11-bit IDs are consistent across the sources, which is why they are graded as they are.

| Module | Request / response | Grade | Source |
|---|---|---|---|
| PCM | 0x7E0 / 0x7E8 | 2+ (Focus RS, Transit, F-350) | https://github.com/klexical/openRS_ ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md ; https://github.com/meatpiHQ/wican-fw/issues/642 |
| TCM (6R80 trucks) | 0x7E1 / 0x7E9 | 2+ (F-350 profile, Mazda 3 gist header column, 2007 Expedition log) | https://github.com/meatpiHQ/wican-fw/issues/642 ; https://gist.github.com/agronick/4d01cfe7f94dd41eeeb46f5e5dd204b8 ; https://forum.hptuners.com/showthread.php?p=375786 |
| BCM (BdyCM) | 0x726 / 0x72E | 2+ | https://github.com/klexical/openRS_ ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md ; https://github.com/meatpiHQ/wican-fw/issues/642 |
| ABS | 0x760 / 0x768 | 2+ (2020 Mustang forum post, python-fordreader code) | https://racechrono.com/forum/discussion/comment/12814 ; https://raw.githubusercontent.com/dheera/python-fordreader/master/fordreader.py |
| IPC | 0x720 / 0x728 | 2+ (Focus RS candidate, 2010 to 2014 Mustang forum) | https://github.com/klexical/openRS_ ; https://themustangsource.com/forums/f726/can-bus-how-our-cars-modules-communicate-529879 |
| PSCM 0x730, RCM 0x737 | request IDs only | 1 (2010 to 2014 Mustang) | https://themustangsource.com/forums/f726/can-bus-how-our-cars-modules-communicate-529879 |
| AWD 0x703 / 0x70B, HVAC 0x733 / 0x73B | | 1 (Focus RS) | https://github.com/klexical/openRS_ |
| IPMA (camera) node 706 | | 1 (excerpt, an F-150 gen 14 dump; the generation is later than this truck) | https://www.f150gen14.com/forum/threads/ecu-module-programming-guide-using-fdrs.8249/ |
| APIM (SYNC) | ID not found | none | |

Bus placement is unresolved. OBDLink MX+ and MX WiFi both list MS-CAN support, and FORScan says MS-CAN needs an OBDLink EX, MX or MX+ class adapter, so an STN adapter reaches HS-CAN on OBD pins 6 and 14 by default and MS-CAN on pins 3 and 11 only after a protocol switch. Which of the modules above sit on which bus on a 2016 F-150 is not in anything I could read. https://www.scantool.net/obdlink-mxp/ ; https://forscan.org/home.html . This belongs to the network.md work and the truck read.

## 3. Standard OBD mode 01

The supported set for this PCM was not found anywhere. The tool must read PIDs 00, 20, 40, 60, 80, A0 and C0 (each returns a 32-bit bitmap for the next 32 PIDs) and use the result. The rows are formulas for PIDs a 2.7 EcoBoost is likely to report.

| PID | Quantity | Bytes | Formula | Grade | Source |
|---|---|---|---|---|---|
| 04 | Calculated load | 1 | A x 100 / 255 % | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/klexical/openRS_ |
| 05 | Coolant temperature | 1 | A - 40 C | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/klexical/openRS_ (as DID F405) |
| 06 / 07 | Short and long fuel trim bank 1 | 1 | A / 1.28 - 100 % | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs (formula given for 06 only) ; https://github.com/klexical/openRS_ |
| 08 / 09 | Fuel trims bank 2 | 1 | same as 06 | inferred (J1979 symmetry) | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| 0B | Intake manifold absolute pressure | 1 | A kPa | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://gist.github.com/agronick/4d01cfe7f94dd41eeeb46f5e5dd204b8 |
| 0C | Engine speed | 2 | (256A + B) / 4 rpm | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| 0D | Vehicle speed | 1 | A km/h | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| 0E | Timing advance | 1 | A / 2 - 64 deg | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/klexical/openRS_ |
| 0F | Intake air temperature | 1 | A - 40 C | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/klexical/openRS_ |
| 10 | MAF | 2 | (256A + B) / 100 g/s | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| 11 | Throttle position | 1 | A x 100 / 255 % | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| 22 / 23 | Fuel rail pressure (relative / gauge) | 2 | 22: 0.079 x (256A + B) kPa; 23: 10 x (256A + B) kPa | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/klexical/openRS_ |
| 24 / 34 / 44 | Lambda sensor, commanded equivalence ratio | 2 | 2 / 65536 x (256A + B) | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/klexical/openRS_ (as /32768 for the same quantity) |
| 33 | Barometric pressure | 1 | A kPa | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/klexical/openRS_ |
| 3C | Catalyst temperature | 2 | (256A + B) / 10 - 40 C | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/klexical/openRS_ |
| 42 | Control module voltage | 2 | (256A + B) / 1000 V | not fetched | inferred from J1979; no source read |
| 46 | Ambient temperature | 1 | A - 40 C | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| 5C | Engine oil temperature | 1 | A - 40 C | 2+ | https://en.wikipedia.org/wiki/OBD-II_PIDs ; https://github.com/meatpiHQ/wican-fw/issues/642 (F-350, as DID F45C) |
| 5E | Fuel rate | 2 | (256A + B) / 20 L/h | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| A4 | Transmission actual gear | 4 | (256C + D) / 1000 | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| Mode 09 02 / 04 / 06 | VIN, calibration ID, CVN | 17 / 16 each / 4 each | ASCII, ASCII, hex | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |

Pattern worth using: a Ford PCM mirrors mode 01 PIDs as UDS DIDs 0xF4xx (F405 is PID 05, F40F is 0F, F422 is 22, F42F is fuel level, F434 is lambda, F43C is catalyst temperature, F444 is commanded lambda, F45C is oil temperature, F40D is vehicle speed). Basis: the DID and PID numbers line up in every list I read. Grade inferred from https://github.com/klexical/openRS_ , https://github.com/meatpiHQ/wican-fw/issues/642 and https://raw.githubusercontent.com/dheera/python-fordreader/master/fordreader.py .

## 4. Ford enhanced PIDs (service 0x22)

Request is `22 DD DD`, positive response is `62 DD DD <data>`, so data byte 1 is response byte B4 in the sources' notation (B0 length, B1 0x62, B2 B3 DID). Source for the layout: https://github.com/meatpiHQ/wican-fw/issues/642 . Multi-DID requests (`22 D1 D1 D2 D2`) are allowed by UDS but Ford PCM support was not found; test one DID at a time first. https://uds-simulation.vercel.app/docs/sid_0x22

### 4a. PCM (0x7E0 to 0x7E8), engine

| Quantity | DID | Bytes | Scaling | Grade | Platform and sources | Caveat |
|---|---|---|---|---|---|---|
| Coolant temperature | F405 | 1 | B4 - 40 C | 2+ | Focus RS, Transit, F-350: https://github.com/klexical/openRS_ ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md ; https://github.com/meatpiHQ/wican-fw/issues/642 | |
| Intake air temperature | F40F | 1 | B4 - 40 C | 2+ | Focus RS, Transit: same two repos | |
| CAC or post-intercooler air temperature | 2203CA | 1 | B4 - 40 C | 2+ | Focus RS ("likely post-intercooler"), Transit ("IAT2"): same two repos | Which sensor this is on the 2.7 is unknown |
| Charge air temperature (second candidate) | 220461 | 2 | signed16 / 64 C | 1 | Focus RS: https://github.com/klexical/openRS_ | |
| Charge air temperature (third candidate) | F477 | 1 | C - 40 C (third data byte) | 1 | Mazda 3 Torque gist: https://gist.github.com/agronick/4d01cfe7f94dd41eeeb46f5e5dd204b8 | |
| Boost or manifold pressure | mode 01 0B, or F470 | 1 / 5 | 0B: A kPa. F470 gist: MAP (D x 256 + E) / 32 kPa; desired (B x 256 + C) / 32 | 1 for F470 | Mazda 3: https://gist.github.com/agronick/4d01cfe7f94dd41eeeb46f5e5dd204b8 | Absolute. Subtract barometric (mode 01 33 or F433) for gauge boost: https://www.f150forum.com/f118/2017-2-7l-boost-pressure-396107/ (Denver offset note, 2017 2.7 owners) |
| Turbo inlet pressure actual / desired (boost control target) | 033E / 0466 | 2 | raw / 903.81 kPa | 1 | Focus RS: https://github.com/klexical/openRS_ | The 903.81 divisor is odd; compare against mode 01 0B live |
| Desired boost (F-150 EcoBoost excerpt) | 033E | 2 | formula not seen | 1 (excerpt) | https://www.f150ecoboost.net/threads/knock-retard-and-other-custom-pids-for-torque-all-your-answers-lie-inside.11287/ | Excerpt labels 033E as desired boost; Focus RS repo labels it actual. One of them is wrong or they are both TIP family. Read both |
| Wastegate duty cycle | 0462 | 1 | B4 x 100 / 128 % | 2+ | Focus RS, Transit: https://github.com/klexical/openRS_ ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md | Polarity on the 2.7: posters say 2017 and later use an inverse scale (100 percent closed). Single excerpt: https://www.f150ecoboost.net/threads/understanding-wastegate-duty-cycle.86432/ . Cobb says high duty cycle sits near 0 psi on the actuator axis: https://cobbtuning.atlassian.net/wiki/spaces/PRS/pages/30900417/EcoBoost+Wastegate+Strategy+Addendum . Decide polarity by watching it versus boost on the truck |
| Throttle angle actual / desired | 093C / 091A | 2 | raw x 100 / 8192 % (Focus RS); raw / 512 deg (Mazda 3 for 093C) | conflict | https://github.com/klexical/openRS_ ; https://gist.github.com/agronick/4d01cfe7f94dd41eeeb46f5e5dd204b8 | Two scalings; units differ |
| Knock retard, cylinder n | 03EC to 03EF for cylinders 1 to 4 | 2 | signed16 / -512 deg (Focus RS). A 3.5L EcoBoost forum excerpt posts 03EC with /1024 and doubts it | conflict | https://github.com/klexical/openRS_ ; https://www.ecoboostownerforums.com/topic/1129-scanning-knock/ (excerpt) | The 2.7 is a V6, so cylinders 5 and 6 would be the next DIDs (03F0, 03F1). That is an inference with no source. Sign convention in the F-150 community: positive pulls timing, negative adds it (excerpt) https://www.f150forum.com/f70/knock-pid-torque-pro-282189/ |
| Learned octane ratio / octane adjust | 03E8 | 2 | signed16 / 16384 (ratio) | 2+ | Focus RS, Transit: https://github.com/klexical/openRS_ ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md | |
| Timing advance overall | mode 01 0E | 1 | A / 2 - 64 | 2+ | see section 3 | |
| VCT intake / exhaust angle | 0318 / 0319 | 2 | signed16 / 16 deg | 1 | Focus RS: https://github.com/klexical/openRS_ | The 2.7 has VCT on both banks; second-bank DIDs unknown. A forum excerpt gives DID-style codes 2216CF and 22091E for bank 1 and 2 VCT duty cycle: https://www.f150ecoboost.net/forum/13-f150-ecoboost-performance/15884-lor-torque-pro.html (excerpt, 1) |
| Oil temperature | F45C (mode 01 5C mirror) | 1 | B4 - 40 C | 1 | F-350 profile: https://github.com/meatpiHQ/wican-fw/issues/642 | Mazda 3 gist has 221310 with ((A x 256 + B) / 100) - 40: https://gist.github.com/agronick/4d01cfe7f94dd41eeeb46f5e5dd204b8 |
| Oil pressure | 220415 | 2 | kPa, scale not seen | 1 (excerpt) | A 2022 2.7 owner, checked against FORScan: https://www.f150gen14.com/forum/threads/pid-experimenting.20273/ | A later generation of the engine. Treat as a probe candidate |
| Fuel rail pressure, high side, actual | F422 or F423 | 2 | F422 Focus RS: raw x 1.45038 psi (equals raw x 10 kPa, which is mode 01 PID 23 scaling). F423 Transit: raw kPa unscaled | conflict | https://github.com/klexical/openRS_ ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md | DID and PID numbers differ by one between the two repos. Compare with mode 01 22 and 23 live |
| Fuel rail pressure target | 03DC | 2 | raw kPa | 1 | Transit: https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md | |
| Fuel rail pressure, low side | not found | | | none | | The 2.7 has a low-pressure lift pump and a high-pressure DI pump. Needs DID discovery |
| Fuel trims, lambda actual / desired | mode 01 06 07 24 44; F434 / F444 | 1 or 2 | F434: raw x 0.0004486 (:1 AFR, equals lambda x 14.7); F444: byte x 0.1144 | 1 for F434 | Focus RS: https://github.com/klexical/openRS_ | |
| Battery voltage (PCM view) | 0304 | 2 | raw / 2048 V | 1 | Focus RS: https://github.com/klexical/openRS_ | Mode 01 42 is the standard alternative |
| Fuel level | F42F | 1 | B4 x 100 / 255 % | 2+ | Focus RS (this scaling), Transit (listed, no scaling): https://github.com/klexical/openRS_ | |
| Barometric pressure | F433 | 1 | A kPa | 1 | Mazda 3: https://gist.github.com/agronick/4d01cfe7f94dd41eeeb46f5e5dd204b8 | |
| Catalyst temperature | F43C | 2 | raw / 10 - 40 C | 2+ | Focus RS plus mode 01 3C: https://github.com/klexical/openRS_ ; https://en.wikipedia.org/wiki/OBD-II_PIDs | |

No FORScan engine PID name list for the 2.7 was found. The one FORScan PID name list I could read is for a 6R80 TCM, in section 4b.

### 4b. TCM (0x7E1 to 0x7E9), 6R80

| Quantity | DID | Bytes | Scaling | Grade | Platform and sources |
|---|---|---|---|---|---|
| Transmission fluid temperature | 1E1C | 2 | signed16 / 16 C. OBDLink's own formula is (signed16 x 9/8 + 320) / 10, which is the same value in F | 2+ (four sources) | Mazda 3 gist, F-350 profile, Transit, OBDLink: https://gist.github.com/agronick/4d01cfe7f94dd41eeeb46f5e5dd204b8 ; https://github.com/meatpiHQ/wican-fw/issues/642 ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md ; https://support.obdlink.com/support/solutions/articles/43000708843-display-transmission-temperature-gauge . The Transit repo lists it under header 7E0; the others say TCM or ECM |
| Gear (actual or commanded as an enum) | 1E12 | 1 | enum; gist maps 50 N, 60 R, 70 P and other values | 2+ | gist above and https://github.com/meatpiHQ/wican-fw/issues/642 ; Transit lists it as GEAR_GGDS_MZ |
| Torque converter clutch ratio | 1E15 | 2 | raw / 4096 | 1 | F-350: https://github.com/meatpiHQ/wican-fw/issues/642 |
| Lock-up on or off | 1E24 | 1 | A | 1 | Mazda 3 gist |
| Coupling solenoid duty | 1E7A | 1 | A x 100 / 255 % | 1 | Mazda 3 gist (header 761, different module) |
| Torque actual / desired | 1EE4 / 1EC7 | 2 | signed16 / 50 Nm | 1 | Mazda 3 gist |
| Torque converter slip actual and desired | DIDs not found | | FORScan names TC_SLIPACT and TC_SLIPDSD, units 1/min | 1 | https://forum.hptuners.com/showthread.php?p=779318 (a 2013 F-150 6.2L with a 6R80, an earlier generation) |
| Other FORScan TCM PID names seen on that 6R80 | not DIDs | | GEAR_RAT, GEAR_OSC, TCC_RAT, TFT, TFTV, TSS, OSS_SRC, VSS, LINEDSD, PCA, PCA AMP, SSA to SSD amps, TCCC, SHFT_ID, SHFT_TYP, SHFT_TIME, SHFT_LAG, TIRESIZE, AXLE, TRAN_RAT, VPWR, HRSH_SHFT, TR_FREQ | 1 | https://forum.hptuners.com/showthread.php?p=779318 |

The same 6R80 log shows TIRESIZE 683 and AXLE 3.729 on the TCM, which is the TCM's copy of the tire and axle settings. See truck-specifics.md.

### 4c. ABS (0x760 to 0x768)

| Quantity | DID | Bytes | Scaling | Grade | Source |
|---|---|---|---|---|---|
| Vehicle speed (ABS) | F40D | 1 | A km/h, whole numbers, less precise than the PCM value | 1 | https://raw.githubusercontent.com/dheera/python-fordreader/master/fordreader.py |
| Steering angle | 3302 | 2 | (unsigned16 - 7800) / 10 deg, right is negative | 1 | same |
| Brake line pressure | 2B0D | | scale not given | 1 | https://racechrono.com/forum/discussion/comment/12814 (2020 Mustang) |
| Wheel speed LF, RF, LR, RR | not found | | FORScan labels them LF WSS, RF WSS, LR WSS, RR WSS | 1 | https://www.ford-trucks.com/forums/1458715-forscan-and-abs-data-logging.html (excerpt) |

Wheel speeds and the DIDs of the speed signals the truck actually uses are the main gap. A known technique for finding them: run FORScan on a live bus, capture its traffic, and read the DID from the request (`22 xx xx`). https://github.com/meatpiHQ/wican-fw/issues/642 . On the Focus RS the wheel speeds are passively broadcast on CAN ID 0x190, and no equivalent is known for the F-150. https://github.com/klexical/openRS_

### 4d. BCM (0x726 to 0x72E)

| Quantity | DID | Bytes | Scaling | Grade | Source |
|---|---|---|---|---|---|
| Tire pressure LF, RF, RR (outer), LR (outer) | 2813, 2814, 2815, 2816 | 2 | conflict: Focus RS ((256A + B) / 3 + 22/3) x 0.145 psi; Transit [B4:B5] / 10 (labelled InHg); F-350 profile x 0.05 | conflict | https://github.com/klexical/openRS_ ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md ; https://github.com/meatpiHQ/wican-fw/issues/642 |
| Tire pressure inner rear | 2817, 2818 | 2 | as above | 1 | Transit |
| TPMS sensor IDs | 280F to 2812 | 4 | raw ID | 1 | Focus RS |
| 12 V battery state of charge, voltage, current | 4028, 402A, 402B | 1, 2, 2 | % ; [B4:B5] V; [B4:B5] A (scaling not given) | 1 | Transit |
| Odometer | DD01 | 3 | km | 1 | Focus RS |

### 4e. Vehicle speed sources

| Source | Where | Note | Grade | Source |
|---|---|---|---|---|
| PCM | mode 01 0D | whole km/h | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| ABS | 760, DID F40D | whole km/h, ABS is the speed master on older Ford trucks | 1 | https://raw.githubusercontent.com/dheera/python-fordreader/master/fordreader.py |
| TCM output shaft | FORScan OSS_SRC, VSS | 1/min and km/h | 1 | https://forum.hptuners.com/showthread.php?p=779318 |
| BCM | speedometer maths | HP Tuners staff said the BCM controls the speedometer on 2015+ F-150 | 1 | https://forum.hptuners.com/showthread.php?p=421884 |
| Wheel speed sensors | four, in ABS | see 4c | | |

Which of these the instrument cluster displays is a question for the truck. Comparing all of them against GPS speed at a steady 60 mph answers it.

## 5. Calibration and strategy identification

| Item | How to read | Grade | Source |
|---|---|---|---|
| VIN, calibration ID, CVN | mode 09 PIDs 02, 04, 06 on 0x7E0 | 1 | https://en.wikipedia.org/wiki/OBD-II_PIDs |
| Ford part and software identifiers | UDS DIDs F113, F124, F188 appear in a module dump of a later truck (IPMA, node 706). What each field means was left open by the posters | 1 (excerpt) | https://www.f150gen14.com/forum/threads/ecu-module-programming-guide-using-fdrs.8249/ |
| Ford publishes service calibrations for the 2016 2.7L F-150 (TSB 16-0149, trucks built on or after 18 Dec 2015, A/C fault, reflash with IDS 102.04) | | 1 | https://static.nhtsa.gov/odi/tsbs/2016/SB-10095956-2532.pdf |
| The 2017 2.7 PCM uses an Infineon TC1797 processor (an HP Tuners forum post lists it; 2015 and 2016 not listed) | | 1 | https://forum.hptuners.com/showthread.php?p=375786 |

The actual strategy and calibration IDs of this truck's PCM and TCM are not on the web; only a read gets them. Record both the mode 09 04 result and the F1xx DIDs at the first connection.

## 6. Logging rates over an STN adapter on one bus

| Fact | Grade | Source |
|---|---|---|
| OBDLink MX+ advertised rate: about 100 PIDs per second on PC and Android. | 1 (vendor claim) | https://www.scantool.net/obdlink-mxp/ |
| OBDLink MX WiFi advertised: about 80 (Windows), 70 (Android), 60 (iOS) PIDs per second. The MX WiFi is discontinued and was superseded by the MX+. Decision 3 of the register names it as a possible adapter. | 1 (vendor claim) | https://www.scantool.net/obdlink-mx-wifi/ |
| The MX+ is Bluetooth 3.0 SPP and iAP2, class 1.5. | 1 | https://www.scantool.net/obdlink-mxp/ |
| The STN command set has STPX, which sends a request with its own header, data, response timeout and expected response count (`STPX h:7E0, d:221E1C, t:50, r:1`). The expected response count stops the adapter waiting for the full timeout. | 1 (vendor manual) | https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf |
| Adaptive timing (ATAT1 default, ATAT2 aggressive) measures the ECU's response time and trims the wait; mode 2 trades a little risk of missed frames for throughput. | 1 | same manual |
| Flow-control address pairs are set with STCFCPA (for example `STCFCPA 7E0, 7E8`), CAN segmentation of transmitted multi-frame messages with STCSEGT1. | 1 | same manual. The WiCAN repo spells the command STCAFCP, which is not in the manual: https://github.com/meatpiHQ/wican-fw/issues/642 |
| Reported real rates: an Arduino with an STN-class chip fell from about 400 ms per request to about 10 ms per PID after turning adaptive timing off and cutting the timeout. | 1 | https://community.sparkfun.com/t/obd-ii-uart-speed/34663 |
| The MX+ reaches about 40 updates per second in a raw CAN monitor mode on a Mazda MX-5, per a user. | 1 | https://racechrono.com/forum/discussion/2226/mpvi2 |
| No measured Hz figure for Ford mode 22 on any OBDLink was found. | | |
| Planning figure for the tool: one request per DID, so rate per DID is roughly 80 divided by the number of DIDs, shared across all modules on the bus. Twenty DIDs gives about 4 updates per second each. Multi-DID requests (several DIDs in one 0x22) could multiply this if the Ford PCM allows them. | inferred | arithmetic on the vendor figure; multi-DID from https://uds-simulation.vercel.app/docs/sid_0x22 |
| Bus time is not the limit. A 500 kbit/s CAN request and single-frame response takes well under a millisecond; the limit is the ECU's turnaround and the Bluetooth or WiFi hop. | inferred | arithmetic, no source |
| Polling the PCM and a second module on the same bus works by switching the STN header and flow-control pair between requests; each switch costs a command round trip. | inferred | https://github.com/meatpiHQ/wican-fw/issues/642 shows the per-PID `ATSH` plus flow-control init |

To settle the number, log a fixed set of 10, 20 and 40 DIDs for 60 seconds each and record the achieved rate. That is a bench task on the truck.

## 7. DTC formats and where faults land

| Fact | Grade | Source |
|---|---|---|
| Services: 0x19 ReadDTCInformation, 0x14 ClearDiagnosticInformation, 0x22 ReadDataByIdentifier, 0x3E TesterPresent exist; NRCs 0x22, 0x31, 0x78 are the usual ones met. The page does not give the 0x19 sub-functions. | 1 | https://en.wikipedia.org/wiki/Unified_Diagnostic_Services |
| 0x19 sub-function 02 with a status mask returns, per DTC, three DTC bytes and one status byte; the third byte is the failure type that FORScan shows after the dash (P0420-00 style). This is from ISO 14229 as I know it; I did not fetch a page for it. A scan-tool site shows Ford codes written with a suffix range such as U2100 (00-2F). | inferred | https://www.tat.net.au/scandata/codes/code-view.php?id=8600 |
| OBD generic codes come from mode 03 (stored), 07 (pending), 0A (permanent) on the legislated request and display as a letter plus four digits. | inferred | https://en.wikipedia.org/wiki/OBD-II_PIDs |

Faults reported after tire size or lift changes, by module:

| Code | Module | Meaning given | Grade | Source |
|---|---|---|---|---|
| P160A | TCM (also PCM on some reports) | Control module vehicle operations reconfiguration error. Set when tire data differs from the BCM value. Cleared by the PCM relearn procedure | 2+ | https://forum.forscan.org/viewtopic.php?p=34266 ; https://forum.forscan.org/viewtopic.php?p=21402 ; https://forum.forscan.org/viewtopic.php?p=18257 |
| U0422 | PCM | Invalid data from the BCM; stays after a relearn when the tire value is out of range | 2+ | https://forum.forscan.org/viewtopic.php?p=60713 ; https://forum.forscan.org/viewtopic.php?p=21402 |
| P0610 | PCM | Same mismatch, reported with P160A | 1 (excerpt) | https://bronco6g.com/forum/goto/post?id=991804 |
| U2100, U2101 | various | Module not configured; appear if the relearn is skipped after a BCM tire change | 2+ | https://forum.forscan.org/viewtopic.php?t=17208 ; https://www.go-parts.com/garage/obd-u2101-ford-f-150-2015-2020 |
| P1635 | PCM | Tire or axle out of acceptable range; Ford bulletin for 2008 to 2010 vehicles ties it to a PMI error or a modified calibration | 1 | search excerpt of a Ford bulletin: https://vehicleservicepros.com/tsbs/article/53096521/mitchell-1-configuring-ford-mustang-module-properly |
| Wrench light with BCM reprogram needed | PCM and TCM | A 2017 Raptor on 35x12.5x22 needed a BCM reprogram and vehicle data relearn in Ford's IDS, per its owner | 2+ | https://forum.forscan.org/viewtopic.php?p=24244 ; https://forum.forscan.org/viewtopic.php?p=21402 |
| ABS, park brake and AdvanceTrac lights | ABS | 2012 F-150 with 36 inch tires: pinched ABS line to a spindle after the lift. A second poster had a rusted rear sensor. No DTCs named | 1 | https://www.f150forum.com/f34/lifted-now-have-abs-park-brake-advancetrac-lights-262304/ |
| AdvanceTrac fault, hill descent fault | ABS or steering angle sensor | Super Duty with 4 inch lift and 35s; dealer blamed steering angle sensor and ABS | 1 (excerpt) | https://www.ford-trucks.com/forums/1534283-computer-error-from-lift.html |
| Front camera fault after lift | IPMA | 2019 F-150 6 inch lift on 35s: reset the IPMA and recalibrate with FORScan; 2022 trucks fail calibration with a lift | 1 (excerpt) | https://www.f150gen14.com/forum/threads/front-camera-fault-level-kit.23347/ ; https://diag.net/discussion/sz7dlfwtke8kypx90emzgorfos |
| TPMS | BCM | Replacement tires or wheels can stop the monitor working; light flashes about a minute then stays on | 1 | https://www.manualslib.com/manual/1236711/Ford-F-150.html?page=373 |

Modules to read for DTCs on this truck, in order of how often the above puts a code there: PCM, TCM, BCM, ABS, IPMA (if fitted), PSCM, RCM, IPC, APIM. The sweep should send a tester-present or `19 02 FF` to every standard ID, because the as-built spreadsheet and the truck decide which modules exist.

## 8. Open questions only a read from the truck settles

| Question | How to settle it |
|---|---|
| Which bus each module is on, and whether the PCM and BCM both answer on pins 6 and 14 | Sweep 0x7E0, 0x7E1, 0x726, 0x760, 0x720 on HS-CAN, then repeat after switching the adapter to MS-CAN |
| Whether a 6R80 TCM answers at 0x7E1 | Tester-present to 0x7E1 and VIN-linked calibration read |
| Which DIDs in section 4 the 2.7 PCM supports and with what scaling | Probe each DID singly; cross-check against FORScan live data and mode 01 equivalents |
| Wastegate duty polarity, knock scaling (512 or 1024), the TIP DIDs | Watch against boost and a hard pull |
| Low-pressure fuel DID, wheel speed DIDs, second-bank VCT DIDs, cylinders 5 and 6 knock DIDs | DID sweep in the 0x0300 to 0x04FF range and 0x2800 to 0x28FF range, or sniff FORScan |
| Mode 01 supported set | PIDs 00, 20, 40, 60, 80, A0, C0 |
| Strategy and calibration IDs of PCM and TCM | Mode 09 04 and the F1xx DIDs |
| Achievable PID rate on this adapter and bus | Timed runs with 10, 20, 40 DIDs |
| Whether the PCM accepts several DIDs in one request | Send `22 F405 F40F` and read the response or NRC |
