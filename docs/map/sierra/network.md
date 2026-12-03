# 2021 GMC Sierra 1500 (3.0L Duramax LM2): network map

Desk research, 2026-10-28. Nothing here was read from the truck. Decision register items 1b, 3 and 5a apply (see [decisions.md](../../decisions.md)).

Confidence codes used in every table: 2+ means confirmed by two or more independent sources; 1 means single source; inf means inferred (the reasoning is stated). Every row carries its URL. Some web pages were summarised by a fetch tool and not read as raw text; those are marked "summary" in the Source column. Primary documents read as text: the GM TechLink PDF, the GM bulletins hosted by NHTSA, the OBDb JSON, the OBDLink reference manual (FRPM) and the opendbc source.

## 1. Architecture: Global A, not VIP (Global B)

| Fact | Conf | Source |
|---|---|---|
| The 2021 Sierra 1500 and Silverado 1500 use GM Global A. VIP (Global B) arrives in the 1500 pickups with the 2022 model year refresh. | 2+ | GM TechLink, Mid-March 2021, lists VIP as "2020-2022 Corvette, CT4, CT5 and 2021-2022 Tahoe, Suburban, Yukon, Escalade and Envision" and calls the older system "the current Global A system": [PDF](https://gm-techlink.com/wp-content/uploads/2021/04/GM_TechLink_06_Mid-March_2021.pdf). GM TechLink later VIP list names Silverado 1500 and Sierra 1500 only from 2022: [gm-techlink.com/?p=17168](https://gm-techlink.com/?p=17168) (summary). HP Tuners sells the E46 ECM service for 2020-2022 LM2 trucks "non-Global B" and a separate E66 service for Global B LM2 trucks: [E46](https://www.hptuners.com/?p=855157) (summary), [E66](https://www.hptuners.com/?p=1210365) (summary). |
| The 2021 truck answers diagnostics on 11-bit CAN IDs (ECM 0x7E0, TCM 0x7E2, BCM 0x241). The 2022 diesel captures in the same project use 29-bit headers (DA11, DA18, DA28, DA40). That is consistent with Global B moving to extended addressing. | 1 (OBDb) plus inf | OBDb Silverado 2021 and 2022 test captures: [OBDb/Chevrolet-Silverado-1500](https://github.com/OBDb/Chevrolet-Silverado-1500/tree/main/tests/test_cases). The Global B reading of the 29-bit headers is my inference. |
| The 2019 to 2020 new-model Silverado and Sierra have a "Central Gateway Module" that sets B2B0D or B2B0E when it cannot talk to the HSLAN or LSLAN. | 1 | GM PI0546A hosted by NHTSA: [MC-10174439-9999.pdf](https://static.nhtsa.gov/odi/tsbs/2020/MC-10174439-9999.pdf). |
| 2019 new-model pickups have a Gen 3 serial data gateway (SDGM) that blocks direct DMM access to the primary HS GMLAN at DLC pins 6 and 14 and isolates the other networks from the DLC. A scan tool (GDS2 with MDI 2 for dealers, or a capable aftermarket tool) is needed. | 1 | [diag.net, GM Network Diagnostic Opportunities](https://diag.net/discussion/sk90xwogkn4uahsgwb9015qcpz) (summary). |
| LS GMLAN on DLC pin 1 marks a Global A vehicle; Global B vehicles do not use LS GMLAN or MOST. | 2+ | diag.net as above; TechLink PDF above ("Low speed General Motors Local Area Network (GMLAN) networks are no longer used in VIP vehicles"). |
| Open-source driving software treats the 2020 and 2021 Silverado and Sierra 1500 as one Global A platform with Global A DBC files (powertrain, powertrain_expansion, chassis, object, lowspeed). | 1 | [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/gm/values.py) (MIT, last commit 2026-10-28). |
| The cut line inside model year 2022 is not settled by these sources (HP Tuners lists E46 for 2020-2022 and E66 for 2022-2022.5). It does not touch a 2021 truck. | 1 | HP Tuners pages above. |

Open item: the VIN, the build date and a first scan settle this for the actual truck (see section 8).

## 2. What Global A versus Global B changes for module access

| Aspect | Global A (2021 Sierra) | Global B / VIP (2022 and later) | Conf | Source |
|---|---|---|---|---|
| Buses | HS GMLAN CAN, LS GMLAN single wire CAN on pin 1, possibly MOST | Two-wire CAN (and CAN FD), automotive Ethernet (100 and 1000 Mbit/s), LIN, no LS GMLAN | 2+ | TechLink PDF; diag.net |
| Gateway | Gen 3 SDGM isolates networks from the DLC | K56 serial data gateway isolates secure from unsecured networks and "must know and learn the control modules" (SPS learn procedure) | 2+ | TechLink PDF; diag.net |
| Dealer programming tool | Not stated in sources read; independents report J2534 pass-through working (forum and vendor claims) | MDI 2 (EL-52100) required; MDI 1 cannot | 1 | TechLink PDF; [eLinehub page](https://elinehub-website.pages.dev/chevrolet-gm-mdi2-remote-diagnostics-programming/) (vendor, summary) |
| Authentication after programming | Not documented in sources read for Global A; SecurityAccess seed and key per module (see protocol.md) | SDAC handshake (DTC U1962 when it fails); a podcast summary says it involves GM server verification | 1 | [GM TechLink SDAC](https://gm-techlink.com/?p=20327) (summary); [podcast page](https://getcarcurious.com/episodes/345-gm-global-b-vip-architecture) (summary) |
| ECM diagnostic addressing | 11-bit, 0x7E0 request and 0x7E8 response | 29-bit, header DA11 (request 0x18DA11F1, response 0x18DAF111 by the ISO 15765-4 pattern) | 1 plus inf | OBDb captures; the CAN ID expansion is mine, patterned on the `STCFCPA 18DA10F1, 18DAF110` example in the [OBDLink FRPM](https://www.obdlink.com/frpm/) |
| Commercial tuner access | HP Tuners E46 and T93 send-in services; BCM edits by mail-in or OBD flash | HP Tuners E66, E90, E99 send-in services; vendor tools list the 2022.5 trucks as excluded | 2+ | HP Tuners pages in features and security files; [BT DieselWorks AutoSync-LE](https://www.btdieselworks.com/products/2020-t1xx-autosync-g2-bcm-flash-tool); [WAMS](https://www.whiteautoandmedia.com/product/silverado-sierra-bcm-programming-2019-2023/) |
| Described as encrypted | No source read says the Global A E46 or T93 is encrypted. HP Tuners calls them "locked". | A syndicated press report calls the Global B ECM and TCM units encrypted | 1 | [HP Tuners services](https://www.hptuners.com/?p=724257) (summary); [press summary via search](https://nordot.app/1043903979620811020) (not opened) |

Consequence for the design: the Global A profile is plain 11-bit ISO 15765 on the DLC through a gateway. It needs no Ethernet, no CAN FD and no SDAC. A Global B profile is a different transport (29-bit, CAN FD, server-backed authentication) and the MX+ and MX WiFi cannot do CAN FD (FRPM lists no CAN FD preset).

## 3. Buses and bit rates

| Bus | DLC pins | Bit rate | Conf | Source |
|---|---|---|---|---|
| HS GMLAN (OBD-II CAN, DLC side) | 6 (CAN H) and 14 (CAN L) | 500 kbps, 11-bit IDs | 2+ | [OBDLink FRPM](https://www.obdlink.com/frpm/) presets 31 to 34 ("500kbps"); [GM-ECU-Simulator README](https://github.com/hjtrbo/GM-ECU-Simulator) ("GM normal-mode rate (500 kbit/s, 11-bit)"); [ECM-seedkey-decoder README](https://github.com/malibuw/ECM-seedkey-decoder) (GMLAN at 500 kbps) |
| LS GMLAN (single-wire CAN, SWCAN) | 1 | 33.3 kbps | 2+ | OBDLink FRPM presets 61 to 64 ("33.3kbps", "connected to OBD port pin 1"); TechLink PDF (low speed GMLAN exists on Global A by contrast) |
| Chassis, expansion and object buses | Not on the DLC | Not found | 1 | The DBC file names in [opendbc/dbc](https://github.com/commaai/opendbc/tree/master/opendbc/dbc): gm_global_a_chassis, gm_global_a_powertrain_expansion, gm_global_a_object, gm_global_a_lowspeed. No source gives pins or rates for the 2021 truck. |
| MS-CAN (pins 3 and 11) | 3 and 11 | 125 kbps | n/a | Ford network in the FRPM; no source says GM Global A trucks use it |
| MOST | none | n/a | 1 | diag.net says MOST is Global A only; no source says the 2021 Sierra has it |

Not established: whether pin 1 is live on the 2021 Sierra at the DLC (diag.net says all LS GMLAN access is protected by the SDGM), and whether pins 12 and 13 or 3 and 11 carry any bus. These need the wiring diagram for the VIN or a voltage and termination check on the vehicle. Marked as open question Q2 below.

## 4. Module map (2021 Sierra 1500, LM2 build)

Request and response CAN IDs below are 11-bit. GM non-powertrain modules answer at request ID plus 0x400 (BCM 0x241 to 0x641, front camera 0x24B to 0x64B). Source for the offset: [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/gm/values.py) (`GM_RX_OFFSET = 0x400`, camera at 0x24b). The powertrain modules use the ISO 15765-4 style 0x7E0 to 0x7E8 pairing instead.

| Module | GM designation | Request | Response | Bus path | Conf | Source |
|---|---|---|---|---|---|---|
| ECM (LM2 E46; VIN master on VIP, see Q4) | K20 | 0x7E0 (functional 0x7DF for legislated OBD) | 0x7E8 | HS GMLAN via gateway | 2+ | OBDb Silverado and Sierra 2021 captures (`7E0.7E8.22xxxx`): [Silverado](https://github.com/OBDb/Chevrolet-Silverado-1500/tree/main/tests/test_cases/2021/commands), [Sierra](https://github.com/OBDb/GMC-Sierra-1500/tree/main/tests/test_cases/2021/commands); designation K20_ECM in [opendbc DBC](https://github.com/commaai/opendbc/blob/master/opendbc/dbc/generator/gm/gm_global_a_powertrain.dbc). E46 as the LM2 ECM: [HP Tuners](https://www.hptuners.com/?p=855157) (summary) and [HP Tuners controller list](https://files.hptuners.com/tdn/app/Content/Supported_Controllers.htm) ("E46 - Diesel"). Gas-truck captures show the addressing; the diesel ECM is inferred to answer the same way. |
| TCM (T93, 10L80 ten-speed; LM2 only pairs with 10L80) | T93 (HP Tuners name) | 0x7E2 | 0x7EA | HS GMLAN via gateway | 2+ | OBDb 2021 captures `7E2.7EA.221940` (Silverado) and `7E2.7EA.22199A` (Sierra), links above. T93 for 8 and 10-speed: [HP Tuners E46/T93 release](https://www.hptuners.com/?p=869630) (summary). LM2 with 10L80: [GM Authority via search summary](https://gmauthority.com/blog/gm/gm-engines/lm2/) (page returned 403 on direct fetch; 1 source). |
| BCM | K9 | 0x241 | 0x641 | HS GMLAN via gateway | 2+ | OBDb 2021 captures `241.641.22xxxx` in both repos; K9_BCM in [opendbc DBC](https://github.com/commaai/opendbc/blob/master/opendbc/dbc/gm_global_a_lowspeed_1818125.dbc) |
| Front camera module | K109 FCM | 0x24B | 0x64B | not mapped | 1 | opendbc values.py (extra ECU `0x24b`, rx offset 0x400, used for the 2020-21 Silverado and Sierra camera ACC trucks) |
| Reductant control module (DEF dosing, LM2-specific) | K115 | unknown | unknown | not mapped | 1 | GM bulletin 22-NA-150, "Update the K115 Reductant Control Module": [MC-10244205-0001.pdf](https://static.nhtsa.gov/odi/tsbs/2023/MC-10244205-0001.pdf) |
| Central or serial data gateway | SDGM (Gen 3) | unknown | unknown | joins DLC HS bus to isolated buses | 1 | PI0546A and diag.net above |
| EBCM (brakes, ABS, ESC) | K17 | unknown for 2021 (2022 Global B capture uses header DA28) | unknown | chassis (inferred) | 1 | K17_EBCM in [opendbc chassis DBC](https://github.com/commaai/opendbc/blob/master/opendbc/dbc/gm_global_a_chassis.dbc); DA28 wheel speed capture in OBDb 2022 (Global B) |
| Power steering control module (EPS) | K43 PSCM | unknown | unknown | chassis (inferred) | 1 | opendbc chassis DBC |
| SDM, airbag | not found | unknown | unknown | unknown | none | no public source found |
| IPC (instrument cluster) | not found | unknown | unknown | unknown | none | no public source found |
| Infotainment head unit (radio) | A11 on VIP; Global A designation not found | unknown | unknown | unknown | none | TechLink PDF names A11 Radio for VIP only |
| HVAC control | not found | unknown | unknown | unknown | none | no public source found |
| Trailering and trailer brake module, camera modules, park assist | K182 PACM (park assist) appears in opendbc; others not found | unknown | unknown | unknown | 1 | opendbc chassis DBC lists K182_PACM; no IDs |
| Active safety control (ASCM) | K124 | unknown | unknown | chassis (inferred) | 1 | opendbc; not fitted on the camera ACC trucks per values.py comments |
| Telematics (OnStar) | K73 TCIC | unknown | unknown | unknown | 1 | opendbc lowspeed DBC |
| Dealer-installed accessories and others | n/a | n/a | n/a | n/a | n/a | The SDGM must "learn" added modules (TechLink PDF), so the module list is truck-specific |

What no source gives: request and response IDs for the IPC, radio, HVAC, SDM, trailering, park assist, EBCM, EPS, reductant module or gateway on a 2021 truck. Verification route: on first connection the tool should send a non-destructive read (ReadDataByIdentifier, Section 5 of protocol.md) to a candidate range and record which IDs answer. A decode of the exact RPO list on the glovebox label (see Q1) predicts which optional modules exist; TechLink says a scan tool shows "No Communication" for modules the truck does not have.

## 5. Which adapter reaches which bus

Primary source for all adapter facts: the [OBDLink Family Reference and Programming Manual](https://www.obdlink.com/frpm/) (FRPM, revision D, copyright 2025). Also [OBDLink MX+ product page](https://www.obdlink.com/products/obdlink-mxp/) (summary).

| Bus | OBDLink MX+ (STN2256, Bluetooth) | OBDLink MX WiFi (STN1152) | Conf | Source |
|---|---|---|---|---|
| HS GMLAN, pins 6 and 14 | Yes | Yes | 2+ | FRPM device table: both "OBD to ... w/ support for MS CAN and SW CAN" and all legislated protocols; MX+ product page |
| LS GMLAN single-wire, pin 1 | Yes | Yes | 2+ | FRPM device table (STN1152 and STN2256) and protocol table ("Single Wire CAN ... OBD port pin 1") |
| MS-CAN, pins 3 and 11 | Yes | Yes | 2+ | same |
| CAN FD, Ethernet, LIN, MOST | No | No | 1 | FRPM lists no preset for them |
| Chassis, expansion, object buses | No (not on the DLC) | No | inf | Not on the DLC per the bus table; reachable only if the gateway forwards diagnostics |
| Available now | Active product | Obsolete (STN1152, out of production) | 1 | FRPM device status column |

Limits that matter to the engine:

| Limit | Value | Conf | Source |
|---|---|---|---|
| Active CAN channels at one time | 1 of HS, MS or SW (one CAN peripheral mapped to different pins) | 1 | FRPM section 8.6 |
| Max message size on MX+ | 4 KB per message | 1 | FRPM STPX table |
| Sleep inhibitor on MX+ | Prevents sleep for 5 minutes after each CAN message seen | 1 | FRPM section 15.8 |
| Receive-only monitoring | `STCMM 0` receives without CAN ACK; default `STCMM 1` acknowledges | 1 | FRPM STCMM |
| MX WiFi IP address and TCP port | Not confirmed (generic ELM327 Wi-Fi adapters use 192.168.0.10:35000) | none | open question Q5 |
| OBDLink consumer app | Has no live-parameter requests for Chevrolet; reads and clears OEM DTCs only. Irrelevant to this tool. | 1 | [OBDLink support](https://support.obdlink.com/support/solutions/articles/43000711154) (summary) |

## 6. STN command sequences for the Global A profile

Commands are exact strings from the FRPM. ELM327 AT commands (`ATZ`, `ATE0`, `ATH1`, `ATSH`) are stated to be fully supported on the same page.

| Purpose | Command string | Notes | Source |
|---|---|---|---|
| Select HS GMLAN, 11-bit, 500 kbps | `STP 33` | ISO 15765, 11-bit Tx, 500 kbps, DLC 8 | FRPM STP table |
| Select raw 11-bit CAN at 500 kbps (monitoring) | `STP 31` | ISO 11898 11-bit var DLC | FRPM |
| Select single-wire GMLAN, 11-bit, 33.3 kbps | `STP 63` | raw form is `STP 61` | FRPM |
| Open the protocol | `STPO` | | FRPM |
| Set header for one module | `ATSH 7E0`, `ATSH 7E2`, `ATSH 241` | ELM327 compatible | FRPM |
| Flow control pair for IDs outside the 0x7E0 pattern | `STCFCPA 241, 641` | needed for multi-frame replies from the BCM; syntax shown as `STCFCPA 7E0, 7E8` | FRPM STCFCPA |
| One-shot request with timeout and expected reply count | `STPX h:7E2, d:221940, t:200, r:1` | h header, d data, t timeout ms, r response count; same syntax as the manual's `STPX h:686AF1, d:0100, t:50, r:1` | FRPM STPX |
| Response filter | `STFPA 7E8, 7FF` (pass filter pattern and mask) | | FRPM |
| Set a custom CAN baud rate | `STPBR <bps>`, read back with `STPBRR` | CAN and ISO presets only | FRPM |
| Passive monitor of the DLC bus | `STCMM 0` then `STM` or `STMA` | stop by sending any character | FRPM |
| Single-wire transceiver mode | `STCSWM <mode>` | mode is a bit-encoded 0 to 8 value; per-value meaning not read | FRPM |
| Global B 29-bit (not for this truck) | `STP 34` and `STCFCPA 18DA11F1, 18DAF111` | for the 2022 refresh profile | FRPM; ID expansion inferred |

## 7. Per-module reach summary

| Module | Reachable with MX+ or MX WiFi | Route |
|---|---|---|
| ECM, TCM, BCM | Yes, by reading (confirmed by third-party captures on the 2021 trucks; the adapter in those captures is not stated) | `STP 33`, then `ATSH`, `STCFCPA`, `STPX` |
| All other modules | Presumed yes through the gateway if it forwards the request; unconfirmed | same, after the ID is discovered |
| Chassis-bus-only traffic (wheel speed, steering angle) | Not directly; the DLC bus carries what the gateway forwards | read through the owning module's DIDs |

## 8. Open questions only the truck or its VIN can settle

| # | Question | How it is settled |
|---|---|---|
| Q1 | Exact RPO list, build date and Global A status | VIN decode and glovebox RPO label; a first `0100` and a `1A 90` VIN read (see protocol.md) to confirm 11-bit addressing |
| Q2 | Is pin 1 live at the DLC and are pins 3, 11, 12, 13 populated | wiring diagram for the VIN, or a termination resistance check |
| Q3 | Request and response IDs of the IPC, radio, HVAC, SDM, EBCM, EPS, trailering, park assist, reductant module and gateway | functional scan on the vehicle |
| Q4 | Which module is the VIN master (GM bulletins say ECM for "VIP vehicles" and BCM for "GEM vehicles"; GEM is not defined in the bulletin and I infer it means non-VIP) | read VIN DID from ECM and BCM and compare; [bulletin 22-NA-150](https://static.nhtsa.gov/odi/tsbs/2023/MC-10244205-0001.pdf) |
| Q5 | MX WiFi address and port, and whether the adapter chosen is MX+ or MX WiFi | the adapter in hand |
| Q6 | Whether the gateway filters any non-GM request (service or DID) from the DLC | trial reads, then a write dry-run only after the user approves |
