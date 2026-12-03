# As-built map of the 2015-2020 F-150

This is the map of module configuration (as-built) data that `crates/asbuilt` builds from the community FORScan spreadsheet "FORScan2015-2020F150s-Livnitup.xlsx". The spreadsheet stays out of git in `data/source/` (decision 9). The map is `data/source/f150-2015-2020.json`, also out of git. Nothing in it has been read from or written to the truck.

## Build

| Step | Command |
|---|---|
| Import | `cargo run --release --bin asbuilt-import -- data/source/FORScan2015-2020F150s-Livnitup.xlsx data/source/f150-2015-2020.json` |
| Gates | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run --run-ignored all` |

The importer prints rows, parsed rows and unparsed rows per sheet. Every non-empty row is either parsed or listed in `unparsed` with its reason; a test checks the sum.

## Model

| Level | Holds |
|---|---|
| Module | name, request id prefix (726 for the BCM), blocks |
| Block | address such as 726-12-01, fields |
| Field | the sheet's mask (`xxxx **** xxxx`), the nibble positions it covers (0-based across the block), name, value meanings, notes, section, source sheet and row, model years where the sheet or the row states them, hardware variant, highlight, status and conflicts |
| Recipe | a Common sheet feature as ordered field changes; steps writing the same nibbles of one block are alternatives (one group) |
| Other | block examples (whole-block values), the Add NAV procedures, tire sizes, lookup tables (Country Codes, Powerpont Timeout), sheet notes |

A defined field comes from a mask with `*` or all `x`. An observed field comes from a mask with literal digits among `x` (`xxxx 1xxx xxxx`); its values are the digits rows were seen with. Status is current, superseded (its sheet is replaced by a newer one) or conflicting (it disagrees with the field it is compared to). Which sheet replaces which, and the years and variants, are set per sheet in `crates/asbuilt/src/sheets.rs` from the sheet names and title rows.

## Totals

| Item | Count |
|---|---|
| Sheets | 55 |
| Non-empty rows | 10273 |
| Rows parsed | 10238 |
| Rows unparsed | 35 |
| Modules | 24 |
| Blocks | 407 |
| Fields | 2372 (183 conflicting) |
| Recipes | 61 (55 current, 6 from Headlights-Draft) |
| Procedures | 2 |
| Block examples | 249 |
| Tire sizes | 30 |
| Lookup tables | 3 |

## Modules

Counts on all sheets include superseded sheets. The 2016 columns count only current sheets whose stated years include 2016 or that state none; for APIM that is all three SYNC sheets together, and for TCU both series.

| Module | Prefix | Controls | Blocks | Fields | Blocks, 2016 sheets | Fields, 2016 sheets | Sheets for a 2016 truck |
|---|---|---|---|---|---|---|---|
| IPMA | 706 | Forward camera: lane keeping, auto high beam, driver assist configuration, wheel size, headlamp and driveline type, camera DTC enables | 6 | 77 | 6 | 40 | IPMA (2015-20); the 2015-2017 sheet IPMA (2015-17) - old is replaced by it |
| SCMG | 712 | Driver multi-contour seat: lumbar and bolster pressures, massage durations, deflate thresholds | 17 | 59 | 17 | 59 | SCMGSCMH |
| HSWM | 714 | Heated steering wheel: timeout, temperature setpoints, wheel type | 2 | 11 | 2 | 10 | HSWM |
| IPC | 720 | Instrument cluster: menus, gauges, warnings, fuel tank and sender count, TPMS placard display, trailer screens | 17 | 172 | 15 | 73 | IPC (states no years) |
| SCCM | 724 | Steering column switches: wiper and washer timing, beam switch, steering angle sensor calibration | 9 | 37 | 9 | 37 | SCCM |
| BCM | 726 | Body: alarms, locks, exterior and interior lighting, remote start, battery management, TPMS, axle ratio and tire circumference | 155 | 1017 | 138 | 529 | BCM (JU5T) is the current sheet; its title lists JU5T part numbers. BCM (BdyCM)-old is the sheet written against 2015-2017 trucks (notes dated 2016, warnings about 2017s). Ford's factory file gives the truck's BCM as GU5T-14B476-CAJ, so BCM (BdyCM)-old |
| ACM | 727 | Radio and amplifier: speakers, satellite radio, tuner region, active noise control | 22 | 91 | 9 | 22 | ACM 2015-17; ACM (2015-17) is the older copy it replaces |
| PSCM | 730 | Electric power steering: tune selector, tire rolling radius, park assist, lane assist, pull drift compensation | 4 | 19 | 4 | 19 | PSCM |
| PAM | 736 | Parking sensors and active park assist: body style, sensors, speeds, region | 5 | 62 | 5 | 33 | PAM (2015-20) |
| RCM | 737 | Airbags and seat belts: VIN, which airbags, pretensioners and belt sensors are present | 10 | 24 | 10 | 24 | RCM |
| DDM | 740 | Driver door: mirror fold and heat, window travel, lock LEDs, memory mirror positions | 27 | 41 | 27 | 41 | DDMPDM |
| PDM | 741 | Passenger door: the DDMPDM sheet says the DDM values also hold for the PDM | 27 | 41 | 27 | 41 | DDMPDM |
| DSM | 744 | Driver memory seat: block values only, no field layout | 12 | 0 | 12 | 0 | DSM (values observed 8/5/16) |
| TCU | 754 | Telematics modem: OTA enable, connection timeouts, fleet alerts, server settings | 7 | 38 | 7 | 32 | TCU-J or TCU-K by the module's series; TCU-2018 is 2018 only. Ford's factory file names no 754 module, in neither its lines nor its identifiers |
| ABS | 760 | Brakes and stability: VIN, payload package, tire size, wheelbase, steering gear, suspension, driveline, trailer backup assist | 9 | 51 | 4 | 20 | ABS (2015-2017) |
| SCME | 776 | Heated and cooled seats: heat and cool setpoints, blower voltages | 8 | 25 | 8 | 25 | SCME |
| DSP | 783 | Audio DSP amplifier (2018 on): chimes, EQ selection, speaker sets | 3 | 8 | 0 | 0 | none: DSP (2018+) only |
| TRM | 791 | Trailer module: lamp outage and LED fault handling, trailer perimeter alarm | 2 | 4 | 2 | 4 | TRM |
| FCDIM | 7A5 | Front display interface (basic SYNC with 4 inch display): reverse camera enable | 1 | 1 | 1 | 1 | FCDIM, only with the basic 4 inch SYNC display |
| FCIM | 7A7 | Front controls: climate and heated seat settings, region, start/stop, snow plow | 8 | 18 | 8 | 18 | FCIM; field 7A7-01-04 row 17 is 2015-2017 only, row 18 is 2018-2019 |
| IPMB | 7B1 | Camera and park assist video: camera types, 360 camera, park assist display, overlays | 5 | 46 | 5 | 17 | IPMB (states no years); IPMB-old states 2018 |
| SODL | 7C4 | Blind spot radar, driver side: BLIS and cross traffic ranges, timing, blockage detection | 15 | 44 | 15 | 41 | SODL SODR |
| SODR | 7C6 | Blind spot radar, passenger side: the SODL SODR sheet title gives one map for both | 15 | 44 | 15 | 41 | SODL SODR |
| APIM | 7D0 | SYNC head unit: features, vehicle and body style, navigation, climate screens, wheel ticks, tire circumference, track and wheelbase | 21 | 442 | 21 | 172 | one of APIM Sync 1, APIM Sync 2 or APIM Sync 3, by the truck's SYNC generation. Ford's factory file gives APIM HP5T-14G371-BAG with SYNC 3 block lengths, so APIM Sync 3 |

SCMH (713) has no rows: the SCMGSCMH title names it, but every address on the sheet is 712. Blocks with no fields are named only by blank-mask rows or whole-block examples:

| Module | Blocks with no field layout |
|---|---|
| IPC | 720-05-02, 720-06-02 |
| BCM | 726-30-02, 726-51-02, 726-51-03, 726-51-04, 726-51-05, 726-52-02, 726-52-03, 726-52-04, 726-52-05, 726-53-02, 726-53-03, 726-53-04, 726-53-05, 726-54-02, 726-54-03, 726-54-04, 726-54-05 |
| ACM | 727-05-02, 727-06-02, 727-06-03, 727-06-04, 727-07-01, 727-07-02, 727-07-03, 727-07-04, 727-08-02, 727-08-03, 727-08-04, 727-08-05, 727-08-06 |
| DDM | 740-01-01, 740-01-02, 740-01-03, 740-01-04, 740-01-05, 740-02-01, 740-02-02 |
| PDM | 741-01-01, 741-01-02, 741-01-03, 741-01-04, 741-01-05, 741-02-01, 741-02-02 |
| DSM | 744-01-01, 744-02-01, 744-03-01, 744-03-02, 744-04-01, 744-05-01, 744-06-01, 744-07-01, 744-08-01, 744-09-01, 744-10-01, 744-11-01 |
| ABS | 760-01-02, 760-01-03, 760-01-04 |

## Sheets

| Sheet | Layout | Status | Replaced by | Years | Variant | Rows | Parsed | Unparsed |
|---|---|---|---|---|---|---|---|---|
| Common | recipes | current |  |  |  | 121 | 121 | 0 |
| APIM-Old2 | field_table | superseded | APIM Sync 3 |  | SYNC 3 v2.x and v3.0 | 873 | 873 | 0 |
| ABS (2015-2017) | field_table | current |  | 2015-2017 |  | 39 | 39 | 0 |
| ABS (2018-2019) | field_table | current |  | 2018-2019 |  | 85 | 85 | 0 |
| ACM (2015-17) | field_table | superseded | ACM 2015-17 | 2015-2017 |  | 148 | 148 | 0 |
| ACM 2015-17 | field_table | current |  | 2015-2017 |  | 260 | 260 | 0 |
| ACM 2018-20 | field_table | current |  | 2018-2020 |  | 157 | 157 | 0 |
| APIM Sync 1 | field_table | current |  |  | SYNC 1.0/1.1 | 48 | 48 | 0 |
| APIM Sync 2 | field_table | current |  |  | SYNC 2 | 368 | 368 | 0 |
| APIM Sync 3 | field_table | current |  |  | SYNC 3.0 thru 3.4 | 1474 | 1474 | 0 |
| BCM (JU5T) | field_table | current |  |  | JU5T BCM | 651 | 651 | 0 |
| ACM (2018+) | field_table | superseded | ACM 2018-20 | 2018-on |  | 125 | 125 | 0 |
| APIM Sync 3 - 2-27-22 | field_table | superseded | APIM Sync 3 |  | SYNC 3.0 thru 3.4 | 950 | 950 | 0 |
| BCM (BdyCM)-old | field_table | superseded | BCM (JU5T) |  |  | 574 | 574 | 0 |
| DDMPDM | field_table | current |  |  |  | 168 | 168 | 0 |
| DSM | field_table | current |  |  |  | 13 | 13 | 0 |
| DSP (2018+) | field_table | current |  | 2018-on |  | 57 | 57 | 0 |
| FCDIM | field_table | current |  |  | Basic Sync with 4 inch display | 3 | 3 | 0 |
| FCIM | field_table | current |  |  |  | 26 | 26 | 0 |
| HSWM | field_table | current |  |  |  | 19 | 19 | 0 |
| IPMA (2015-20) | field_table | current |  | 2015-2020 |  | 419 | 419 | 0 |
| IPMB | field_table | current |  |  |  | 93 | 88 | 5 |
| IPC | field_table | current |  |  |  | 446 | 446 | 0 |
| HSWM - Old | field_table | superseded | HSWM |  |  | 21 | 21 | 0 |
| PAM (2015-20) | field_table | current |  | 2015-2020 |  | 244 | 244 | 0 |
| APIM-old | field_table | superseded | APIM Sync 3 |  | SYNC 3 v1.0 | 75 | 75 | 0 |
| IPC-old2 | field_table | superseded | IPC |  |  | 100 | 100 | 0 |
| IPMA (2015-17) - old | field_table | superseded | IPMA (2015-20) | 2015-2017 |  | 359 | 359 | 0 |
| IPMB - old | field_table | superseded | IPMB |  |  | 93 | 88 | 5 |
| IPMB-old | field_table | superseded | IPMB | 2018 |  | 59 | 59 | 0 |
| IPC-old | field_table | superseded | IPC |  |  | 87 | 87 | 0 |
| APIM-Backup | field_table | superseded | APIM Sync 3 |  | SYNC 3 | 72 | 72 | 0 |
| PAM-old | field_table | superseded | PAM (2015-20) |  |  | 124 | 124 | 0 |
| PSCM | field_table | current |  |  |  | 19 | 19 | 0 |
| RCM | field_table | current |  |  |  | 169 | 169 | 0 |
| SCCM | field_table | current |  |  |  | 133 | 133 | 0 |
| SCME | field_table | current |  |  |  | 30 | 30 | 0 |
| Add NAV to 2015s | procedure | current |  | 2015 |  | 10 | 10 | 0 |
| SCMGSCMH | field_table | current |  |  |  | 68 | 68 | 0 |
| SODL SODR | field_table | current |  |  |  | 82 | 82 | 0 |
| SODLSODR-old | field_table | superseded | SODL SODR |  |  | 14 | 14 | 0 |
| TCU-J | field_table | current |  |  | TCU J-series | 154 | 152 | 2 |
| TCU-K | field_table | current |  |  | TCU K-series | 337 | 324 | 13 |
| TRM | field_table | current |  |  |  | 6 | 6 | 0 |
| TCU-2018 | field_table | current |  | 2018 |  | 77 | 77 | 0 |
| Add NAV to 2015s - old | procedure | superseded | Add NAV to 2015s | 2015 |  | 12 | 12 | 0 |
| APIM-New | field_table | superseded | APIM Sync 3 |  | SYNC 3 | 51 | 51 | 0 |
| IPC-Newer | field_table | superseded | IPC |  |  | 50 | 50 | 0 |
| Tire Size Values | tire_sizes | current |  |  |  | 32 | 32 | 0 |
| Powerpont Timeout | lookup | current |  |  |  | 22 | 22 | 0 |
| Headlights-Draft | recipes | superseded | Common |  |  | 29 | 19 | 10 |
| BVNI BAPI | side_by_side_field_tables | current |  |  |  | 68 | 68 | 0 |
| Country Codes | lookup | current |  |  |  | 246 | 246 | 0 |
| BVNI BAPI (1) | side_by_side_field_tables | superseded | BVNI BAPI |  |  | 67 | 67 | 0 |
| Country Codes (1) | lookup | superseded | Country Codes |  |  | 246 | 246 | 0 |

## Highlighted rows

The sheets mark some rows by colour, and two sheets say what the colour means. The importer records the highlight on the field.

| Sheet, row | Block | Mask | Highlight | Field | Meaning stated on the sheet |
|---|---|---|---|---|---|
| IPC r158 | 720-02-01 | `xxx* xxxx xxxx` | red text | LDW Off TT (LOT), Low Washer Fluid (LWF), Brazil Cold Start Reservoir  | IPC row 1: red means it will not work on F-150s because of firmware restrictions |
| IPC r389 | 720-07-02 | `*xxx xxxx xxxx` | red text | Rear Camera Feature (RCF), Rear Camera Delay (RCD),  Rear Camera Visua | IPC row 1: red means it will not work on F-150s because of firmware restrictions |
| IPC r398 | 720-07-02 | `x*xx xxxx xxxx` | red text | ManRegen (MR), Trailer Lighting Status (TLS), Off Road Screen (ORS), F | IPC row 1: red means it will not work on F-150s because of firmware restrictions |
| BCM (JU5T) r174 | 726-22-02 | `xxxx x*xx xxxx` | red text | Slave Exists SCL (Steering Column Lock) Cfg DO NOT CHANGE THIS or your | the row itself says DO NOT CHANGE THIS |
| BCM (BdyCM)-old r162 | 726-22-02 | `xxxx x*xx xxxx` | red fill | Slave Exists SCL (Steering Column Lock) Cfg | not stated |
| SCME r15 | 776-04-01 | `**** **xx xxxx` | yellow fill | Low Cool Set Point Values Back/Cushion Blower Voltage Level | SCME row 1: yellow means the row did not map out correctly |
| SCME r18 | 776-05-01 | `**** **xx xxxx` | yellow fill | Medium Cool Set Point Values Back/Cushion Blower Voltage Level | SCME row 1: yellow means the row did not map out correctly |
| SCME r21 | 776-06-01 | `**** **xx xxxx` | yellow fill | High Cool Set Point Values Back/Cushion Blower Voltage Level | SCME row 1: yellow means the row did not map out correctly |
| SCME r24 | 776-07-01 | `**** xxxx xxxx` | yellow fill | Blower Voltage Control Values Blower Motor Control Voltage Max | SCME row 1: yellow means the row did not map out correctly |

## Conflicts between superseded and current sheets

Each field on a superseded sheet is compared with the defined fields of the sheet that replaces it, in the same block. A layout conflict is two masks whose nibbles overlap but differ. A meaning conflict is the same value with meanings that disagree: opposite states (enabled against disabled, present against absent, with "not" handled), different numbers, or wording that shares too few words after abbreviations are allowed for. Placeholders such as Reserved or Unknown never conflict. Both fields of a conflict are marked conflicting and point at each other.

The meaning test is a heuristic. Rewordings it still flags include "U.S." against "United States", "present" against "Used", and windshield against windscreen; renamed feature lists (APIM) show as meaning conflicts even when only the abbreviations changed. Read a meaning conflict as "check both rows", not as proof the values moved.

| Superseded sheet | Current sheet | Field pairs in layout conflict | Field pairs in meaning conflict |
|---|---|---|---|
| ACM (2015-17) | ACM 2015-17 | 4 | 1 |
| ACM (2018+) | ACM 2018-20 | 3 | 5 |
| APIM Sync 3 - 2-27-22 | APIM Sync 3 | 12 | 16 |
| APIM-Old2 | APIM Sync 3 | 13 | 23 |
| BCM (BdyCM)-old | BCM (JU5T) | 7 | 6 |
| IPC-old | IPC | 0 | 4 |
| IPC-old2 | IPC | 0 | 4 |
| IPMA (2015-17) - old | IPMA (2015-20) | 3 | 3 |
| IPMB-old | IPMB | 0 | 2 |
| PAM-old | PAM (2015-20) | 4 | 1 |

Each row below is one superseded field against one current field. Values differing counts the values whose meanings disagree; the example shows the first.

| Superseded sheet, row | Current sheet, row | Block | Superseded mask | Kind | Values differing | Example |
|---|---|---|---|---|---|---|
| IPMA (2015-17) - old r52 | IPMA (2015-20) r71 | 706-01-02 | `xx*x xxxx` | meaning | 1 | 4: "with wheelhouse heights" against "Use Wheelhouse Heights" |
| IPMA (2015-17) - old r209 | IPMA (2015-20) r234 | 706-03-01 | `*xxx xxxx xx` | meaning | 8 | 0: "AFR Full, AFI Off" against "AHB Full, AFI Off" |
| IPMA (2015-17) - old r214 | IPMA (2015-20) r239 | 706-03-01 | `x*xx xxxx xx` | layout |  | nibbles [1] against [1, 2, 3] |
| IPMA (2015-17) - old r219 | IPMA (2015-20) r239 | 706-03-01 | `xx*x xxxx xx` | layout |  | nibbles [2] against [1, 2, 3] |
| IPMA (2015-17) - old r224 | IPMA (2015-20) r239 | 706-03-01 | `xxx* xxxx xx` | layout |  | nibbles [3] against [1, 2, 3] |
| IPMA (2015-17) - old r225 | IPMA (2015-20) r282 | 706-03-01 | `xxxx *xxx xx` | meaning | 8 | 0: "DFR Full, DFI Off" against "DAS Full, DFI Off" |
| IPC-old2 r7 | IPC r29 | 720-01-01 | `xxx* xxxx xxxx` | meaning | 16 | 0: "AHB disabled, AHB absent, AD absent, AL absent" against "AHC disabled, AHB disabled, AD disabled, AC disabled" |
| IPC-old r7 | IPC r29 | 720-01-01 | `xxx* xxxx xxxx` | meaning | 16 | 0: "AHB disabled, AHB absent, AD absent, AL absent" against "AHC disabled, AHB disabled, AD disabled, AC disabled" |
| IPC-old2 r28 | IPC r117 | 720-01-02 | `xxxx *xxx` | meaning | 2 | 5: "Coll Warning enabled & fog lamp indicator enabled" against "FCW FCW, FFV disabled, FF enabled" |
| IPC-old r28 | IPC r117 | 720-01-02 | `xxxx *xxx` | meaning | 2 | 5: "Coll Warning enabled & fog lamp indicator enabled" against "FCW FCW, FFV disabled, FF enabled" |
| IPC-old2 r63 | IPC r252 | 720-03-01 | `*xxx xxxx` | meaning | 4 | 6: "BLIS & Headlamp Indicator enabled" against "SBW disabled, SD enabled, SPLT enabled, SC North America" |
| IPC-old r54 | IPC r252 | 720-03-01 | `*xxx xxxx` | meaning | 4 | 6: "BLIS & Headlamp Indicator enabled" against "SBW disabled, SD enabled, SPLT enabled, SC North America" |
| IPC-old2 r74 | IPC r296 | 720-04-01 | `xx*x xxxx xxxx` | meaning | 2 | 4: "TBC Gain enabled & TPMS Specified Value disabled" against "TPMS disabled, TBC enabled" |
| IPC-old r64 | IPC r296 | 720-04-01 | `xx*x xxxx xxxx` | meaning | 2 | 4: "TBC Gain enabled & TPMS Specified Value disabled" against "TPMS disabled, TBC enabled" |
| BCM (BdyCM)-old r18 | BCM (JU5T) r22 | 726-03-01 | `x*xx` | meaning | 2 | 0: "enabled" against "Build" |
| BCM (BdyCM)-old r56 | BCM (JU5T) r66 | 726-12-01 | `x*** xxxx xxxx` | layout |  | nibbles [1, 2, 3] against [0, 1, 2, 3] |
| BCM (BdyCM)-old r217 | BCM (JU5T) r232 | 726-26-01 | `xxx* xxxx xxxx` | meaning | 1 | 0: "15 seconds delay turning on headlamps when dark" against "Slow_FNA (Autolamp Only)" |
| BCM (BdyCM)-old r248 | BCM (JU5T) r260 | 726-28-02 | `xxxx x*xx xxxx` | meaning | 2 | 1: "enable" against "Inhibit" |
| BCM (BdyCM)-old r252 | BCM (JU5T) r264 | 726-29-01 | `x*xx xxxx xxxx` | layout |  | nibbles [1] against [0, 1] |
| BCM (BdyCM)-old r254 | BCM (JU5T) r266 | 726-29-01 | `xxxx x*xx xxxx` | layout |  | nibbles [5] against [4, 5] |
| BCM (BdyCM)-old r268 | BCM (JU5T) r282 | 726-31-01 | `xxxx x*xx xxxx` | layout |  | nibbles [5] against [5, 9] |
| BCM (BdyCM)-old r280 | BCM (JU5T) r294 | 726-32-02 | `xx** xxxx xxxx` | layout |  | nibbles [2, 3] against [0, 1, 2, 3] |
| BCM (BdyCM)-old r281 | BCM (JU5T) r295 | 726-32-02 | `xxxx xx** xxxx` | layout |  | nibbles [6, 7] against [4, 5, 6, 7] |
| BCM (BdyCM)-old r282 | BCM (JU5T) r296 | 726-32-02 | `xxxx xxxx x*xx` | layout |  | nibbles [9] against [8, 9] |
| BCM (BdyCM)-old r403 | BCM (JU5T) r433 | 726-47-01 | `xxxx xxxx x*xx` | meaning | 1 | 1: "present" against "Used" |
| BCM (BdyCM)-old r404 | BCM (JU5T) r434 | 726-47-02 | `x*xx xxxx xxxx` | meaning | 1 | 1: "used" against "Present" |
| BCM (BdyCM)-old r548 | BCM (JU5T) r617 | 726-70-01 | `x*xx xxxx xxxx` | meaning | 2 | 0: "enabled" against "Disabled" |
| ACM (2015-17) r57 | ACM 2015-17 r59 | 727-01-01 | `xxxx xx*x xxxx` | layout |  | nibbles [6] against [6, 7] |
| ACM (2015-17) r62 | ACM 2015-17 r59 | 727-01-01 | `xxxx xx*x xxxx` | layout |  | nibbles [6] against [6, 7] |
| ACM (2015-17) r67 | ACM 2015-17 r59 | 727-01-01 | `xxxx xxx* xxxx` | layout |  | nibbles [7] against [6, 7] |
| ACM (2018+) r56 | ACM 2018-20 r55 | 727-01-01 | `xxxx xx*x xxxx` | meaning | 4 | 0: "Mono Subwoofer" against "Reserved, PS Not Available, ODL Disabled" |
| ACM (2018+) r64 | ACM 2018-20 r61 | 727-01-01 | `xxxx xxxx *xxx` | meaning | 16 | 0: "CCC not present, AAM not present, Convertible non-convertibl" against "CC Check for Open, AAM Not Present, non-Convertible, Chimes " |
| ACM (2015-17) r82 | ACM 2015-17 r201 | 727-01-02 | `x*xx xxxx xxxx` | layout |  | nibbles [1] against [0, 1] |
| ACM (2018+) r82 | ACM 2018-20 r80 | 727-01-02 | `x*xx xxxx xxxx` | layout |  | nibbles [1] against [0, 1] |
| ACM (2018+) r84 | ACM 2018-20 r89 | 727-01-02 | `xx*x xxxx xxxx` | meaning | 16 | 0: "LFM no mixing & CFM no mixing" against "LF: No Mixing, CF: No Mixing" |
| ACM (2018+) r93 | ACM 2018-20 r98 | 727-01-02 | `xxx* xxxx xxxx` | meaning | 16 | 0: "RFM no mixing, RM no mixing" against "RF: No Mixing, Rear: No Mixing" |
| ACM (2018+) r120 | ACM 2018-20 r128 | 727-02-01 | `**xx` | layout |  | nibbles [0, 1] against [0, 1, 2, 3] |
| ACM (2018+) r121 | ACM 2018-20 r130 | 727-03-01 | `**xx` | layout |  | nibbles [0, 1] against [0, 1, 2, 3] |
| ACM (2015-17) r121 | ACM 2015-17 r241 | 727-04-01 | `xxx* xxxx xxxx` | meaning | 1 | 1: "U.S." against "United States" |
| ACM (2018+) r123 | ACM 2018-20 r138 | 727-04-01 | `xxx* xxxx xxxx` | meaning | 1 | 1: "U.S." against "United States" |
| PAM-old r51 | PAM (2015-20) r91 | 736-02-01 | `xxxx x*xx xx` | meaning | 1 | 7: "US40" against "US47" |
| PAM-old r52 | PAM (2015-20) r102 | 736-03-01 | `x*xx xxxx xx` | layout |  | nibbles [1] against [0, 1] |
| PAM-old r57 | PAM (2015-20) r111 | 736-03-01 | `xxx* xxxx xx` | layout |  | nibbles [3] against [2, 3] |
| PAM-old r60 | PAM (2015-20) r127 | 736-03-01 | `xxxx xx*x xx` | layout |  | nibbles [6] against [6, 7] |
| PAM-old r64 | PAM (2015-20) r145 | 736-04-01 | `x*xx xxxx xx` | layout |  | nibbles [1] against [0, 1] |
| IPMB-old r19 | IPMB r21 | 7B1-01-01 | `xx*x xxxx xxxx` | meaning | 2 | 2: "8Channel" against "4 Channel" |
| IPMB-old r21 | IPMB r26 | 7B1-01-01 | `xxx *xxx xxxx` | meaning | 2 | 0: "camera" against "Disabled" |
| APIM-Old2 r97 | APIM Sync 3 r161 | 7D0-01-01 | `xxxx x*xx xxxx` | meaning | 16 | 0: "Fader in Sound Menu, AAP AII Enabled, AM Universal, IT Key" against "Fader in Sound Menu, AAPM Mode Enabled, BMTS Universal Audio" |
| APIM-Old2 r106 | APIM Sync 3 r171 | 7D0-01-01 | `xxxx xx*x xxxx` | meaning | 16 | 0: "TT single & VDL: LHD & WOW not present & TMC disable" against "TT Single, VDL: LHD, WS Not Present, TMC Disabled" |
| APIM-Old2 r124 | APIM Sync 3 r190 | 7D0-01-01 | `xxxx xxxx *xxx` | meaning | 16 | 0: "ICAN Off, SAC Disabled, My Temp Not Available, Non RDS Marke" against "I-CAN Diag. Off, Smart Auto Disabled, My Temp Not Available," |
| APIM-Old2 r133 | APIM Sync 3 r199 | 7D0-01-01 | `xxxx xxxx x*xx` | meaning | 16 | 0: "RCC Not Available, HSW Not Available, Heated/Cooled Seats No" against "Rear Climate Not Available, HSW Not Available (or Hard Butto" |
| APIM Sync 3 - 2-27-22 r100 | APIM Sync 3 r161 | 7D0-01-01 | `xxxx x*xx xx--` | meaning | 16 | 0: "Fader in Sound Menu, AAP Mode Aux Input Enabled, Universal A" against "Fader in Sound Menu, AAPM Mode Enabled, BMTS Universal Audio" |
| APIM Sync 3 - 2-27-22 r137 | APIM Sync 3 r199 | 7D0-01-01 | `xxxx xxxx x*--` | meaning | 14 | 0: "Rear Climate Not Available, HSW Not Available, Heated/Cooled" against "Rear Climate Not Available, HSW Not Available (or Hard Butto" |
| APIM-Old2 r143 | APIM Sync 3 r209 | 7D0-01-02 | `*xxx xxxx xxxx` | meaning | 9 | 0: "Ford, Not HEV, Microphone 2 Disabled" against "B Ford, Not a Hybrid (HEV) Vehicle, USBOSTD Enabled" |
| APIM-Old2 r152 | APIM Sync 3 r218 | 7D0-01-02 | `x*xx xxxx xxxx` | meaning | 9 | 0: "USB2 Disabled, NAV Disabled, Rear EFP Disabled" against "Navigation Application Disabled, Rear EFP Not Available" |
| APIM-Old2 r162 | APIM Sync 3 r227 | 7D0-01-02 | `xx*x xxxx xxxx` | meaning | 16 | 0: "SD Slot Present, SLHMI Enabled, Non-SSV, Automatic" against "Speed Limit in HMI Enabled, Non-SSV, Automatic" |
| APIM-Old2 r216 | APIM Sync 3 r281 | 7D0-01-02 | `xxxx xxxx *xxx` | meaning | 2 | 9: "rear manual with air flow mode" against "CGEAV 1.3, Heated Windshield Disabled, Rear Climate Manual w" |
| APIM-Old2 r217 | APIM Sync 3 r290 | 7D0-01-02 | `xxxx xxxx x*xx` | meaning | 2 | A: "MCS disabled & TL enabled" against "Travel Link Enabled, Nav Repeater Current, Multi-Contour Sea" |
| APIM-Old2 r218 | APIM Sync 3 r281 | 7D0-01-02 | `xxxx xxxx *xxx` | meaning | 12 | 0: "CGEA Ver. 1.2/C1MCA, HW Disabled, RCT Manual w/o Air Flow Mo" against "CGEAV 1.2/C1MCA, Heated Windshield Disabled, Rear Climate Ma" |
| APIM Sync 3 - 2-27-22 r147 | APIM Sync 3 r209 | 7D0-01-02 | `*xxx xxxx xx--` | meaning | 9 | 0: "Ford, Not HEV, Microphone 2 Disabled" against "B Ford, Not a Hybrid (HEV) Vehicle, USBOSTD Enabled" |
| APIM Sync 3 - 2-27-22 r156 | APIM Sync 3 r218 | 7D0-01-02 | `x*xx xxxx xx--` | meaning | 6 | 0: "USB2 Disabled, Navigation Disabled, Rear EFP Disabled" against "Navigation Application Disabled, Rear EFP Not Available" |
| APIM-Old2 r238 | APIM Sync 3 r303 | 7D0-02-01 | `xxxx **xx xxxx` | meaning | 5 | 00: "Ford/Lincoln" against "Default/not programmed" |
| APIM-Old2 r267 | APIM Sync 3 r350 | 7D0-02-01 | `xxxx xx** xxxx` | meaning | 2 | 0B: "NEW STYLE Hatchback (Focus 2019)" against "Focus – PDC Focus" |
| APIM-Old2 r285 | APIM Sync 3 r379 | 7D0-02-01 | `xxxx xxxx x*xx` | meaning | 16 | 0: "B299 Strategy Not Available, DAFVC Not Available, HSA Off, E" against "B299 Strategy Not Available, DAFVCSV Not Available, Hill Sta" |
| APIM Sync 3 - 2-27-22 r240 | APIM Sync 3 r303 | 7D0-02-01 | `xxxx **xx xx--` | meaning | 7 | 00: "Ford/Lincoln" against "Default/not programmed" |
| APIM Sync 3 - 2-27-22 r285 | APIM Sync 3 r350 | 7D0-02-01 | `xxxx xx** xx--` | meaning | 5 | 01: "Sedan (Mondeo)" against "Sedan – PDC Car" |
| APIM-Old2 r294 | APIM Sync 3 r389 | 7D0-02-02 | `*xxx xxxx xxxx` | meaning | 12 | 0: "ESP FoE, MCENTR Off, LB Navigation and Media" against "ESP Hard Button Timer FoE, Message Center HMI Off, List Brow" |
| APIM-Old2 r305 | APIM Sync 3 r416 | 7D0-02-02 | `xxx* xxxx xxxx` | meaning | 1 | 0: "RD enabled & TBA disabled" against "Hazard Spot Not Available, MyKey Not Available, TBA Not Avai" |
| APIM-Old2 r316 | APIM Sync 3 r434 | 7D0-02-02 | `xxxx x*xx xxxx` | meaning | 16 | 0: "CTB hard & TRG disabled & CHMSL disabled & Aux Camera disabl" against "MCSCTB Hard, TRG Disabled, CHMSL Disabled, Aux Camera Disabl" |
| APIM Sync 3 - 2-27-22 r322 | APIM Sync 3 r398 | 7D0-02-02 | `x*xx xxxx xx--` | meaning | 16 | 0: "Electronic Horizon Off, V363 Off, Outside Temp Display Off, " against "Electronic Horizon Off, V363 Off, OATHMI Off, FGHMI Off" |
| APIM Sync 3 - 2-27-22 r358 | APIM Sync 3 r434 | 7D0-02-02 | `xxxx x*xx xx--` | meaning | 16 | 0: "CTB Hard, TRG Disabled, CHMSL Disabled, Aux Camera Disabled" against "MCSCTB Hard, TRG Disabled, CHMSL Disabled, Aux Camera Disabl" |
| APIM Sync 3 - 2-27-22 r367 | APIM Sync 3 r443 | 7D0-02-02 | `xxxx xx*x xx--` | meaning | 1 | 8: "Mixed Mode Presets Turns Off Autostore" against "Autostore Disabled (Mixed Mode Presets), EH: MPP + Stubs, IC" |
| APIM-Old2 r334 | APIM Sync 3 r481 | 7D0-02-03 | `*xxx` | layout |  | nibbles [0] against [0, 1] |
| APIM-Old2 r343 | APIM Sync 3 r481 | 7D0-02-03 | `x*xx` | layout |  | nibbles [1] against [0, 1] |
| APIM-Old2 r348 | APIM Sync 3 r610 | 7D0-02-03 | `xxx*` | layout |  | nibbles [3] against [2, 3] |
| APIM Sync 3 - 2-27-22 r404 | APIM Sync 3 r481 | 7D0-02-03 | `*xxx xx` | layout |  | nibbles [0] against [0, 1] |
| APIM Sync 3 - 2-27-22 r413 | APIM Sync 3 r481 | 7D0-02-03 | `x*xx xx` | layout |  | nibbles [1] against [0, 1] |
| APIM-Old2 r350 | APIM Sync 3 r622 | 7D0-03-01 | `x*xx xxxx xxxx` | meaning | 2 | 1: "IP Mount (no heated windshield)" against "Instrument Panel (IP) Mount (Non Heated Windscreen)" |
| APIM-Old2 r352 | APIM Sync 3 r640 | 7D0-03-01 | `xxxx **xx xxxx` | meaning | 11 | 00: "Ford Classic (Blue Theme, Multi-colored Buttons)" against "Ford MY20 (6.5"/8" Screens)" |
| APIM-Old2 r373 | APIM Sync 3 r662 | 7D0-03-01 | `xxxx xxx* xxxx` | layout |  | nibbles [7] against [6, 7] |
| APIM Sync 3 - 2-27-22 r442 | APIM Sync 3 r629 | 7D0-03-01 | `xx** xxxx xx--` | meaning | 1 | 07: "CX482 (Kuga 2020 Mild Hybrid 3rd Gen)" against "CX482 (Escape/Kuga)" |
| APIM Sync 3 - 2-27-22 r451 | APIM Sync 3 r640 | 7D0-03-01 | `xxxx **xx xx--` | meaning | 10 | 00: "Ford Classic (Blue Theme, Multi-colored Buttons)" against "Ford MY20 (6.5"/8" Screens)" |
| APIM Sync 3 - 2-27-22 r474 | APIM Sync 3 r662 | 7D0-03-01 | `xxxx xxx* xx--` | layout |  | nibbles [7] against [6, 7] |
| APIM-Old2 r377 | APIM Sync 3 r675 | 7D0-04-01 | `*xxx xxxx xxxx` | layout |  | nibbles [0] against [0, 1] |
| APIM-Old2 r386 | APIM Sync 3 r675 | 7D0-04-01 | `x*xx xxxx xxxx` | layout |  | nibbles [1] against [0, 1] |
| APIM-Old2 r397 | APIM Sync 3 r684 | 7D0-04-01 | `xxxx xx** xxxx` | layout |  | nibbles [6, 7] against [6] |
| APIM-Old2 r397 | APIM Sync 3 r693 | 7D0-04-01 | `xxxx xx** xxxx` | layout |  | nibbles [6, 7] against [7] |
| APIM Sync 3 - 2-27-22 r481 | APIM Sync 3 r675 | 7D0-04-01 | `*xxx xxxx xx--` | layout |  | nibbles [0] against [0, 1] |
| APIM Sync 3 - 2-27-22 r490 | APIM Sync 3 r675 | 7D0-04-01 | `x*xx xxxx xx--` | layout |  | nibbles [1] against [0, 1] |
| APIM Sync 3 - 2-27-22 r506 | APIM Sync 3 r684 | 7D0-04-01 | `xxxx xx** xx--` | layout |  | nibbles [6, 7] against [6] |
| APIM Sync 3 - 2-27-22 r506 | APIM Sync 3 r693 | 7D0-04-01 | `xxxx xx** xx--` | layout |  | nibbles [6, 7] against [7] |
| APIM-Old2 r450 | APIM Sync 3 r710 | 7D0-04-02 | `xx** xx` | meaning | 1 | 07: "Rear/Front PDC with APA (12 Sensors) (Active Park + Parallel" against "Rear/Front PDC with APA (12 Sensors) (APA + SAAP + PPA + POA" |
| APIM Sync 3 - 2-27-22 r529 | APIM Sync 3 r710 | 7D0-04-02 | `xx** xx` | meaning | 1 | 0B: "Advanced Active Park System (AAPS) (12 Sensors) (APA + SAAP " against "FAPA (12 Sensors) (APA + SAAP + PPA + POA)" |
| APIM-Old2 r483 | APIM Sync 3 r752 | 7D0-07-01 | `xxx* xxxx xxxx` | layout |  | nibbles [3] against [2, 3] |
| APIM-Old2 r485 | APIM Sync 3 r754 | 7D0-07-01 | `xxxx xxx* xxxx` | layout |  | nibbles [7] against [6, 7] |
| APIM-Old2 r486 | APIM Sync 3 r755 | 7D0-07-01 | `xxxx xxxx x*xx` | layout |  | nibbles [9] against [8, 9] |
| APIM-Old2 r550 | APIM Sync 3 r823 | 7D0-08-01 | `xxxx xx*x xxxx` | layout |  | nibbles [6] against [6, 7] |
| APIM-Old2 r555 | APIM Sync 3 r823 | 7D0-08-01 | `xxxx xx** xxxx` | meaning | 24 | 00: "PL disabled, EV legacy, PT none" against "Icons Legacy, TCUR Disabled, EMCS Disabled, PL Disabled, EVT" |
| APIM Sync 3 - 2-27-22 r649 | APIM Sync 3 r823 | 7D0-08-01 | `xxxx xx*x xx--` | layout |  | nibbles [6] against [6, 7] |
| APIM Sync 3 - 2-27-22 r654 | APIM Sync 3 r823 | 7D0-08-01 | `xxxx xx** xx--` | meaning | 24 | 00: "PL Disabled, EV legacy, PT None" against "Icons Legacy, TCUR Disabled, EMCS Disabled, PL Disabled, EVT" |
| APIM-Old2 r635 | APIM Sync 3 r1137 | 7D0-08-02 | `xxxx xx*x xxxx` | meaning | 3 | 8: "5 Presets Per Page" against "NMMPPP 10 Presets Per Page, PVS Disable, BO Disable" |
| APIM Sync 3 - 2-27-22 r735 | APIM Sync 3 r1137 | 7D0-08-02 | `xxxx xx*x xx--` | meaning | 3 | 8: "5 Presets Per Page" against "NMMPPP 10 Presets Per Page, PVS Disable, BO Disable" |
| APIM-Old2 r786 | APIM Sync 3 r1304 | 7D0-09-02 | `xxxx xxx* xxxx` | meaning | 8 | 0: "HDC disabled, RBA disabled, RBCF disabled" against "HDC Disabled, LMSI Disabled, RBCF Disabled" |
| APIM Sync 3 - 2-27-22 r888 | APIM Sync 3 r1304 | 7D0-09-02 | `xxxx xxx* xx--` | meaning | 8 | 0: "HDC Disabled, RBA Disabled, RBCF Disabled" against "HDC Disabled, LMSI Disabled, RBCF Disabled" |
| APIM-Old2 r810 | APIM Sync 3 r1329 | 7D0-09-03 | `*xxx xxxx xxxx` | layout |  | nibbles [0] against [0, 1] |
| APIM-Old2 r815 | APIM Sync 3 r1329 | 7D0-09-03 | `**xx xxxx xxxx` | meaning | 32 | 00: "LANAL disabled (Alert menu not displayed), KF Intelligent Ac" against "PL Disabled, LANCAPA Disabled (Aid), LANCAPA Disabled (Alert" |
| APIM Sync 3 - 2-27-22 r913 | APIM Sync 3 r1329 | 7D0-09-03 | `*xxx xxxx xx--` | layout |  | nibbles [0] against [0, 1] |
| APIM Sync 3 - 2-27-22 r918 | APIM Sync 3 r1329 | 7D0-09-03 | `**xx xxxx xx--` | meaning | 32 | 00: "LANAL Disabled (Alert menu not displayed), KF Intelligent Ac" against "PL Disabled, LANCAPA Disabled (Aid), LANCAPA Disabled (Alert" |
| APIM Sync 3 - 2-27-22 r970 | APIM Sync 3 r1478 | 7D0-09-04 | `**** **** **--` | layout |  | nibbles [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] against [0, 1, 2, 3, 4, 5, 6, 7] |
| APIM Sync 3 - 2-27-22 r970 | APIM Sync 3 r1480 | 7D0-09-04 | `**** **** **--` | layout |  | nibbles [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] against [8] |
| APIM Sync 3 - 2-27-22 r970 | APIM Sync 3 r1489 | 7D0-09-04 | `**** **** **--` | layout |  | nibbles [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] against [9] |

## Unparsed residue

| Sheet | Row | Cells | Reason |
|---|---|---|---|
| IPMB | 76 | 7B1-02-02 / Reserved | address with no mask after it |
| IPMB | 78 | 7B1-03-01 / DTC Suppression | address with no mask after it |
| IPMB | 79 | 7B1-03-02 / DTC Suppression | address with no mask after it |
| IPMB | 100 | 7B1-06-xx / xxxx / xxxx / xxxx / Focal Center and Homography Calibrations | block range heading (address ends in -xx) with an all-x mask; no field layout |
| IPMB | 102 | 7B1-07-xx / xxxx / xxxx / xxxx / Focal Center and Homography Calibrations | block range heading (address ends in -xx) with an all-x mask; no field layout |
| IPMB - old | 76 | 7B1-02-02 / Reserved | address with no mask after it |
| IPMB - old | 78 | 7B1-03-01 / DTC Suppression | address with no mask after it |
| IPMB - old | 79 | 7B1-03-02 / DTC Suppression | address with no mask after it |
| IPMB - old | 100 | 7B1-06-xx / xxxx / xxxx / xxxx / Focal Center and Homography Calibrations | block range heading (address ends in -xx) with an all-x mask; no field layout |
| IPMB - old | 102 | 7B1-07-xx / xxxx / xxxx / xxxx / Focal Center and Homography Calibrations | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-J | 111 | 754-03-xx / xxxx / xxxx / xx-- / Alert Configuration: (Vehicle Type Dependant) | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-J | 139 | 754-04-xx / xxxx / xxxx / xx-- / Fleet Alert Configuration: | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 115 | 754-03-xx / xxxx / xxxx / xx-- / Alert Configuration: (Vehicle Type Dependant) | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 143 | 754-04-xx / xxxx / xxxx / xx-- / Fleet Alert Configuration: | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 164 | 754-05-xx / xxxx / xxxx / xx-- / ABS Event Begin Alert | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 190 | 754-06-xx / xxxx / xxxx / xx-- / CCS Update Alert | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 224 | 754-07-xx / xxxx / xxxx / xx-- / Test Registration Timer (sec) | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 259 | 754-08-xx / xxxx / xxxx / xx-- / Vehicle Connectivity 1 META bS Allow | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 301 | 754-09-xx / xxxx / xxxx / xx-- / WIFI Chipset Configuration 2 | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 304 | 754-10-xx / xxxx / xxxx / xx-- / Country Code | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 307 | 754-11-xx / xxxx / xxxx / xx-- / OnBoard Sync Timeout | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 325 | 754-12-xx / xxxx / xxxx / xx-- / Government Server URL | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 328 | 754-13-xx / xxxx / xxxx / xx-- / Government Server User Name | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 332 | 754-14-xx / xxxx / xxxx / xx-- / xEV Data Monitoring Alert | block range heading (address ends in -xx) with an all-x mask; no field layout |
| TCU-K | 355 | 754-17-xx / xxxx / xxxx / xx-- / WIFI Chipset Configuration 7 (km) | block range heading (address ends in -xx) with an all-x mask; no field layout |
| Headlights-Draft | 2 | LED / Halogen / Aftermarket LEDs | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 3 | Front / Rear / Mirror / Front / Rear / Mirror / Front / Rear / Mirror | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 22 | LED / Halogen / Aftermarket LED | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 23 | Headlamp Switch Position / Headlamp Switch Position / Headlamp Switch Position | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 24 | Parking Lights / On / Parking Lights / On / Parking Lights / On | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 27 | M-1A / M-1A | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 28 | TL-1A / TL-1A | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 32 | Off / Parking Lights / On / Off / Parking Lights / On | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 33 | Turn-1A / Turn-2A / Turn-3A | photo grid label; the pictures it names are images, not text |
| Headlights-Draft | 34 | Turn-1B / Turn-2B / Turn-3B | photo grid label; the pictures it names are images, not text |

The block-range rows (`-xx`) are headings over several blocks whose layout the sheet does not give. The IPMB rows with no mask name a block and a purpose but no nibbles. The Headlights-Draft rows label photographs in the sheet; the pictures are not text.

## Tire size and axle ratio

The truck runs 35 inch tires on a 6 inch lift, the tire size has been set, and the speedometer reads 1-2 mph below GPS (decision 1). These are every field in the map that encodes tire size, wheel rotation or axle ratio. None has been read from the truck; the factory values for the VIN are decoded from Ford's factory as-built file.

| Module | Block | Mask | Field | Sheet, row | Values or note on the sheet |
|---|---|---|---|---|---|
| BCM | 726-12-01 | `**** xxxx xxxx` | Axle Ratio (hex) | BCM (JU5T) r66 | no values listed |
| BCM | 726-12-01 | `x*** xxxx xxxx` | Axle Ratio | BCM (BdyCM)-old r56 | 13B=3.15, 14B=3.31, 163=3.55, 175=3.73, 19A=4.10, 1C8=4.56 |
| BCM | 726-12-01 | `xxxx **** xxxx` | Tire Circumference (hex) | BCM (JU5T) r67 | "HEX=DECx1+100=Value (cm)x0.393701=Value (in)" |
| BCM | 726-12-01 | `xxxx ABCD xxxx` | Tire Circumference (for speedometer calibration) | BCM (BdyCM)-old r57 | changing it sets a PCM DTC and the wrench lamp on 2017s; rows 58-61 point to a calculation link, a PCM/TCM relearn for DTC P160A, and the Tire Size Values sheet |
| ABS | 760-02-01 | `xxxx *xxx xxxx` | Tire Size | ABS (2015-2017) r9 | 0=Reserved, 1=17/18, 2=20, 3=22, 4=SVT (LT315/70R17) |
| ABS | 760-02-01 | `xxxx xxxx *xxx` | Rear Axle | ABS (2018-2019) r14 | open or eLocker; 2018-2019 sheet only |
| PSCM | 730-01-01 | `xx** xxxx xxxx` | Tire Rolling Radius | PSCM r2 | no values or units listed |
| IPMA | 706-01-01 | `xxxx xx*x xxxx` | Wheel Size Config | IPMA (2015-20) r32 | 0=15in through 7=22in, rim diameter |
| APIM | 7D0-07-03 | `xx** xxxx xx--` | Wheel Ticks to Revolution Front | APIM Sync 3 r762 | no values listed |
| APIM | 7D0-07-03 | `xxxx **xx xx--` | Wheel Ticks to Revolution Rear | APIM Sync 3 r763 | no values listed |
| APIM | 7D0-07-03 | `xxxx xx** xx--` | Tire Circumference (cm) | APIM Sync 3 r764 | "HEX=DECx1+100=Value (cm) x0.393701=Value (in)" |
| APIM | 7D0-07-03 | `xxxx xxxx **--` | Distance from IP to Rear Axle (cm) | APIM Sync 3 r765, continued in 7D0-07-04 r767 | no values listed |
| APIM | 7D0-03-01 | `*xxx xxxx xx--` | Wheel Tick Frequency (WTF) | APIM Sync 3 r613 | 0=20ms (SYNC 3 default) to 6=80ms |
| APIM | 7D0-05-01 | several | Front Track, Rear Track, Wheel Base (inches) | APIM Sync 3 r721, r724, r727 | vehicle geometry for navigation |
| BCM | 726-40-01 | `xxxx **xx xxxx`, `xxxx xx** xxxx` | TPMS Placard Front and Rear Tire Pressure | BCM (JU5T) r365, r366 | placard pressures in hex; 726-08-01 enables TPMS |

The same APIM fields appear on the superseded APIM sheets (APIM-Old2 r491-494, APIM Sync 3 - 2-27-22 r588-591). The two Axle Ratio rows are a layout conflict only in width: both store the ratio times 100 in hex (163 hex is 355, so 3.55), the old sheet in three nibbles and JU5T in four with a leading 0.

### Reading the BCM tire value

The Tire Size Values sheet holds 30 values that owners calibrated with a GPS app (its row 1), all for BCM 726-12-01 nibbles 4-7. The sheet's formula does not fit those values as written: 0A7F is 2687, and 2687 + 100 = 2787 cm is not a tire. Read as millimetres, the same arithmetic fits: 2787 mm is the circumference of a 34.9 inch tire for the BFG KO2 35x12.5x20 row, the other 35 inch rows give 34.1 to 35.1 inches, and the factory 275/55R20 row (099E, 2462 + 100 = 2562 mm) matches that tire's 31.9 inch diameter within 1 percent. The formula looks copied from the APIM field, where one byte plus 100 in cm does fit (a 35 inch tire is about 279 cm, byte B3). Both readings are mine, from the sheet's numbers; neither is checked on a truck.

The correction does not depend on which reading holds. Speed shown is proportional to the circumference the module is told, so a speedometer that reads low has a value that is too small:

| Quantity | Value |
|---|---|
| new circumference | current circumference x (GPS speed / indicated speed) |
| example, 1.5 mph low at 60 mph indicated | factor 61.5 / 60 = 1.025 |
| from 0A7F, millimetre reading | (2687 + 100) x 1.025 - 100 = 2757, hex 0AC5 |
| from 0A7F, raw reading | 2687 x 1.025 = 2754, hex 0AC2 |

The two readings differ by 3 counts, about 0.1 percent. The truck's current value, which module was changed, and whether the ABS Tire Size class (no option above 22 inch rims or LT315/70R17) and the PSCM rolling radius still hold factory values are not read in this phase. The old BCM sheet's warning about PCM DTC P160A points at the PCM, which is out of scope (decision 2).

### Tire Size Values sheet

| Manufacturer | Model | Size | Mask | Value | Decimal | Note | Row |
|---|---|---|---|---|---|---|---|
| BFG | KO2 | 35x12.5x20 | `xxxx 0A7F xxxx` | 0A7F | 2687 |  | 4 |
| Nitto | Ridge Grapplers | 35x12.5x20 | `xxxx 0A57 xxxx` | 0A57 | 2647 |  | 5 |
| Toyo | Open Country A/T | 35x12.5x20 | `xxxx 0A8F xxxx` | 0A8F | 2703 |  | 6 |
| Falken | Wildpeak AT3W | 35x12.5x20 | `xxxx 0A3C xxxx` | 0A3C | 2620 |  | 7 |
| Toyo | Open Country MT | 35x12.5x18 | `xxxx 0A50 xxxx` | 0A50 | 2640 |  | 8 |
| Falken | WildPeak MTs | 35x12.50x18 | `xxxx 0A8F xxxx` | 0A8F | 2703 |  | 9 |
| Nitto | Ridge Grapplers | 35x11.5x20 | `xxxx 0A3D xxxx` | 0A3D | 2621 |  | 10 |
| Federal | Couragia | 37x12.5x20 | `xxxx 0B86 xxxx` | 0B86 | 2950 | Note: changed gearing from 3.55 to 4.56 | 11 |
| BFG | KO2 | 34x10.5x17 | `xxxx 09FF xxxx` | 09FF | 2559 | 17x7 (Dually) | 12 |
| Toyo | Open Country A/T II | 33x12.5x20 | `xxxx 09F4 xxxx` | 09F4 | 2548 |  | 13 |
| BFG | KO2 | 315/70/17 | `xxxx 0A68 xxxx` | 0A68 | 2664 |  | 14 |
| BFG | KO2 | 305/65/18 | `xxxx 0A21 xxxx` | 0A21 | 2593 |  | 15 |
| Falken | Wildpeak A/T3W | 295/70/18 | `xxxx 0A54 xxxx` | 0A54 | 2644 |  | 16 |
| Nitto | Ridge Grapplers | 295/65/20 | `xxxx 0A08 xxxx` | 0A08 | 2568 |  | 17 |
| Nitto | Ridge Grapplers | 295/65/20 | `xxxx 0A94 xxxx` | 0A94 | 2708 |  | 18 |
| BFG | KO2 | 285/65/20 | `xxxx 0A5C xxxx` | 0A5C | 2652 |  | 19 |
| Falken | Wildpeak A/T3W | 285/65/20 | `xxxx 0A4C xxxx` | 0A4C | 2636 |  | 20 |
| Nitto | Ridge Grapplers | 285/60/20 | `xxxx 09F6 xxxx` | 09F6 | 2550 |  | 21 |
| BFG | KO2 | 285/70/17 | `xxxx 09E7 xxxx` | 09E7 | 2535 |  | 22 |
| Kumho | Crugen HP71 XL | 285/45/22 | `xxxx 09AD xxxx` | 09AD | 2477 |  | 23 |
| Cooper | AT3 | 275/7018 | `xxxx 09E7 xxxx` | 09E7 | 2535 |  | 24 |
| Falken | Wildpeak A/T3W | 275/7018 | `xxxx 09E7 xxxx` | 09E7 | 2535 |  | 25 |
| Michelin | LTX A/T2 | 275/65/20 | `xxxx 0A45 xxxx` | 0A45 | 2629 |  | 26 |
| General | Grabber ATX | 275/65/20 | `xxxx 0A2E xxxx` | 0A2E | 2606 |  | 27 |
| Nitto | Terra Grapple G | 275/65/20 | `xxxx 0A1C xxxx` | 0A1C | 2588 |  | 28 |
| Cooper | Discover XLT AT3 | 275/65/20 | `xxxx 0A2C xxxx` | 0A2C | 2604 |  | 29 |
| Nokian | Outpost AT | 275/60/20 | `xxxx 09BB xxxx` | 09BB | 2491 |  | 30 |
| Michelin | "factory" | 275/55/20 | `xxxx 099E xxxx` | 099E | 2462 |  | 31 |
| Hankook | iPike Winter | 265/70/17 | `xxxx 0987 xxxx` | 0987 | 2439 |  | 32 |
| Hankook | Dynapro HT | 265/60/18 | `xxxx 0933 xxxx` | 0933 | 2355 |  | 33 |

## Not verified

| Item | State |
|---|---|
| The truck's SYNC generation | SYNC 3 at the factory, from Ford's factory file; not read from the truck |
| The truck's BCM part number | GU5T-14B476-CAJ at the factory, from Ford's factory file; not read from the truck |
| Whether the truck has a TCU, and its series | no 754 in Ford's factory file; not read from the truck |
| Units of the BCM tire value | derived from the sheet's numbers above, not measured. The factory file's BCM 0933 (2355) is the Tire Size Values row for 265/60R18; its APIM circumference is 236 cm, 5 mm (0.2 percent) from the raw reading (2355 mm) and 95 mm (4 percent) from the millimetre reading (2455 mm) |
| Meaning conflicts | a wording heuristic; some are rewordings, listed above |
| Any value in the map | community data, not checked against a module |
