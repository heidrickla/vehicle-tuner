# Truck-specific map

Desk research only, 2026-10-28. Nothing here was read from the truck. Scope follows `docs/decisions.md`: PCM and TCM configuration is recorded in full, emissions-defeat material is excluded.

Grades: 2+ means two or more independent sources agree; 1 means one source; inferred means derived by me and the basis is stated. Sites that gate automated reads (f150ecoboost.net via TollBit, several 403 forums) were not worked around; facts known only from search excerpts say "excerpt". See the header of `logging-diagnostics.md` for the same note.

## 1. Where tire size and axle ratio live

| Setting | Module and address | Value form | Grade | Source |
|---|---|---|---|---|
| Tire size, 2015 and later F-150 | BCM (BdyCM), as-built line 726-12-01. The tire value is the second four-hex group of the line (`xxxx YYYY xxxx`) | 16-bit hex, tire circumference in millimetres | 2+ | https://forum.forscan.org/viewtopic.php?p=11469 ; https://forum.forscan.org/viewtopic.php?p=15587 ; https://forum.forscan.org/viewtopic.php?p=60713 ; https://forum.forscan.org/viewtopic.php?p=86522 |
| Tire size, 2011 to 2014 F-150 and 2011 to 2015 Explorer | BCM, line 726-45-01 | same | 2+ | https://forum.forscan.org/viewtopic.php?p=11469 ; https://forum.forscan.org/viewtopic.php?p=34266 |
| Tire size, 2015 and 2014 Super Duty (reports) | 726-45-01 or 720-45-01 (720 is the IPC address) | same | 1 | https://forum.forscan.org/viewtopic.php?p=34266 (2015 F-250 on 720-45-01) |
| Same value through the FORScan module-configuration screen | BdyCM, "Tire circumference" in mm (filter the list for "tire"); there is also a dropdown of preset sizes | mm | 2+ | https://forum.forscan.org/viewtopic.php?p=63574 ; https://forum.forscan.org/viewtopic.php?p=70640 ; https://forum.forscan.org/viewtopic.php?p=60713 |
| Axle ratio | BCM. One poster describes it as ratio x 100 in hex (3.73 is 0175, 4.10 is 019A) in the same 726-12-01 line; others change "axle ratio" in the BdyCM configuration screen. Which group of the line holds it was not stated | hex or decimal ratio | 2+ for the existence of the setting, 1 for the hex layout | https://www.f150forum.com/f118/speedometer-correction-547557/ ; https://www.f150forum.com/f12/tweaking-forscan-will-explode-439051/ ; layout: search excerpt of https://www.ford-trucks.com/forums/1540527-calibration-for-large-tires-with-forscan-no-cel-5.html |
| PCM tire revolutions per mile and rear axle ratio | PCM calibration (HP Tuners exposes revolutions per mile, rear gear ratio, a "learn from BCM" switch and minimum and maximum circumference limits). On 2015 and later trucks the value normally comes from the BCM through the relearn | revolutions per mile (derived from the BCM millimetres), ratio | 2+ | https://forum.forscan.org/viewtopic.php?p=82897 (a 2016 F-150 5.0 owner on HP Tuners) ; https://forum.hptuners.com/showthread.php?p=421884 (staff: BCM controls the speedometer on 2015+) |
| TCM copies | FORScan live data on a 6R80 TCM shows TIRESIZE in 1/min (revolutions per mile), AXLE and TRAN_RAT. 2013 6.2L F-150: TIRESIZE 683, AXLE 3.729 | 683 revolutions per mile equals 2356 mm, which is the stock circumference another poster quotes for a 2013 F-150, so the TCM copy is the same quantity | 2+ | https://forum.hptuners.com/showthread.php?p=779318 ; https://forum.forscan.org/viewtopic.php?p=70640 |
| ABS | On old trucks (2000 F-350, 2002 F-350) the ABS configuration holds a tire revolutions-per-mile value that sets the speedometer. For 2015 and later F-150 no ABS tire setting is documented in anything I read | | 1 for old trucks; none for 2015+ | https://forum.forscan.org/viewtopic.php?p=34266 |
| Dealer-tool alternative | Hypertech sold a speedometer calibrator for the 2015 F-150 that reprograms the vehicle for tire height or rear ratio, up to 54 inch tires. The article names no module | | 1 | https://www.offroadxtreme.com/news/hypertech-releases-speedometer-calibrator-for-the-2015-ford-f-150/ |

### Which module is master and how they are kept consistent

| Fact | Grade | Source |
|---|---|---|
| The BCM is master on 2015 and later F-150. HP Tuners staff said the BCM controls the speedometer on 2015+ F-150 and Mustang. The FORScan relearn reads the BCM tire data into the PCM. | 2+ | https://forum.hptuners.com/showthread.php?p=421884 ; https://forum.forscan.org/viewtopic.php?p=15587 |
| After a BCM change the PCM and TCM still hold the old value and raise codes (P160A in the TCM, U0422 or P0610 in the PCM). FORScan "Module initialization / Relearn vehicle data" on the PCM, followed by clearing codes, removed them in the reports. | 2+ | https://forum.forscan.org/viewtopic.php?p=24244 ; https://forum.forscan.org/viewtopic.php?p=34266 ; https://bronco6g.com/forum/goto/post?id=991804 (excerpt) |
| The newest FORScan runs a TCM relearn with the PCM relearn (one poster, asked others to confirm); another reported the TCM relearn "errors out and quits" on a 2014 Super Duty; an older poster said some vehicles need a TCM relearn done separately. | 1 each, conflicting | https://forum.forscan.org/viewtopic.php?p=70640 ; https://forum.forscan.org/viewtopic.php?p=18257 ; https://forum.forscan.org/viewtopic.php?p=24244 |
| FORScan's own help says tire size is in the "Economized Central Configuration" (BCM) on newer cars, and the Module Initialization / Relearn function must run so other modules sync; otherwise U2100 and U2101 can appear. On older PCMs the tire size is in the VID block and needs a PCM reflash. | 1 | https://forum.forscan.org/viewtopic.php?t=17208 |
| Trucks 2014 and earlier use the previous as-built generation; the method did not work for them. | 2+ | https://forum.forscan.org/viewtopic.php?p=15587 ; https://forum.forscan.org/viewtopic.php?p=18257 ; https://forum.forscan.org/viewtopic.php?p=82897 |
| The reset the poster ran afterward on a 2013 truck: reset the PCM and clear DTCs completes the process. | 1 | https://forum.forscan.org/viewtopic.php?p=82897 |
| After a Ford reset of the adaptive transmission strategy, shifts can be firmer for several days while the PCM relearns. | 1 | https://static.nhtsa.gov/odi/tsbs/2016/SB-10095956-2532.pdf |

### Limits on how big the value may be

| Claim | Platform | Grade | Source |
|---|---|---|---|
| A PCM relearn would not accept 2774 mm and the usable maximum looked like about 2650 mm. | 2013 F-150 (previous as-built generation) | 1 | https://forum.forscan.org/viewtopic.php?p=82897 |
| Another poster reached the same ceiling of about 2650 mm with 275/65R20. | 2014 F-150 | 1 | https://forum.forscan.org/viewtopic.php?p=82897 |
| Values for the tire group above 0ABA (2746 mm) cause a check-engine light. | 2015+ F-150 per the poster | 1 (excerpt) | https://www.ford-trucks.com/forums/1540527-calibration-for-large-tires-with-forscan-no-cel-5.html |
| A 2016 F-150 owner said his truck would not recognise anything larger than a 275/55R20, whose nominal circumference is 2546 mm. Owners of 2017 and later said they had no such problem. | 2016 F-150 | 1 | https://www.f150forum.com/f118/speedometer-correction-547557/ |
| Workaround used on a 6 inch lift with 35x12.5R18: enter the largest tire size FORScan accepts and raise the axle ratio setting from 3.55 to 4.10 so the speedometer comes out right. Mileage and driving reportedly unchanged. | 2013 F-150 | 1 | https://forum.forscan.org/viewtopic.php?p=82897 |
| Axle-ratio edits do not always change the speedometer: one 2014 poster saw no effect from 3.31 to 3.73 edits; another found that the axle setting alone kept a 275/55R20 setup accurate after regearing. | mixed | 1 each | https://www.f150forum.com/f12/tweaking-forscan-will-explode-439051/ ; https://www.f150forum.com/f118/speedometer-correction-547557/ |
| A 2018 F-150 2.7L on 285/60R20 got 70 mph to match GPS, then read 72 mph at 60. | 2018 F-150 2.7 | 1 | https://forum.forscan.org/viewtopic.php?p=63574 |
| A 6 inch lift with 35x12.5R18: a dealer Hypertech calibrator left the speedometer about 5 mph fast. | 2013 F-150 | 1 | https://forum.forscan.org/viewtopic.php?p=82897 |
| One thread summary says the ABS refuses a revolutions-per-mile value below 600, and that the simple method works only up to 35 inch tires. The exact post was not identifiable in the search summary. | old trucks | 1, weak | https://forum.forscan.org/viewtopic.php?p=70640 (one of the thread pages returned by the search) |

Conflict: the claims differ by platform and generation, and none is for a 2016 F-150 with a 2.7 on 35 inch tires. Section 2 shows a 35 inch tire lands near 2700 mm, above the 2650 figure and under 0ABA. What the truck's BCM holds now, and how it was entered, is the first thing to read.

## 2. Arithmetic from tire circumference

### Unit conversions

| Relation | Check | Grade | Source |
|---|---|---|---|
| Revolutions per mile = 1,609,344 / circumference in mm | 2356 mm gives 683.1, matching the 683 shown for TIRESIZE on a 2013 F-150 TCM | inferred, with one check | https://forum.hptuners.com/showthread.php?p=779318 ; https://forum.forscan.org/viewtopic.php?p=70640 |
| Nominal circumference (mm) = pi x (width x aspect x 0.02 + rim inches x 25.4) | 275/40R19 gives 2207 mm | 2+ | https://forum.forscan.org/viewtopic.php?p=11469 ; https://forum.forscan.org/viewtopic.php?p=15587 |
| Value written to the BCM = nominal circumference x 0.967, rounded to a whole millimetre, written as 4 hex digits. The factor is about 96.7 percent for 2016 and later Mustangs and newer Explorers, F-150s and 2017 and later Fusions; 97.7 percent for 2016 and earlier Fusions. | 275/40R19: 2207 x 0.967 = 2134 mm = 0856, against factory 0858 | 2+ | https://forum.forscan.org/viewtopic.php?p=11469 ; https://forum.forscan.org/viewtopic.php?p=15587 ; https://forum.forscan.org/viewtopic.php?p=70640 |
| A second check of the 0.967 factor: 275/55R20 gives 2546 mm nominal, x 0.967 = 2462 mm = 099E, which equals the stock value one poster saw on a 2020 F-150 before editing | | inferred (the post does not name the tire) | https://forum.forscan.org/viewtopic.php?p=86522 |
| Posters disagree on whether the factor applies to a measured circumference. One entered 2561 mm measured x 0.967 = 2477; another said measured circumference is more accurate and needs no factor. | | conflict | https://forum.forscan.org/viewtopic.php?p=70640 |

### Worked values for a 35 inch tire

Overall diameter is the number printed on the sidewall's spec sheet or measured. A 35x12.50 usually measures between 34 and 35.5 inches. Arithmetic:

| Overall diameter | Circumference | x 0.967 (value to write if the factor applies) | Hex | Revolutions per mile at that value |
|---|---|---|---|---|
| 34.0 in | 2713 mm | 2623 mm | 0A3F | 614 |
| 34.5 in | 2753 mm | 2662 mm | 0A66 | 605 |
| 35.0 in | 2793 mm | 2701 mm | 0A8D | 596 |
| 35.5 in | 2833 mm | 2739 mm | 0AB3 | 588 |

The values from 2662 mm up exceed the 2650 mm figure reported for a 2013 relearn, and all four stay below 0ABA (2746 mm). Grade: inferred (arithmetic from the formula in the table above).

### Resolution

| Setting | Step | Effect on speed at 60 mph | Grade | Source |
|---|---|---|---|---|
| Tire circumference | 1 mm (16-bit hex of millimetres); Dordogne said the calculator works to the nearest millimetre | 1 mm in 2700 is 0.037 percent, about 0.02 mph | 1 | https://forum.forscan.org/viewtopic.php?p=21402 ; step size is inferred arithmetic |
| Axle ratio, if stored as ratio x 100 | 0.01 | 0.01 in 3.73 is 0.27 percent, about 0.16 mph | inferred from one excerpt | excerpt of https://www.ford-trucks.com/forums/1540527-calibration-for-large-tires-with-forscan-no-cel-5.html |

So the millimetre field gives ample resolution. The axle field is about seven times coarser and is a poor tool for a 1 to 2 mph correction.

### Fine-tuning a speedometer that reads 1 to 2 mph low against GPS

Decision 1 says the truck reads 1 to 2 mph below the GPS radar detector. The adjustment below is arithmetic from that figure; the practice of comparing against GPS and nudging the millimetre value is reported in several posts (https://forum.forscan.org/viewtopic.php?p=11469 , https://forum.forscan.org/viewtopic.php?p=34266 , https://forum.forscan.org/viewtopic.php?p=38327 ).

| Step | Arithmetic | Example |
|---|---|---|
| Indicated speed is proportional to the stored circumference, so the correction factor is GPS speed divided by indicated speed. | factor = GPS / indicated | 60 GPS, 58.5 indicated gives 1.0256, which is +2.6 percent; 60 and 58 gives 1.0345 |
| New value = old value x factor | | 2701 x 1.0256 = 2770 mm (a +69 mm change); a 1 mph error at 60 is about +1.7 percent, about +45 mm |
| Check at two or three steady speeds, because a gap that grows with speed means something other than the circumference is off | | 30, 45, 60, 70 mph on level road with cruise control |
| Re-read the GPS value several times and use a long steady stretch | | |

Direction: a low indicated speed means the stored circumference is smaller than the real rolling circumference, so the stored value goes up. This follows from indicated = revolutions x stored circumference and is an inference; confirm the sign with one small change before a large one. A speedometer reading is also sensitive to tire pressure and wear, which change the true rolling circumference by a few tenths of a percent. https://www.f150forum.com/f118/speedometer-correction-547557/ mentions typical bias of roughly 0.5 to 0.75 mph fast on a stock truck (excerpt), so the factory target may not be zero error; the user has set the target.

After any change, the PCM and TCM copies must follow (section 1), otherwise the TCM and PCM compute vehicle speed from the old value and shift and lock-up points drift.

## 3. Headlamp aim and auto high beam after a lift

| Fact | Grade | Source |
|---|---|---|
| The 2016 owner's manual aim procedure: park about 25 ft from a wall on level ground, mark an 8 ft horizontal line at the lamp-centre height, cover one lamp, and put the beam's horizontal edge on the line using the vertical adjuster (a #2 Phillips). The page covers halogen or LED lamps; it does not address horizontal aim or ride height. | 1 | https://www.manualslib.com/manual/1236711/Ford-F-150.html?page=338 |
| For HID lamps (marked VOL) the edge sits about two inches below the line, per a Ford support page; the manual page above does not say so. | 1 (excerpt) | https://www.ford.com/support/how-tos/search/headlights/ |
| On 2021 and later trucks with auto-levelling LEDs, a raised truck aims high and needs manual adjustment; a lift that leaves the upper-control-arm angle unchanged does not move the levelling sensor. | 1 (excerpt) | https://www.f150gen14.com/forum/threads/led-headlights-after-level-kit-do-they-auto-adjust.13937/ |
| For a 2017 Super Duty on a levelling kit, a poster found the adjuster near the end of its range and was told to loosen and retighten it. | 1 (excerpt) | https://www.ford-trucks.com/forums/1514485-aiming-led-headlights-with-leveling-kit.html |
| Auto high beam on these trucks is run by the camera behind the mirror (also lane departure); it needs speed over about 30 mph, darkness and no oncoming lights. | 1 (excerpt) | https://www.ford-trucks.com/forums/1492579-automatic-high-beams.html |
| A 2019 F-150 on a 6 inch lift and 35s faulted the front camera; the owner reset the IPMA and recalibrated with FORScan. A 2022 truck with a 6 inch lift failed windshield camera calibration. Neither is this generation. | 1 each | https://www.f150gen14.com/forum/threads/front-camera-fault-level-kit.23347/ ; https://diag.net/discussion/sz7dlfwtke8kypx90emzgorfos |
| Nothing found on whether this truck has the camera and auto high beam, how it behaves at a 6 inch lift, or how it is calibrated on 2015 to 2017. | | |

Practical consequence (inferred): re-aim by the manual procedure after the lift, check that the aim is level with the truck loaded as normal, and read the IPMA's presence and DTCs before deciding whether auto high beam needs a calibration. The tool can only report; the aim is a mechanical adjustment.

## 4. TPMS thresholds for LT 35 inch tires

| Fact | Grade | Source |
|---|---|---|
| US rule: the low-pressure telltale must light within 20 minutes once a tire is 25 percent below the manufacturer's recommended cold pressure or below a minimum activation pressure, whichever threshold is higher. The minimum is 20 psi (140 kPa) for P-metric standard load, 23 psi for extra load, 29 psi for load range C, 35 psi (240 kPa) for load ranges D and E (rated 65 and 80 psi). | 1 (federal text, authoritative) | https://www.law.cornell.edu/cfr/text/49/571.138 |
| The 2016 owner's manual says the telltale lights when a tire is significantly under-inflated, gives no number, and says replacement or alternate tires and wheels can stop the system working; the light flashes for about a minute then stays on. | 1 | https://www.manualslib.com/manual/1236711/Ford-F-150.html?page=373 |
| Stock TPMS is set against the door placard, which is wrong for any non-original tire size. A forum reply points to the sidewall (E-load tires are mostly 80 psi maximum). | 1 | search excerpt of https://www.ford-trucks.com/forums/archive/index.php/t-1513712.html |
| On Super Duty trucks and a 2021 Bronco, the warning pressure is changed in FORScan (labelled "Recommended Pressure" on the Bronco), which also changes the figure the phone app shows. Owners also say it warns inconsistently well below target. Not found for the 2015 to 2017 F-150. | 1 each (excerpt) | https://bronco6g.com/forum/threads/changing-factory-tpms.99552/ ; https://www.ford-trucks.com/forums/1515975-tpms-changes.html |
| TPMS pressure and sensor ID DIDs sit in the BCM (2813 to 2816, 280F to 2812). See `logging-diagnostics.md`. | 2+ | https://github.com/klexical/openRS_ ; https://github.com/anthonysecco/WiCAN-Ford-Transit/blob/main/PIDs.md |

Inferred reading of these together: the BCM warns at the higher of 75 percent of the stored placard pressure and the minimum for the original-equipment tire type, which for a P-metric tire is around 26 psi on a 35 psi placard. A load range E tire run at 45 to 65 psi would then not warn until it is far below its working pressure. The tire's own load and inflation table sets the cold pressure to use; no figure for an LT35x12.50 was found, and none is given here. The stored recommended-pressure value needs to be read from the BCM before any change.

## 5. AdvanceTrac and RSC behaviour with taller tires

| Fact | Grade | Source |
|---|---|---|
| The system uses wheel speed, so a mismatch between the stored tire size and the real tire is a plausible cause of faults; the sources show symptoms, not mechanism. | inferred | |
| A 2012 F-150 on 36 inch tires got ABS, park brake and AdvanceTrac lights the day after a lift; the cause was a pinched ABS line to a spindle. A second poster had a rusted rear sensor. The owner's tune was set for 35 inch tires and he did not think that was the cause. | 1 | https://www.f150forum.com/f34/lifted-now-have-abs-park-brake-advancetrac-lights-262304/ |
| A Super Duty with a 4 inch lift and 35s got an AdvanceTrac service warning and a hill descent fault; the dealer blamed the steering angle sensor and ABS and offered no fix. | 1 (excerpt) | https://www.ford-trucks.com/forums/1534283-computer-error-from-lift.html |
| On another lifted truck, traction control activated in turns, a reflash did not fix it, and the symptoms went away with traction control off. | 1 (excerpt) | search excerpt, thread from https://www.f150forum.com/f34/lifted-now-have-abs-park-brake-advancetrac-lights-262304/ results |
| A lift kit maker says its 4.5 inch kit for 2015 and 2016 4x4 F-150 does not affect AdvanceTrac with RSC and clears 35 inch tires. A kit maker's claim. | 1 | https://performancelifts.com/rancho-2015-2016-ford-f150-4x4-45-suspension-lift-rs66500b.html |
| ReadyLIFT notes some vehicles may need dealer tools to recalibrate after a lift. | 1 | https://www.readylift.com/2-25-sst-lift-kit-ford-f-150-2wd-2015-2020.html |
| No source for a steering-angle-sensor recalibration or a yaw and lateral sensor check on this generation. | | |

What the tool can do about it (inferred): read ABS and PSCM DTCs, steering angle (ABS DID 3302, see `logging-diagnostics.md`) at centre on level ground, and the four wheel speeds against vehicle speed. Writes to ABS and PSCM always need the user's approval under decision 6.

## 6. Factory options and modules of a 2016 XLT Sport

| Fact | Grade | Source |
|---|---|---|
| 2016 XLT trucks carry Equipment Group 302A (Luxury) in several dealer listings. The XLT Sport Appearance Package is a separate package. | 1 (listings) | https://www.autotrader.com/cars-for-sale/vehicle/781117399 |
| One listing for a 2016 XLT lists: 302A, Chrome Appearance Package, XLT Sport Appearance Package, Trailer Tow Package, 2.7L EcoBoost, electronic locking axle with 3.55 ratio, SYNC 3. It describes one truck. | 1 | https://bozardford.com/for-sale/used-ford-f150-xlt-jacksonville-fl/2016-ford-f150-xlt-1ftew1ep6gke47821 |
| Sport package wheels: listings say 18 inch six-spoke machined (275/65R18 all-terrain) in one and 20 inch in others. Conflict. | conflict | https://www.autotrader.com/cars-for-sale/vehicle/781117399 ; https://www.autohebdo.net/annonces/ford-f-150-xlt-sport-302a-2-7l-ecoboost-3m-20-gt-wheels-essence-noir-cat_ma29gr16518-65178095-750f-494d-b518-c30296848929 |
| SYNC 3 replaced SYNC with MyFord Touch for the 2016 model year, announced June 2015. The build week when a 2016 F-150 XLT switched is not given. | 1 | https://www.worktruckonline.com/news/ford-announces-more-2016-f-150-updates |
| A Ford bulletin covers 2015 F-150s built 25 to 27 Sep 2015 at Dearborn that had MyFord Touch, which shows the older system overlapped into late 2015 builds. | 1 | https://static.nhtsa.gov/odi/tsbs/2015/MC-10204993-9999.pdf (search excerpt) |
| So whether this truck has SYNC 3 or SYNC with MyFord Touch is open. The APIM's part number and the screen style settle it. | inferred | |
| The 2.7L is rated 325 hp at 5750 rpm and 375 lb-ft at 3000 rpm for 2015 to 2017 and goes with the 6R80. | 2+ | https://en.wikipedia.org/wiki/Ford_F-Series_(thirteenth_generation) ; https://www.f150hub.com/specs/2.7-ecoboost.html |
| Engine: 83.06 mm bore and stroke, twin parallel turbos, direct injection, 6.0 qt oil, Motorcraft FL-2062 filter. | 1 | https://www.f150hub.com/specs/2.7-ecoboost.html |
| Auto high beam, lane departure and blind spot are options in the 2015 to 2017 range; whether this truck has them was not found. | | |

Modules: the only module list I can support is what the sources named: PCM, TCM, BCM, ABS, IPC, PSCM, RCM, IPMA, APIM (see `logging-diagnostics.md` section 2 for IDs). The true list for this truck comes from a bus sweep and the as-built spreadsheet, not from this map.

## 7. As-built pitfalls on this generation

### Before and during a write

| Fact | Grade | Source |
|---|---|---|
| FORScan refuses read and write mode with a low-battery error; a Raptor owner hit this repeatedly. The F-150 gen 14 forum also describes using FORScan's power-supply mode with a charger. No numeric threshold was found in what I read. | 1 each (excerpt) | https://www.fordraptorforum.com/threads/forscan-changes-tweak-your-truck.52149/post-1156259 ; https://www.f150gen14.com/forum/goto/post?id=662003 |
| FORScan does not state a battery requirement on its home page or FAQ. | 1 | https://forscan.org/home.html ; https://forscan.org/faq.html |
| "Save All" in the As Built view writes a `.ABT` backup file; "Load All" and "Write All" restore it; "Load factory AB" restores the factory configuration; the factory `<VIN>.AB` can be downloaded from the Motorcraft site. | 1 | https://forum.forscan.org/viewtopic.php?t=17208 |
| FORScan's help warns that the transmission TRID block must not be edited by hand (use "Transmission Characterization Update") and that hex editing is for experienced users. | 1 | https://forum.forscan.org/viewtopic.php?t=17208 |
| A hex edit to ABS configuration on a 2005 Excursion produced a checksum warning and an ABS DTC. | 1 | https://forum.forscan.org/viewtopic.php?p=21402 |
| A BCM read error appeared when a new tire size was set; reverting to the original size cleared it. | 1 | https://forum.forscan.org/viewtopic.php?p=86522 |
| Talking to the ABS module in FORScan on a 2020 Mustang sometimes made it unreadable afterward. | 1 (excerpt) | https://racechrono.com/forum/discussion/comment/12814 |
| Dealer route when FORScan cannot finish: a poster used a two-day FDRS licence and the as-built reconfiguration to clear a code. | 1 (excerpt) | https://www.f150gen14.com/forum/goto/post?id=662003 |
| I found no documented case of an F-150 2015 to 2017 module left unresponsive by an as-built write. That absence is not evidence of safety. | | |

### Module reset sequence after a tire or axle change

| Step | Source | Grade |
|---|---|---|
| 1. Save the BCM as-built backup. | https://forum.forscan.org/viewtopic.php?t=17208 | 1 |
| 2. Write the new tire size (and axle ratio if changed) to the BCM. | see section 1 | 2+ |
| 3. Restart (key cycle). | https://forum.forscan.org/viewtopic.php?p=24244 | 1 |
| 4. PCM "Module initialization / Relearn vehicle data". | https://forum.forscan.org/viewtopic.php?p=24244 ; https://forum.forscan.org/viewtopic.php?p=34266 | 2+ |
| 5. TCM relearn if FORScan offers it separately. | https://forum.forscan.org/viewtopic.php?p=24244 | 1 |
| 6. Restart, then clear P160A and other codes in PCM, TCM and BCM. | https://forum.forscan.org/viewtopic.php?p=24244 ; https://forum.forscan.org/viewtopic.php?p=82897 | 2+ |
| 7. Expect firmer shifts for several days while the adaptive strategy relearns. | https://static.nhtsa.gov/odi/tsbs/2016/SB-10095956-2532.pdf | 1 |
| Reports that the relearn option is missing in the menu on a 2022 Tremor and that a 2017 Raptor needed Ford's IDS to clear its wrench light show this step may not always be available. | https://www.f150gen14.com/forum/threads/forscan-issue-no-module-initialization-relearn-option-to-clear-p160a-code.52904/ ; https://forum.forscan.org/viewtopic.php?p=24244 | 1 each |
| Reports of TPMS resetting on its own after the change: one poster. | https://forum.forscan.org/viewtopic.php?p=70640 | 1 |

The relearn is a service routine that the tool would have to issue itself. Its UDS routine identifier was not found in anything I read. A capture of FORScan's traffic while it runs the step is the usual way to learn it: https://github.com/meatpiHQ/wican-fw/issues/642 describes the capture method for PIDs, and the same approach applies to routines.

### Extended licence

| Fact | Grade | Source |
|---|---|---|
| The Extended licence unlocks Module Configuration, Module Configuration (AS BUILT format), Central Configuration, Module Reset/Configuration (needed to learn central configuration changes) and PATS programming. Reading, DTCs, live data, tests and most service functions do not need it. | 2+ | https://forum.forscan.org/viewtopic.php?t=836 (marked outdated) ; https://forscan.org/faq.html |
| A free two-month Extended licence can be issued to anyone with a forum account, renewed when it lapses; one-year and three-year paid licences are sold through a partner. | 1 | https://forscan.org/faq.html |
| A search result for forscan.org says paid sales were suspended on 4 March 2022. The FAQ I fetched still describes paid licences. Conflict; check the FORScan site. | conflict | https://forscan.org/index.html (search excerpt) |
| Configuration and programming run only in FORScan for Windows; the iOS and Android builds cannot do them. FORScan names OBDLink EX as its recommended USB adapter for Windows and MX+ for the mobile versions. | 1 | https://forscan.org/home.html |

Consequence for the project (inferred): decision 4 says no Windows laptop is available now. FORScan's write functions need Windows and the Extended licence, but the tool will send its own UDS writes, so the licence matters only if FORScan is used as a comparison, a rollback path, or a source of captured routines.

## 8. PCM and TCM configuration, in full

| Item | What the sources give | Grade | Source |
|---|---|---|---|
| Tire and axle in the PCM | HP Tuners shows revolutions per mile and rear gear ratio as PCM calibration entries, with a "learn from BCM" option and minimum and maximum circumference limits. A 2016 F-150 5.0 owner confirmed the default is learn from BCM. | 1 | https://forum.forscan.org/viewtopic.php?p=82897 |
| HP Tuners' old position | In 2016 staff said the 2015 F-150 speedometer "cannot be changed via the calibration currently"; they later said it was a work in progress. Current support not checked. | 1 | https://forum.hptuners.com/showthread.php?p=421884 |
| TCM tire and axle | TIRESIZE (1/min), AXLE, TRAN_RAT PIDs on a 2013 6R80 TCM; same quantities as the BCM value | 1 | https://forum.hptuners.com/showthread.php?p=779318 |
| Axle limits in the PCM | Posters report the relearn rejects values outside a window; one says 3.15 to 3.73 on certain PCMs, another says an untuned PCM allows it. | conflict | search excerpt of https://www.f150forum.com/f118/speedometer-correction-547557/ |
| Older Ford code | P1635 (tire or axle out of range) in a 2008 to 2010 bulletin is tied to a wrong programmable module installation or a modified calibration. | 1 | https://vehicleservicepros.com/tsbs/article/53096521/mitchell-1-configuring-ford-mustang-module-properly (excerpt) |
| Shift strategy | The 2.7L uses an adaptive shift strategy that relearns after a reset, with firmer shifts for days. Ford issued a reflash for 2016 2.7 trucks built on or after 18 Dec 2015 (A/C fault, TSB 16-0149), so calibration levels differ by build date. | 1 | https://static.nhtsa.gov/odi/tsbs/2016/SB-10095956-2532.pdf |
| Torque converter | TCM PIDs for slip actual and desired (TC_SLIPACT, TC_SLIPDSD), lock-up (1E24), TCC ratio (1E15). See `logging-diagnostics.md` | 1 | https://forum.hptuners.com/showthread.php?p=779318 ; https://github.com/meatpiHQ/wican-fw/issues/642 |
| Engine and transmission control module | Cobb: on 2018 to 2020 trucks the 2.7 has one combined module; on 3.5L 2017 to 2019 the ECU and TCM are separate. For the 2016 2.7 and 6R80, a separate TCM is expected, unconfirmed. | 1 | https://cobbtuning.atlassian.net/wiki/x/FAA7V (excerpt) |
| PCM processor | The 2017 2.7 PCM is listed as a TC1797; 2015 and 2016 not listed. | 1 | https://forum.hptuners.com/showthread.php?p=375786 |
| Strategy and calibration ID of the 2016 2.7 | Not on the web. Read mode 09 PID 04 and the F1xx DIDs from the truck. | | `logging-diagnostics.md` section 5 |

## 9. Open questions only a read from the truck settles

| Question | How |
|---|---|
| What is in BCM 726-12-01 now: the tire value, whether it equals nominal x 0.967 of the real tires, and the axle group | Read the as-built block and the BdyCM configuration |
| Axle ratio actually fitted (door or axle tag, window sticker, TCM AXLE PID) and whether the stored ratio matches | Read TCM and PCM values; compare with the axle tag |
| Whether the PCM and TCM copies match the BCM (revolutions per mile) | Read PCM and TCM stored tire values; compare 1,609,344 / mm |
| Whether an ABS tire or revolutions-per-mile entry exists on a 2016 F-150 | Read ABS configuration |
| Which source the cluster speedometer follows (BCM, ABS, PCM, TCM output shaft) | Compare all speed PIDs with GPS at steady speeds |
| Whether the truck has SYNC 3 or MyFord Touch, the camera and auto high beam, and which lamp type | Read APIM, IPMA and BCM lamp configuration; look at the lamp markings |
| The stored TPMS recommended pressure and low-pressure threshold | Read BCM configuration |
| The UDS routine identifier for the PCM and TCM relearn | Capture FORScan running it, or read the service data if obtainable |
| Whether the 6R80 TCM is a separate module at 0x7E1 | Tester-present to 0x7E1 |
| The battery voltage FORScan or the PCM treats as the floor for writes | Test by observing behaviour while on a maintainer; nothing numeric in the sources |
| Whether the DTCs listed in `logging-diagnostics.md` section 7 are present now | Read DTCs from every module |
