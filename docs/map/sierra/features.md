# 2021 GMC Sierra 1500 (LM2): configurable features, tire size and axle ratio

Desk research, 2026-10-28. Nothing here was read from the truck. Decision register items 1b, 5a and 7 apply (see [decisions.md](../../decisions.md)). Confidence codes: 2+ confirmed by two or more independent sources; 1 single source; inf inferred (reason stated). "summary" in a Source cell means a fetch tool or search summarised the page and I did not read the raw text.

## 1. What a feature setting is on this truck

| Fact | Conf | Source |
|---|---|---|
| No public source documents a GM data identifier, as-built block or checksum for a body or comfort feature on a 2019-2021 T1 truck. Community and commercial tools that change these features do it by editing the module calibration (BCM calibration for body features) and flashing it back. | 2+ | WAMS and BT DieselWorks pages in section 3; no FORScan-style GM tool found: the [gm-trucks.com article](https://www.gm-trucks.com/wams-offers-deep-bcm-customization-for-2019-silverado-sierra-owners/) (search summary) says these settings are hard-coded at the factory, and the TahoeYukonForum thread [What did you do to your 21+ T1XX](https://www.tahoeyukonforum.com/threads/what-did-you-do-to-your-21-t1xx-today.116243/post-1748682) (search summary) shows owners asking for a FORScan-like tool |
| The one route to a feature change with no flashing is the owner menu (section 2). It is stored in the truck, and the stored location is not public. | 1 | owner's manual below |
| Consequence for decision 5a: the typed map has no GM equivalent of a named as-built field with a known byte offset. A setting is a calibration parameter whose address and encoding have to be learned from a module read, then recorded with the part number and calibration ID it was learned on. The engine can compute and verify a write only against that recorded layout. | inf | derived from the rows above; see section 7 |

## 2. Owner-settable options (Vehicle Personalization)

Source for the whole table: the 2021 Sierra 1500 owner's manual, section Vehicle Personalization, pages 131 to 136, read as text from a third-party hosted copy of the GM manual: [21-sierra-1500-owners-manual-en.pdf](https://www.autooutlet.cz/wp-content/uploads/2022/11/21-sierra-1500-owners-manual-en.pdf). Conf 1 (one document, GM text). Menu path: Settings, Vehicle, then the group. The manual says some options depend on equipment.

| Group | Setting | Values | Notes |
|---|---|---|---|
| Climate and Air Quality | Auto Fan Speed | Low, Medium, High | |
| Climate and Air Quality | Auto Defog | Off, On | |
| Climate and Air Quality | Auto Rear Defog | Off, On | |
| Collision/Detection Systems | Alert Type | Beeps, Safety Alert Seat | |
| Collision/Detection Systems | Forward Collision System | Off, Alert, Alert and Brake | |
| Collision/Detection Systems | Front Pedestrian Detection | Off, Alert, Alert and Brake | |
| Collision/Detection Systems | Adaptive Cruise Go Notifier | Off, On | |
| Collision/Detection Systems | Lane Change Alert | Off, On | |
| Collision/Detection Systems | Park Assist | Off, On, On with Towbar | |
| Collision/Detection Systems | Rear Camera Park Assist Symbols | Off, On | |
| Collision/Detection Systems | Rear Cross Traffic Alert | Off, On | |
| Comfort and Convenience | Chime Volume | adjusted on screen | |
| Comfort and Convenience | Reverse Tilt Mirror | Off, On - Driver and Passenger, On - Driver, On - Passenger | |
| Comfort and Convenience | Remote Mirror Folding | Off, On | |
| Lighting | Vehicle Locator Lights | Off, On | |
| Lighting | Exit Lighting | Off, 30 Seconds, 60 Seconds, 120 Seconds | |
| Lighting | Automatic High Beam Assist | IntelliBeam, Adaptive Headlight System | |
| Power Door Locks | Open Door Anti Lock Out | Off, On | when On, Delayed Door Lock is not offered |
| Power Door Locks | Auto Door Unlock | Off, All Doors, Driver Door | on shift to Park |
| Power Door Locks | Delayed Door Lock | Off, On | |
| Remote Lock, Unlock, and Start | Remote Unlock Light Feedback | Off, Flash Lights | |
| Remote Lock, Unlock, and Start | Remote Lock Feedback | Off, Lights and Horn, Lights Only, Horn Only | |
| Remote Lock, Unlock, and Start | Remote Door Unlock | All Doors, Driver Door | |
| Remote Lock, Unlock, and Start | Remote Start Auto Cool Seats | Off, On | if equipped |
| Remote Lock, Unlock, and Start | Remote Start Auto Heat Seats | Off, On | if equipped; also drives the heated steering wheel if fitted |
| Remote Lock, Unlock, and Start | Remote Window Operation | Off, On | if equipped |
| Remote Lock, Unlock, and Start | Passive Door Unlock | Off, All Doors, Driver Door Only | |
| Remote Lock, Unlock, and Start | Passive Door Lock | Off, On with Horn Chirp, On | |
| Remote Lock, Unlock, and Start | Remote Left in Vehicle Alert | Off, On | |
| Remote Lock, Unlock, and Start | Remote Removed from Vehicle Alert | Off, On | |
| Ride Height | Automatic Entry/Egress | Off, On | air suspension trims |
| Running Boards | Automatic Running Boards, Deploy Running Boards | Off, On; Off, Deploy | |
| Seating Position | Seat Entry Memory, Seat Exit Memory | Off, On | |
| Suspension | Service Mode, Alignment Mode | Off, On | air suspension trims |
| Trailering | Side Trailer Camera, Bed View Camera Lighting | Off, On | |

What this table does not contain: no tire size, axle ratio, speed limiter, DRL, hyperflash, light timer or flash-count option. Those need the calibration route in section 3. This copy of the manual describes gasoline trucks and has no diesel exhaust fluid or particulate filter content, so a diesel supplement exists separately and was not found (unverified).

## 3. Body features changed by editing the BCM calibration (commercial)

Two commercial offerings change BCM calibration on 2019-2022 pre-refresh T1 1500 trucks. This covers the 2021 Sierra.

| Item | Detail | Conf | Source |
|---|---|---|---|
| WAMS Custom BCM Programming | Mail-in service: remove the BCM, ship it, receive it programmed. One VIN per order. Pre-programmed BCMs are not sold because a BCM holds truck-specific security, key and mileage data. WAMS keeps the original calibration so changes can be reverted. Price in the article headline: $299.99. | 1 | [WAMS T1 product page](https://www.whiteautoandmedia.com/product/t1-pickup-custom-bcm-programming/) and [WAMS 2019-2023 page](https://www.whiteautoandmedia.com/product/silverado-sierra-bcm-programming-2019-2023/) (both summary); price from the title of [gm-trucks.com WAMS $299.99](https://www.gm-trucks.com/wams-299-99-service-unlocks-hidden-silverado-sierra-features/) |
| BT DieselWorks AutoSync-LE | A plug-in OBD flash tool for the BCM: after registration and Wi-Fi setup and after the BCM tuning is bought separately, the cruise control buttons start the flash. Covers 2019-2022 Silverado and Sierra 1500 and 2020-2023 HD. Excludes the 2022.5 and later refreshed 1500s. No on-screen menus. No battery charger requirement or credit system is mentioned. | 1 | [AutoSync-LE page](https://www.btdieselworks.com/products/2020-t1xx-autosync-g2-bcm-flash-tool) (summary) |
| AutoSync extras | Manual high idle, work light, windows up from the key fob and strobe functions on certain trucks, with AutoSync left plugged in. Strobe, work light and windows-up while running need separate BCM unlock software at $35. | 1 | same page |

The 23 features WAMS lists, as exact settings. Each row is a candidate typed-map entry. The BCM address, offset and encoding of every row are unknown (section 7).

| # | Feature | Options | Requires | Source |
|---|---|---|---|---|
| 1 | Cargo/Bed Lamps While Driving | on or off | | WAMS pages above |
| 2 | Fog Lights with High Beams | on or off | | same |
| 3 | Fog Lights with Auto High Beams (IntelliBeam) | on or off | factory IntelliBeam | same |
| 4 | Hyperflash Delete (for LED bulbs) | on or off; also removes the bulb-out warning | | same |
| 5 | Market Lighting Conversion | No Change, Convert to US Market, Convert to Canadian Market | imported trucks; changes the DRL and headlamp-switch region | same |
| 6 | Roll Up Windows from Key Fob | on or off; hold Lock; front windows only | express-up windows | same |
| 7 | Remote Start Runs for 20 Minutes per Cycle | on or off; factory is 15 minutes | factory remote start | same |
| 8 | Cooled Seats with Remote Start | on or off; adds the option to the remote start menu | factory ventilated seats | same |
| 9 | Disable Auto Idle Shutdown | on or off | push-button start | same |
| 10 | Raise the Speed Limiter | No Change, 112 MPH, 120 MPH; BCM limit only, the engine controller limit is separate | tires rated for the speed; written acknowledgment | same |
| 11 | Light and Window Timers | Factory, Extended (bed lamps 60 min, headlights and interior lights 20 min, windows 20 min), Maximum (bed lamps 120 min, headlights and interior lights 30 min, windows 40 min) | | same |
| 12 | Tap-to-Pass Flashes | 3 (factory), 4, 5 | | same |
| 13 | Tap-to-Pass Flashes, Tow/Haul | 6 (factory), 7, 8 | | same |
| 14 | Key Fob Lock/Unlock Flashes | Factory, 2, 3, 4; one value for both lock and unlock; factory is one flash on lock, two on unlock | | same |
| 15 to 23 | Activate retrofit parts: Fog Lights, Heated Front Seats, Ventilated Front Seats, Heated Rear Seats, Cargo Bed Rail Lamps (UF2), Puddle Lamps (uplevel mirrors), GMC MultiPro or Chevy Multi-Flex tailgate, Separate Rear Turn Signals (amber lamps), One-Touch All-Windows Button | on or off per item | hardware already installed and wired; fault codes otherwise | same |

Outside BCM scope, quoted separately by WAMS and needing engine controller changes: remote start beyond 20 minutes, manual high idle (conf 1, WAMS page above). The engine controller route is the E46 (see security.md).

## 4. Tire size, axle ratio and the speedometer

| Question | Finding | Conf | Source |
|---|---|---|---|
| Is there a GM dealer procedure to enter tire size or axle ratio on a 2021 T1? | None found. Searches of GM service bulletins and TechLink returned no tire-size or axle-ratio programming procedure for a 2019-2021 Silverado or Sierra. Not found is not proof of absence; GM service information (SI) is subscription content and was not searched. | 1 (absence) | search results summarised in this session; no URL to cite for an absence |
| Is it in the owner menu? | No. The Vehicle Personalization list has no such option. | 1 | owner's manual in section 2 |
| Where is the value stored? | Not documented. Inferred to be calibration in the ECM and TCM for shift scheduling and in the BCM or cluster path for the speedometer, because the commercial modules below claim to correct shift points and stability control as well as the speedometer. | inf | Rough Country listing below |
| Rough Country Speedometer Calibrator, part 90045 | Plugs into the diagnostic connector, installs in 5 to 10 minutes, claims to correct the speedometer, "update OE ECM shift points" and recalibrate stability control for larger tires. Has a reset-to-stock function. Locks to one vehicle until returned to stock. Not compatible with performance programmers. Fitment text says 2019-2022 Silverado and Sierra 1500 LM2 and 2020-2023 2500HD and 3500HD L5P; the page title says 2020-2022. Listing says not legal in California and not for 2022 refresh trucks. | 1 (vendor claim) | [dmaxstore listing](https://dmaxstore.com/products/rough-country-speedometer-calibrator-19-22-1500-lm2-20-22-2500-3500-l5p), [Stillen listing](https://stillen.com/products/rough-country-speedometer-calibrator-chevrolet-silverado-gmc-sierra-1500-2500hd-2019-2021-90045) (both summary) |
| Edge Pulsar LT | Marketed for 2019-2022 Silverado and Sierra 1500 V8 and 2.7L trucks as calibrating tire size and gear ratio without changing the ECM. Gear ratio range 2.00 to 6.99. A vendor note says that after a physical ring and pinion change the factory cruise control is disabled and the module cannot restore it. Duramax fitment is not stated in what I read. | 1 | [jbspowercentre listing](https://jbspowercentre.com/products/bkdq-22456), [Range Technology page](https://www.rangetechnology.com/platform/chevrolet/silverado-1500/2019/products/pulsar_lt/) (search summary) |
| Hypertech speedometer correction module | Covers 2022-2024 GM 1500 only. It does not apply to this truck. | 1 | [Off Road Xtreme, SEMA 2024](https://www.offroadxtreme.com/features/sema-2024-hypertech-2022-24-gm-1500-speedometer-correction-module/) (summary) |
| Edge CTS2 | Its menu has a Tire Size Calibration item on older GM trucks; the one forum report says a dealer tool showed the new size and the odometer still disagreed until a Hypertech reprogram. Older platform, not evidence for T1. | 1 | [Edmunds Yukon XL thread](https://forums.edmunds.com/discussion/comment/410215) (search summary) |
| HP Tuners practice on older GM | Forum guidance is to correct a speedometer by scaling the VSS pulses per mile by true speed over indicated speed, or to set the tire size input; one reply says not to change the gear ratio to fix a speedometer. This describes the older calibration layout; the E46 and T93 layouts are unpublished. | 1 | [HP Tuners forum](https://forum.hptuners.com/showthread.php?p=370066) (search summary) |
| Current tire size on the Sierra | Unknown. The decision register records tire size and speedometer as already set for the F-150 only. | n/a | decisions.md item 1 |

Reading for the design: on GM the speedometer correction lives in calibration (inferred), so a tire change is a calibration write to the ECM, TCM and possibly the BCM or cluster, using a layout the tool does not have yet. The two adapter-class products (Rough Country, Edge) show a runtime route exists for the gas trucks, but nothing found shows one for the LM2.

## 5. Runtime override precedent

| Item | Finding | Conf | Source |
|---|---|---|---|
| OBDLink Carbyte | A plug-in OBDLink device that disables AFM or DFM cylinder deactivation and auto stop-start by sending messages while it is plugged in, and restores factory behaviour when unplugged. The page says 2021 and later GM SUVs and 2022 and later GM trucks. It does not confirm 2019-2021 T1 trucks or diesels. Bluetooth 5.1 BLE app. The page does not say which bus it uses. | 1 | [OBDLink Carbyte](https://www.obdlink.com/products/carbyte/) (summary) |
| Meaning | A plug-in device can change a runtime behaviour without writing flash, so it is a possible later route for features like stop-start that are broadcast-driven. The LM2 has no AFM and the page does not list it. | inf | row above |

## 6. Items to leave out of the typed map

| Item | Reason |
|---|---|
| Any emissions-related calibration of the LM2 | Decision 2 excludes defeating emissions equipment. Monitoring only. |
| Speed limiter above the factory value | Listed for completeness (row 10). It needs the user's explicit approval and tire ratings, and the engine controller limit is separate. |
| Retrofit activations (rows 15 to 23) | Only valid when the hardware is physically present. The tool should require a read-back of the RPO option list before offering them. |

## 7. What the typed map needs for this truck, and open questions

| Need | Detail |
|---|---|
| Parameter entries | For each row in section 3 and for tire size and axle ratio: module, calibration part number or ID the layout applies to, location, width, encoding, allowed values, and the dependency (for example "requires factory remote start"). |
| Source of layouts | A calibration read from the user's own modules once access exists (see security.md). Commercial editors hold the layouts and their format is not published. |
| Q11 | Which BCM and ECM calibration IDs does this VIN carry? A read of the calibration identification DIDs (protocol.md section 3) answers it. |
| Q12 | Does the tire size and axle ratio live in the E46, the T93, the BCM, the cluster, or several? Only a calibration read and a before-and-after compare after a dealer or commercial change can say. |
| Q13 | Is the truck a factory remote-start, push-button, IntelliBeam and express-up truck? The RPO list on the glovebox label and a build read settle every "requires" column above. |
| Q14 | Is the Vehicle Personalization state readable by a 0x22 or 0x1A request, so the tool can show current values without a flash read? No source found. |
