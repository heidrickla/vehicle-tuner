# Durango feature changes (2016 WD)

Desk research, 2026-10-28. Nothing here was read from the vehicle. This is the FCA counterpart of the Ford as-built spreadsheet, and it is thinner: no public spreadsheet of Durango BCM fields exists.

What the public record gives is the AlfaOBD field name, its group and the value label. What it does not give is the config DID, byte and bit position, or checksum for the WD BCM. Decision 5a needs those to compute block bytes, so every row below carries a "byte map" gap that only a read from the vehicle closes (see protocol.md section 2 for the method). Until then these rows serve as the target list and label vocabulary and cannot yet be used as writable definitions.

Confidence column: C = confirmed by two or more independent sources, S = single-source, I = inferred. "Applies to WD" is a separate judgement: D = documented on a Durango, W = documented on the Grand Cherokee WK2 (same platform), O = documented on another FCA platform only (Ram, Charger, Challenger).

Source access: dodgedurango.net, chargerforums.com, lxforums.com, cumminsforum.com, jeepgarage.org and dakota-durango.com redirect automated fetches to a paid-access gate (HTTP 402) that was not used. Facts attributed to them come from search-result summaries and are S at best.

## 1. Documented on a Durango

| Feature | Module | Group and field | Value | Notes | Applies | Conf | Sources |
|---|---|---|---|---|---|---|---|
| Remote start enabled | BCM, Car Configuration Change | VehConfig 1, "Remote Start Present" | Yes | Needs the hardware (hood interlock) and a 5-button FOBIK programmed afterwards; AlfaOBD only flips the flag. The WK2 page also needs "Reconfig Input 2 (B11)" set for the hood-ajar input (1 kilohm resistor) on pre-2014. | D, W | C | [dodgedurango.net remote start thread (search summary)](https://www.dodgedurango.net/threads/alfaobd-enabling-remote-start.83664/), [dodgedurango.net AlfaOBD master thread (search summary)](https://www.dodgedurango.net/threads/alfaobd-master-thread.84825/), [JScan Jeep page, WK2 remote start](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html), [pacifica-obd BCM field list: VehConfig 1, Remote Start Present](https://github.com/yorch/pacifica-obd/blob/main/docs/fca-modules.md) |
| Windows down from the fob | BCM | Doors, "Global Down" | Yes | Front windows roll down while holding UNLOCK on the fob. "Global Up" is reported not working. | D | C | [dodgedurango.net posts (search summary)](https://www.dodgedurango.net/threads/alfaobd-master-thread.84825/), [Durango SRT forum post (Charger, Challenger)](https://www.durangosrt.org/goto/post?id=9265), [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| DRL dropout with turn signal | BCM | CBC Features, "DRL Dropout Enabled" | No keeps both DRLs on while signaling | Durango owners report changing DRL dropout and fog lights. | D, O | S for the Durango field | [dodgedurango.net posts (search summary)](https://www.dodgedurango.net/threads/alfaobd-master-thread.84825/), [Durango SRT forum post](https://www.durangosrt.org/goto/post?id=9265) |
| Fog lamps stay on with high beams | BCM | CBC Features, "Fog lamp dropout enable" | No | Lighting is re-set if a dealer reflashes. | D, O | C | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2), [dodgedurango.net posts (search summary)](https://www.dodgedurango.net/threads/alfaobd-master-thread.84825/), [Appcar Durango list: Front Fog Lamps Dropout procedure](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| ECO mode default | BCM | listed in the Durango master thread; field name not captured | not captured | Search summary names the item only. | D | S | [dodgedurango.net master thread (search summary)](https://www.dodgedurango.net/threads/alfaobd-master-thread.84825/) |
| Performance pages | BCM | VehConfig 1, "Performance Pages" | enable | Mixed Durango reports (one owner saw no change, another says it works after a key cycle). Do not use "SRT Mode" unless the car has SRT hardware. | D, W | C | [dodgedurango.net performance pages thread (search summary)](https://www.dodgedurango.net/threads/alfaobd-and-performance-pages.85700/), [JScan Jeep page, WK2](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html), [HDRams thread](https://hdrams.com/forum/threads/alfaobd.640/page-27) |
| Auto stop/start override | BCM | no field | none | The BCM sets stop/start to on at every start; users defeat it at the hood switch input, and the dash may keep showing the icon. Thread concerns a 2018. Whether the 2016 3.6L has stop/start at all is unverified. | D (2018) | S | [dodgedurango.net 2018 stop/start thread (search summary)](https://www.dodgedurango.net/threads/auto-stop-start-override-2018.78381/), [dodgedurango.net stop/start warning thread (search summary)](https://www.dodgedurango.net/threads/auto-start-stop-with-exclamation-next-to-it.79962/) |
| Seat belt minder off | IPC | procedure "Seat Belt Minder Enable/Disable" | enable or disable | Listed as a procedure with no field name. | D | S | [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| Auto headlamp thresholds | BCM | procedure "Auto Headlamp On/Off Thresholds" | number, unit not captured | | D | S | [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| Headlamp and mirror configuration | BCM | procedures "Headlamps Configuration" and "Mirrors Configuration" | not captured | | D | S | [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| Tail and fog lamp conversion | BCM | procedures "Combined Rear Lights - EU/US Conversion" and "Rear Fog Lights Configuration" | not captured | See section 4 for the WK2 field list. | D | S | [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |

## 2. Tire size, axle ratio and speedometer correction

| Item | What the sources say | Applies | Conf | Sources |
|---|---|---|---|---|
| Where the value lives | Body Computer ("Car Configuration Change", option "VehConfig 4: Dynamic Tire Circumference (All or Rear)", range 0 to 65534 mm), or the preset-list procedure "Program Tire Size". A forum claim says the BCM holds the circumference and the ABS corrects wheel speeds; another says the PCM. Unresolved for the WD. | W, D (Appcar names "Tire Size - Tire Circumference" for the Durango) | S | [Offroad Passport WK2 guide](https://offroadpassport.com/forums/topic/5690-how-to-calibrate-speedometer-change-tire-size-on-2021-jeep-grand-cherokee-wk2-using-alfaobd/), [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/), [JScan tire size page (does not say where it is stored)](https://jscan-docs.readthedocs.io/en/latest/general/tiresize.html) |
| Units and formula | Circumference in millimetres, which is pi times tire diameter; values in the WK2 guide (2371 mm for a 29.7 inch tire, 2430 mm for 30.45 inch) match that. JScan's drop-down takes diameter in inches and its manual entry takes circumference in mm. | W | C | [Offroad Passport WK2 guide](https://offroadpassport.com/forums/topic/5690-how-to-calibrate-speedometer-change-tire-size-on-2021-jeep-grand-cherokee-wk2-using-alfaobd/), [JScan tire size page](https://jscan-docs.readthedocs.io/en/latest/general/tiresize.html) |
| Tuning against GPS | An exact tire match reads high; JScan advises about 0.5 inch smaller than the true size. Owners adjust in small steps against GPS. | W, O | C | [JScan tire size page](https://jscan-docs.readthedocs.io/en/latest/general/tiresize.html), [Ram forum tire size thread (search summary)](https://www.ramforum.com/threads/issues-with-alfaobd-and-changing-tire-size.199778/) |
| Limits | Oversize values can raise ABS and check-engine warnings and, on the Ram 5th generation, disable park assist above about 2658 mm; a 65535 mm value after an update put one Ram in limp mode; some Cherokee KL owners report no workable change at all. The WD limit is unknown. | O, W | S | [5thGenRams post (search summary)](https://5thgenrams.com/community/goto/post?id=488754), [Ram forum thread (search summary)](https://www.ramforum.com/threads/issues-with-alfaobd-and-changing-tire-size.199778/), [JScan Jeep page: larger tires with the advanced Park Sense module cause Park Sense and ABS errors on WK2](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |
| Follow-up | ABS module: ABS Initialization (or ABS Static Init), Static ECU Initialization, Longitudinal acceleration sensor calibration, Clearing Rolls information; then read and clear faults and power-cycle. | W | C | [Offroad Passport WK2 guide](https://offroadpassport.com/forums/topic/5690-how-to-calibrate-speedometer-change-tire-size-on-2021-jeep-grand-cherokee-wk2-using-alfaobd/), [JScan tire size page](https://jscan-docs.readthedocs.io/en/latest/general/tiresize.html) |
| Axle ratio | JScan stores the installed axle ratio in the ECU (menu Tires and Axle settings, Axle Ratio); a wrong value on an automatic risks limp mode and P0731. It adds an "Initialize EGS" step for JK 2012+ automatics only. Durango is not mentioned. No AlfaOBD procedure for axle ratio was found. | JK only | S | [JScan axle ratio page](https://jscan.net/how-to-change-axle-ratio/) |
| Transmission relearn | Appcar lists "ZF 8HP Quick Learn" for the Durango, a likely follow-up to a ratio change. | D | I | [Appcar Durango WD page](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| Shift points | Whether the tire size change affects shift scheduling is disputed. | O | S | [5thGenRams speedometer thread (search summary)](https://5thgenrams.com/community/threads/2022-ram-1500-speedometer-calibration-issues.37842/post-578980) |

## 3. Same BCM family, other platforms (Ram, Charger, Challenger)

The label vocabulary is shared across FCA Powernet BCMs, so these are the likeliest names on a WD BCM, but each one needs checking against a WD read. Applies is O unless stated. All values are the value label as listed by the poster.

| Feature | Group | Field | Value | Conf | Sources |
|---|---|---|---|---|---|
| Auto high beam | VehConfig 1; LIN and Misc; 2014 CBC I/O; Customer Service Menus | "Auto High Beam"; "Smart Beam Present (AHBM)"; "AHB Module Location" = ECC_AHBM; "Auto High Beam CSM" | Yes | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Interior auto-dim mirror | VehConfig 3; Program Customer Features | "Interior EC Mirror Present"; "EC Mirror Auto Dim" | Yes; Enable | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Mirror tilt in reverse | Doors; CustSetMenu 2 | "Driver/Passenger Memory Mirrors Present"; "Tilt mirror in reverse" | Yes | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Tow mirror flip-up | Doors | "Tow Mirrors Present" | Yes | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| HVAC type | VehConfig 3 | "HVAC Configuration" | Dual Zone ATC | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Trailer tow lighting | CBC Features and trailer settings | "Trailer Tow Present", trailer tail lamp and turn/stop relay outputs | Yes | S | [Ram forum AlfaOBD thread (search summary)](https://www.ramforum.com/threads/alfaobd.123982/post-1968883) |
| Trailer brake module | Trailer CSMs; P/T Chassis Net | trailer select, name and type CSMs; ITBM | Yes; Enable | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Rear camera gridlines | Rear View Camera | "Rear Camera Present"; gridlines | dynamic or static | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Rain-sensing wipers | VehConfig 2; CustSetMenu 1 | "Rain sensor Present"; "Rain sensitive wipers CSM" | Yes | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Memory seats and easy exit | Cabin Net (MSM); Memory; ECUConfig 3; CustSetMenu 1 and 2 | "Memory Seat Present"; "Memory CSO"; "Easy Exit Seat CSM"; "RKE linked to memory CSM" | Yes | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Heated and vented seats, heated wheel | Memory; ECUConfig 3 and 4; CustSetMenu 1 | front vented and heated seats, heated wheel, rear heated seats, driver comfort auto-on | Yes; option 2 or 3 for auto-on | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Factory fog lamps present | CBC I/O | "Front Fog Lamps Output Present" | Yes | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Compass heading in cluster | EVIC | "Display Compass Heading Present" | Yes | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| HomeLink | LIN and Misc | "EOM Present" | Yes | S | [ecodieselram feature list](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2) |
| Actual gear in cluster | ECUConfig 4 | "Actual Gear Display" (also enable in the cluster menu) | enable | S | [HDRams thread](https://hdrams.com/forum/threads/alfaobd.640/page-27) |
| Amber turn-signal DRLs | ECUConfig 3; CBC Features; CustSetMenu 1; Customer Program Features | "DRL Customer Setting Option Present"; "DRL Configuration"; "DRL Lamp Location"; "DRL Dropout Enabled"; "LED Dedicated DRL Present"; "Daytime running lights CSM Present"; "Daytime Running Lamps" | Yes; Optional DRL; Turn Signal; Yes; No; Yes; Enabled | S | [ram-trx thread](https://www.ram-trx.com/threads/alfaobd-tips-and-tricks.15232/page-5), [5thGenRams CBC post](https://5thgenrams.com/community/goto/post?id=602568) |
| Pin-level I/O | CBC Config I/O, CBC Config I/O Usage | per-connector pin on or off, connectors A to G | on or off | S | [5thGenRams CBC post](https://5thgenrams.com/community/goto/post?id=602568) |
| Passive entry fields | VehConfig 3; LIN and Misc; CustSetMenu 1; Customer Program Features | "passive entry present", "fobik safe enable" and related | Yes, Enabled | S | [5thGenRams passive entry post](https://5thgenrams.com/community/threads/adding-passive-entry-how-to.22274/post-646632) |

## 4. Grand Cherokee WK2 (same platform), JScan field names

JScan documents these for the WK2, 2014 to 2020. Labels are JScan's, with the platform's own spelling. The WD has different tail lamps, so treat the rear-lamp rows as vocabulary.

| Feature | Field | Value | Conf | Source |
|---|---|---|---|---|
| Rear lamp conversion US to EU | "Combined Rear Lightning On/Off"; "Rear Turn Lamps Output Present" (BCM pins C5/E 3 and C6/F 42); "Right - Second Reverse Lamp - On/Off"; "Left - Second Reverse Lamp - On/Off"; "Rear Fog Lamps Output Present" (pins C5/E 39 and C6/F 5); "Right - Rear Fog Lamp or High Beam Shutter On/Off"; "Left - Rear Fog Lamp or High Beam Shutter On/Off" | Deactivated; Activated; Deactivated; Deactivated; Activated; Activated; Activated | S | [JScan Jeep page](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |
| Paddle shifters | "Paddle Shifter Present"; "Paddle Shifter CSM" | Activated; Activated | S | [JScan Jeep page](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |
| Xenon and LED lamp types | "High Intensity Discharge Head Lamps"; "Bi-Xenon Headlamps"; "LED Front Turn Lamps"; "LED Dedicated DRL"; "DRL Dropout"; high beam and DRL voltage settings | per fitted hardware | S | [JScan Jeep page](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |
| SRT options on the radio | "Performance Pages" (do not use "SRT Mode" without SRT hardware) | enable | S | [JScan Jeep page](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |
| Air suspension delete (pre-2014) | "ASCM - Air Suspension Control On/Off" | Deactivated | S | [JScan Jeep page](https://jscan-docs.readthedocs.io/en/latest/jeep/jeep.html) |

## 5. Exclusions and cautions that bear on the tool's allowlist

| Item | Detail | Conf | Source |
|---|---|---|---|
| Hardware gates | A flag does nothing, or breaks something, when the hardware is absent: remote start (hood interlock, FOBIK), fifth antenna for passive entry, trailer brake. | C | [dodgedurango.net remote start thread (search summary)](https://www.dodgedurango.net/threads/alfaobd-enabling-remote-start.83664/), [5thGenRams passive entry post](https://5thgenrams.com/community/threads/adding-passive-entry-how-to.22274/post-646632) |
| Safety fields | JScan states some safety-related settings can be changed with no real effect because other overrides exist. | S | [JScan modifying your vehicle](https://jscan-docs.readthedocs.io/en/latest/general/modifications.html) |
| Not changed by AlfaOBD | It does not flash modules, make keys or change the sales code (one forum view; another says it can). | S, conflicting | [ecodieselram thread](https://www.ecodieselram.com/forum/threads/alfaobd-and-what-you-can-do.3567/page-2), [Ram forum AlfaOBD thread (search summary)](https://www.ramforum.com/threads/alfaobd.123982/post-1968883) |
| Emissions | None of the rows above touch emissions equipment, consistent with decision 2. | I | none |

## 6. Public data sources checked for a field spreadsheet

| Source | Result | Source URL |
|---|---|---|
| durangoforum.net | hostname does not resolve; the live Durango forum is dodgedurango.net (paid-access gate) | [dodgedurango.net](https://www.dodgedurango.net/) |
| durangoforum.com | page returned no content | [durangoforum.com](https://www.durangoforum.com/) |
| AlfaOBD or JScan community lists | forum posts per feature; no consolidated sheet | [JScan documentation](https://jscan-docs.readthedocs.io/en/latest/index.html), [AlfaOBD](https://alfaobd.com/) |
| GitHub | `yorch/pacifica-obd` holds a 901-field BCM list for the 2021 Pacifica only (derived from a commercial application's database; see protocol.md section 5 on provenance); no Durango list found | [pacifica-obd](https://github.com/yorch/pacifica-obd) |
| Public spreadsheets | none found for the Durango | none |
