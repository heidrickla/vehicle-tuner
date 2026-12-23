# Durango network map (2016 Dodge Durango, WD, 3.6L Pentastar)

Desk research, 2026-10-28. Nothing here was read from the vehicle. Scope per `docs/decisions.md` item 1a (3.6L Pentastar V6, 8-speed automatic, trim unknown).

Confidence column: C = confirmed by two or more independent sources, S = single-source, I = inferred (stated reasoning, no direct source). "Independent" means the sources did not copy each other: opendbc, OBDb, Appcar, AlfaOBD, JScan and the OBDLink manual are counted as independent of each other; the `yorch/pacifica-obd` documents partly re-state opendbc and are not counted as independent of it.

Reading notes: pages marked "search summary" were not fetched in full (the dodgedurango.net family of forums redirects automated fetches to a paid-access gate that returns HTTP 402, which was not used); the fact comes from a search-result summary and is at best S.

## 1. Buses

| Bus | DLC pins | Bit rate | On a 2016 WD | Conf | Sources |
|---|---|---|---|---|---|
| CAN-C (powertrain and chassis, high speed) | 6 and 14 | 500 kbps | yes | C for the FCA family; the rate was not read from a WD | [AlfaOBD home](https://alfaobd.com/) (high-speed CAN on 6/14), [AlfaOBD supported cars: Durango WD 2011+ listed with MX+ or EX, no extra cable](https://alfaobd.com/supported_cars.html), [OBDLink FRPM, STP 33 = ISO 15765 11-bit 500 kbps](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [Carloop thread, 2015 Chrysler 200, pins 6/14 at 500 kbps](https://carloop.github.io/community/t/2015-chrysler-200/474.html), [FCA STAR bulletin, CAN-C1 500 kb/s (non-WD platform)](https://static.nhtsa.gov/odi/tsbs/2020/MC-10175684-9999.pdf) |
| CAN-IHS (interior, called CAN-BH in an FCA bulletin; medium speed) | 3 and 11 | 125 kbps | yes | C for the FCA family; the rate was not read from a WD | [AlfaOBD home](https://alfaobd.com/) (middle-speed CAN on 3/11), [Carloop thread, CAN-IHS on pins 3/11 at 125 kbps](https://carloop.github.io/community/t/2015-chrysler-200/474.html), [FCA STAR bulletin, CAN-BH medium-speed 125 kb/s on pins 3/11 (non-WD platform)](https://static.nhtsa.gov/odi/tsbs/2020/MC-10175684-9999.pdf), [OBDLink FRPM, STP 53 = ISO 15765 11-bit 125 kbps, pins 3/11](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [Appcar Durango WD page: two networks, CAN-C and CAN-IHS](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| Second high-speed CAN (CAN-C2) | 12 and 13 | 500 kbps | no | I (absence) | AlfaOBD lists a second-bus "grey" adapter only for Giulia, Stelvio, Tonale, some Fiat, Jeep Renegade and Compass and Ram ProMaster, and lists the WD with no extra adapter: [AlfaOBD home](https://alfaobd.com/), [AlfaOBD supported cars](https://alfaobd.com/supported_cars.html) |
| Low-speed CAN | 1 and 9 | not stated | no | I (absence) | AlfaOBD mentions it only for older models and a yellow adapter: [AlfaOBD home](https://alfaobd.com/) |

Design consequences:

| Fact | Conf | Source |
|---|---|---|
| The adapter has one CAN peripheral mapped to different pins by software, so only one of CAN-C, CAN-IHS and SW-CAN is active at a time. Reading the PCM and the HVAC in one pass means switching presets. | S (vendor manual, authoritative for the adapter) | [OBDLink FRPM section 8.6](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| No analogue of the Ford MS-CAN or HS-CAN pin-switch relay is needed: both buses are on the DLC directly on a pre-2018 FCA car. | C | [AlfaOBD home](https://alfaobd.com/), [JScan Grand Cherokee page: an MS-CAN capable adapter is required for 2014+](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |
| BCM is described as the master node on both buses (Ram forum statement, applied here by inference to the WD). | I | [HDRams AlfaOBD thread](https://hdrams.com/forum/threads/alfaobd.640/page-27) |

## 2. Secure Gateway Module

| Question | Answer | Conf | Sources |
|---|---|---|---|
| Does a 2016 Durango have a Secure Gateway Module? | No. | C | [AlfaOBD: SGW from model year 2018, no software workaround](https://alfaobd.com/), [Appcar Durango page: the 2018+ Durango has an SGW](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/), [YouCanic SGM article: Durango listed among 2018 and later models](https://www.youcanic.com/fca-sgm/), [OBD JScan App Store listing: Durango 2018+ needs a bypass cable (search summary)](https://apps.apple.com/au/app/obd-jscan/id1445903514) |
| Model year it arrived | 2018 on most models, some 2017-built cars sold as 2018, nearly all FCA models by 2020. | C | [YouCanic SGM article](https://www.youcanic.com/fca-sgm/), [AlfaOBD](https://alfaobd.com/) |
| SGW diagnostic address, if the tool ever meets one | request 0x47E, response 0x47F (outside the 0x700 scan range). Not expected on a 2016. | S (Pacifica dataset) | [pacifica-obd fca-modules.md section 2.2 and 6.3](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| What an SGW blocks | Reads pass; clearing codes, activations and configuration writes do not. Not relevant to the 2016, but the tool should detect 0x47E so it refuses clearly on a later FCA car. | C | [YouCanic SGM article](https://www.youcanic.com/fca-sgm/), [pacifica-obd chrysler-sgw.md quoting JScan](https://github.com/yorch/pacifica-obd/blob/main/docs/chrysler-sgw.md) |

## 3. Addressing rules

| Rule | Detail | Conf | Sources |
|---|---|---|---|
| OBD block | Requests 0x7E0 to 0x7E7, response = request + 8. | C | [OBDb Dodge-Durango signalset: 7E0/7E8 and 7E1/7E9](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json), [opendbc Chrysler fingerprints: engine 0x7e0, transmission 0x7e1](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py) |
| Everything else on CAN-C | 11-bit request in 0x7xx, response = request minus 0x280. Examples seen on Durango or Grand Cherokee WK2: 0x740 to 0x4C0, 0x742 to 0x4C2, 0x744 to 0x4C4, 0x747 to 0x4C7, 0x753 to 0x4D3, 0x75A to 0x4DA, 0x763 to 0x4E3. | C | [OBDb Dodge-Durango (740/4C0, 763/4E3)](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json), [opendbc fingerprints (Grand Cherokee 2016-18 and Durango 2020-21 blocks)](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [pacifica-obd technical.md](https://github.com/yorch/pacifica-obd/blob/main/docs/technical.md) |
| BCM | Request 0x620, response 0x504, which breaks the minus 0x280 rule. Seen on a 2024 Wrangler and in the Pacifica dataset; no WD source. | I for the WD | [pacifica-obd fca-modules.md section 2.2](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [JL forum table via search summary](https://www.jlwranglerforums.com/forum/goto/post?id=2665452) |
| CAN-IHS modules | Request 0x78x/0x79x/0x7Bx, response = request minus 0x280 (0x5xx). | I for the WD (seen on the 2017+ Pacifica only) | [pacifica-obd fca-modules.md section 2.2](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Same request ID on two buses | 0x784 is a legacy ABS on CAN-C and the driver door module on CAN-IHS; the BCM (CAN-C) and the driver door module (CAN-IHS) both answer on 0x504. An address is only meaningful as bus, request, response. | S | [pacifica-obd fca-modules.md section 3.2](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| 29-bit form | 0x18DA<module>F1 request, 0x18DAF1<module> reply, used on the Cherokee KL and Ram DT; the Durango signalset has none. | S | [opendbc fingerprints (Cherokee KL block)](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [OBDb Ram-1500](https://github.com/OBDb/Ram-1500) |
| Flow control | The adapter's default flow-control frame goes to receive ID minus 8. For the minus 0x280 modules that is the wrong ID, so a custom pair is needed per module (STCFCPA). | S (adapter manual) plus I (applies to FCA) | [OBDLink FRPM section 12](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |

## 4. Modules a 2016 Durango can have

Fitted column: "listed" means Appcar lists the module for the Durango WD 2014-2022 as a group, which spans years and trims, so a given 2016 may lack it. Address confidence is separate from fitment confidence.

### CAN-C

| Module | Function | Request / response | Fitted (2016 WD) | Address conf | Sources |
|---|---|---|---|---|---|
| PCM / ECM | Engine control, 3.6L Pentastar | 0x7E0 / 0x7E8 | all | C | [OBDb](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json), [opendbc](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [Appcar lists PCM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| TCM | ZF 8HP automatic (845RE with the 3.6L) | 0x7E1 / 0x7E9 | all | C | [OBDb](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json), [opendbc](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [Appcar lists TCM and ZF 8HP Quick Learn](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ABS / ESC | Brakes and stability | 0x747 / 0x4C7 | all | C | [opendbc (Grand Cherokee 2016-18, Durango 2020-21)](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [Appcar lists ABS](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ORC | Airbag (occupant restraint) | 0x744 / 0x4C4 | all | C | [opendbc](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [Appcar lists ORC](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| IPC | Instrument cluster | 0x742 / 0x4C2 | all | C | [opendbc](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [Appcar lists IPC](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| EPS | Electric power steering | 0x75A / 0x4DA | all | C | [opendbc (Grand Cherokee 2016-18 has eps 0x75a)](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [Appcar lists EPS with Clear Steering Pull Compensation](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ACC radar | Adaptive cruise / forward collision radar | 0x753 / 0x4D3 | listed (option) | C (address), S (fitment) | [opendbc names 0x753 fwdRadar](https://github.com/commaai/opendbc/blob/master/opendbc/car/chrysler/fingerprints.py), [Appcar lists ACC](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| FFCM | Forward-facing camera | 0x764 / 0x4E4 | listed (option) | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists FFCM with VIN Reset](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| BCM | Body controller, vehicle configuration, gateway | 0x620 / 0x504 | all | I | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists BCM, 500+ editable parameters](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| RFH | Radio frequency hub: keyless entry, immobilizer, and on 2016 and later the TPMS receiver | 0x740 / 0x4C0 | all | C (the Durango signalset reads tire pressures from it) | [OBDb Durango tire data at 740/4C0](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json), [Appcar lists RFH, FOBIK program/erase for 2014-2017 with a PIN](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/), [owner post: TPMS folded into the RF hub from 2016 (search summary)](https://www.dodgedurango.net/threads/tpm-module-location.85369/) |
| TPM | Separate tire pressure module, listed by Appcar; may not exist as a separate module on a 2016 | 0x743 / 0x4C3 | uncertain | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists TPM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| SCCM | Steering column control (stalks, high beam, wipers) | 0x763 / 0x4E3 | all | C | [OBDb Durango high beam and rear wiper at 763/4E3](https://github.com/OBDb/Dodge-Durango/blob/main/signalsets/v3/default.json), [Appcar lists SCCM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ESM | Rotary shifter | 0x749 / 0x4C9 | all | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists ESM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/), [OBDb generations: rotary shift knob from 2014](https://github.com/OBDb/Dodge-Durango/blob/main/generations.yaml) |
| DTCM | Drivetrain control (AWD transfer case) | 0x74B / 0x4CB | AWD only | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists DTCM with Reset Adaptives](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ELSD | Electronic limited-slip differential | not found | option | none | [Appcar lists ELSD with Quicklearn and System Test](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ITBM | Integrated trailer brake module | 0x754 / 0x4D4 | option | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists ITBM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ADCM | Active damping | 0x757 / 0x4D7 | option | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists ADCM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| PTS | Parktronics (park assist) | 0x762 / 0x4E2, confirmed on a 2016 WD by a CAN-C sweep (2026-12-19); it answers slowly with response-pending replies | option | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists PTS](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| OCM | Occupant classification | 0x75E / 0x4DE | all | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists OCM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| AHLM | Headlamp leveling | 0x769 / 0x4E9 | option | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists AHLM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| VSIM | Vehicle system interface | 0x78E / 0x50E | unknown | S | [pacifica-obd family table](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists VSIM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| TBM2 | Global telematics box | not found | option | none | [Appcar lists TBM2](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |

### CAN-IHS

All addresses below are I for the WD: they come from the 2017+ Pacifica dataset and a WD may differ. Fitment comes from the Appcar Durango list.

| Module | Function | Request / response | Fitted (2016 WD) | Sources |
|---|---|---|---|---|
| HVAC | Front climate control | 0x783 / 0x503 | all | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists HVAC with Actuator Calibration](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| HVACR | Rear climate control | 0x798 / 0x518 | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| DDM | Driver door module | 0x784 / 0x504 | all | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| PDM | Passenger door module | 0x785 / 0x505 | all | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| MSM | Memory seat module | 0x78A / 0x50A | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists MSM with Seat Calibration](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| CSWM | Comfort seat and wheel module (heated and vented seats, heated wheel) | not found | option | [Appcar lists CSWM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| HSM | Heated seat module | 0x792 / 0x512 | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| PLGM | Power liftgate | 0x78C / 0x50C | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| LBSS / RBSS | Blind spot sensors, left and right | 0x791 / 0x511 and 0x799 / 0x519, no answer on a 2016 WD; a sweep of 0x700 to 0x7E7 on both buses found no blind-spot module (2026-12-19) | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ITM | Intrusion (alarm) module | 0x78F / 0x50F | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| RADIO | Uconnect head unit | 0x7BF / 0x53F | all | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar lists RADIO](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ICS | Integrated center stack | 0x7BC / 0x53C | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| DSM | Display screen module | not found | option | [Appcar lists DSM](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| AMP | Amplifier | 0x7BE / 0x53E | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| EDM | External disc module | 0x7B6 / 0x536 | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| VES2 / VES3 | Second-row and last-row rear screens | 0x7B7 / 0x537 and 0x7BB / 0x53B | option | [pacifica-obd](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md), [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |

Radio variants for a 2016: Uconnect 5.0 (5 inch, base), Uconnect 8.4, Uconnect 8.4 NAV (tied to navigation and liftgate packages, standard on R/T). The diagnostic address of each variant was not found; assume one RADIO module ID until the scan shows otherwise. Sources: [dealer listings via search summary](https://www.kbb.com/cars-for-sale/vehicle/768940778), [FCA press text via search summary](https://embargoed.stellantisnorthamerica.com/text.do?id=16749). Confidence S.

Not on a Durango (no source places them): air suspension (ASCM), hybrid modules (HCP, BPCM), sliding door modules, charge-port modules. Appcar's WD list omits them.

## 5. Reaching CAN-IHS with an OBDLink adapter

| Question | Answer | Conf | Sources |
|---|---|---|---|
| Can the MX+ reach CAN-IHS? | Yes. The MX+ (STN2255, current revision STN2256) lists MS-CAN support, and AlfaOBD says it needs no additional adapter for the middle-speed bus on cars of this type. | C | [OBDLink FRPM device table](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [AlfaOBD home](https://alfaobd.com/), [AlfaOBD supported cars: WD 2011+ recommended MX+ or EX](https://alfaobd.com/supported_cars.html), [ram-trx thread: IHS modules need MX+ or EX, BAFX cannot](https://www.ram-trx.com/threads/alfaobd-tips-and-tricks.15232/page-5) |
| Can the MX WiFi reach CAN-IHS? | Probably. It is the STN1152, which the manual lists with MS-CAN and SW-CAN support. No FCA user report was found. The model is discontinued and its firmware is no longer developed. | S (vendor) | [OBDLink FRPM device table](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [OBDLink support: MX Wi-Fi discontinued, still works with the OBDLink app](https://support.obdlink.com/support/solutions/articles/43000733494-read-obdlink-mx-wi-fi-adapter-advanced-guides) |
| Adapters that cannot | Cheap clones and the BAFX read the engine bus but not IHS modules (radio, HVAC, blind spot, doors). | S | [ram-trx thread](https://www.ram-trx.com/threads/alfaobd-tips-and-tricks.15232/page-5) |
| Which STN commands select the buses | STP 33 = ISO 15765, 11-bit, 500 kbps (CAN-C, pins 6/14). STP 53 = ISO 15765, 11-bit, 125 kbps (CAN-IHS, pins 3/11). STP 31 and STP 51 are the raw ISO 11898 forms. | C | [OBDLink FRPM section 8.6](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [pacifica-obd enhanced-diagnostics.md confirmed the presets with STPRS on a vLinker FS](https://github.com/yorch/pacifica-obd/blob/main/docs/enhanced-diagnostics.md) |

Command recipe for one UDS exchange on either bus (all commands are in the vendor manual; the module IDs are examples, and the first two pairs are the ones this map is most sure of):

| Step | Command | Why | Source |
|---|---|---|---|
| Reset | ATZ | clean state | [FRPM](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| Bus | STP 33 or STP 53, then STPRS to read it back | select without saving to flash; ATSP writes the protocol to non-volatile memory and should be avoided | [FRPM](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf), [pacifica-obd technical.md](https://github.com/yorch/pacifica-obd/blob/main/docs/technical.md) |
| Framing | ATH1, ATCAF1 | show headers; the adapter does ISO-TP segmentation | [FRPM](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| Target | ATSH 7E0 (PCM), ATSH 747 (ABS), ATSH 620 (BCM) | request ID, three-nibble form accepted | [FRPM ATSH](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| Flow control | STCFCPA 747, 4C7 (or 620, 504 and so on) | needed because replies are not request + 8; setting any pair turns off automatic pair generation, so add one per module addressed | [FRPM STCFCPA](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| Receive filter | ATCRA 4C7 | only that module's reply | [FRPM ATCRA](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| Timeout | STPTO ms | per-request timeout | [FRPM STPTO](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| Long writes | STCSEGT 1 makes the adapter split them, on ISO 15765 presets and on raw CAN | multi-frame 0x2E writes | [FRPM](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |

Adapter behaviors that matter to a logger:

| Fact | Conf | Source |
|---|---|---|
| Bluetooth OBDLinks (MX+) sleep after 10 minutes of UART inactivity and wake on a Bluetooth connection or voltage change; the MX Wi-Fi defaults to 2 hours and wakes on a Wi-Fi connection. | S | [OBDLink FRPM sections 15.6.8 and 15.6.9](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |
| The FCA buses sleep about 10 to 12 seconds after the last wake source (measured on a non-WD FCA platform). | S | [FCA STAR bulletin](https://static.nhtsa.gov/odi/tsbs/2020/MC-10175684-9999.pdf) |
| Another OBD app running in the background (Torque, vLinker, OBDLink) is a known cause of failed adaptations, so the tool must be the only client on the adapter. | S | [JScan troubleshooting](https://jscan-docs.readthedocs.io/en/latest/general/troubleshooting.html) |
| AlfaOBD runs on Windows and Android only. The OBDLink MX Bluetooth cannot be used with iOS; the MX+ is listed as supporting iOS. | S | [AlfaOBD home](https://alfaobd.com/), [OBDLink FRPM device table (iOS footnote)](https://www.scantool.net/scantool/downloads/682/obdlink_frpm_f.pdf) |

## 6. What the 2016 map still lacks

| Gap | Why it matters | Resolved by |
|---|---|---|
| WD-specific confirmation of the BCM ID and every CAN-IHS ID | all IHS addresses are from the 2017+ Pacifica | a scan of 0x700 to 0x7FF on each bus, reading the response ID that actually answers |
| Bit rate on the WD itself | rates are FCA-family values | STPRS after STP 33 and STP 53, plus a successful 0x7DF mode 01 request |
| Whether the car has a separate TPM or only the RFH | Appcar lists both | scan 0x743 and 0x740 |
| Whether the car has stop/start | affects the profile and the BCM map | VIN decode and a scan |
