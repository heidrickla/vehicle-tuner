# 2021 GMC Sierra 1500 (LM2): module protection, public research, commercial tools and the legal frame

Desk research, 2026-10-28. Nothing here was read from the truck. This file describes what protects each module and where the public sources are. It reproduces no key tables, algorithm constants or seed-to-key code, and it holds no emissions-defeat material (decision 2). Decision 1c puts access work after the map, on a spare bench module before the daily driver, and decision 7 keeps writes out until the map is complete. Confidence codes: 2+ two or more independent sources; 1 single source; inf inferred (reason stated). "summary" means a fetch tool or search summarised the page and I did not read the raw text.

## 1. What is known, in short

| Statement | Conf |
|---|---|
| Reading live data and DTCs from the ECM, TCM and BCM needs no SecurityAccess step. Third-party captures show 0x22 reads answered on all three. | 2+ |
| Writing flash or calibration is gated. Every commercial route for the LM2 ECM and the T93 TCM is a send-in service that modifies the module, and the BCM routes are a mail-in service or a plug-in tool with a separate unlock. | 2+ |
| Which gate a 2021 module uses (seed width, algorithm family, signed or encrypted image, bootloader) is not public for the E46, the T93 or the BCM. | 1 (absence) |
| Global A SecurityAccess in open source: two-byte seeds on older Delco families and five-byte seeds on later ones (E88 and E92 families); the E46 is inferred to be five-byte. | 1 plus inf |
| Global B (2022 and later) adds a cryptographic handshake between modules (SDAC), key-off programming verified with a GM server, CAN FD and the MDI 2. This truck is Global A. | 1 |
| The DMCA exemption covers the act of circumvention for diagnosis, repair or lawful modification of a lawfully acquired vehicle. It does not cover tools that are distributed, subscription-service software, other copyrighted works, or other laws such as DOT and EPA rules. | 2+ |

## 2. Protection per module class on the 2021 truck

| Module | Request and response IDs | Reads | What gates writes (known) | Seed and key size | Signed or encrypted flash | Server-side authorization | Commercial route | Conf |
|---|---|---|---|---|---|---|---|---|
| ECM (E46, LM2) | 0x7E0 and 0x7E8 | open (captures show 0x22 and J1979 answered) | HP Tuners treats a stock E46 as locked: it sells a one-time send-in upgrade after which VCM Suite can read and write the module over the DLC. The upgraded module is then tied to HP Tuners software, and a license is bound to the interface. | not found for the E46; Global A five-byte seeds are documented on the E88 and E92 families | not found | none known on Global A for flashing; GM SPS2 downloads are per VIN from GM servers | HP Tuners E46 service, $399.99, then 6 credits; EZ Lynk claim in section 4 | 1 |
| TCM (T93, 10L80) | 0x7E2 and 0x7EA | open | HP Tuners offers an unlock for the original TCM, an unlock with VIN pre-programming, or a pre-unlocked unit. After a swap, a Replace TCM function runs in VCM Scanner to avoid valve body errors. | not found | not found | same as ECM | HP Tuners T93, $199.99, $299.99 or $399.99, then 4 credits; Flex bench unlock claim in section 4 | 1 |
| BCM (K9) | 0x241 and 0x641 | open (tire data, captures) | A BCM calibration can be flashed over the DLC by a plug-in tool when a separate BCM unlock software ($35) is added for some functions, or the module can be mailed in. The BCM holds the truck's security, key and mileage data. | not found | not found | none known; BCM is the VIN master on some vehicles | WAMS mail-in; BT DieselWorks AutoSync-LE | 1 |
| Reductant control module (K115), EBCM (K17), power steering (K43), gateway, IPC, radio, HVAC, others | unknown for 2021 (network.md Q3) | unknown | not found | not found | not found | not found | none found | none |

Sources for the table: [HP Tuners E46 service](https://www.hptuners.com/?p=855157) (summary), [HP Tuners T93 and E46 release, 8 March 2023](https://www.hptuners.com/?p=869630) (summary), [HP Tuners ECM, PCM and TCM services explained](https://www.hptuners.com/?p=724257) (summary), [VSE LM2 ECM and TCM instructions (HP Tuners flow, read as text)](https://runvse.com/content/LM2%20ECM-TCM%20Flash%20Instructions.pdf), [WAMS](https://www.whiteautoandmedia.com/product/t1-pickup-custom-bcm-programming/) (summary), [AutoSync-LE](https://www.btdieselworks.com/products/2020-t1xx-autosync-g2-bcm-flash-tool) (summary), and the OBDb 2021 captures cited in logging-diagnostics.md.

Details behind the table:

| Fact | Conf | Source |
|---|---|---|
| The LM2 in a Global A truck uses the E46 ECM; Global B LM2 applications (2021 and later SUVs, 2022 and later trucks) use the E66. | 2+ | [HP Tuners E46 page](https://www.hptuners.com/?p=855157) (2020-2022 LM2, "non-Global B"); [HP Tuners forum thread](https://forum.hptuners.com/showthread.php?p=812331) (search summary) |
| HP Tuners describes the E46 service as an upgrade of the original module, not an "unlock". The module must be fully working with no physical damage or broken tabs or connectors. | 1 | HP Tuners E46 page (summary) |
| The HP Tuners release for the T93 and E46 says nothing of an unlock step for the E46, and its help text says the E46 and T93 need an RTD3 or newer device in the diagnostic app. | 1 | [release](https://www.hptuners.com/?p=869630) (summary); [supported controllers list](https://files.hptuners.com/tdn/app/Content/Supported_Controllers.htm) (summary) |
| HP Tuners states that after service the module "will only be compatible with" its tuning software, and that an upgraded module returned to the same vehicle needs no immobilizer relearn, crank relearn or Replace ECM step. | 1 | [services explained](https://www.hptuners.com/?p=724257) (summary) |
| The VSE LM2 flow reads the ECM and the TCM with separate Read Vehicle runs over the DLC (with the other module marked Do Not Read each time), writes the ECM with "WRITE ENTIRE" in 8 to 9 minutes, and licenses the ECM and TCM separately. | 1 | VSE instructions above (read as text) |
| The module-to-module security on Global A is described by a podcast host as "simpler, PIN-based", and on Global B as a cryptographic SDAC handshake with key-off programming verified by a GM server, CAN FD and an MDI 2. The transcript did not load; this is the page's generated summary. | 1 | [Automotive Diagnostic Podcast 345](https://getcarcurious.com/episodes/345-gm-global-b-vip-architecture) (summary) |
| GM describes SDAC as a security handshake between modules, run after "Replace and Program"; DTC U1962 sets when it fails and can prevent starting. | 1 | [GM TechLink SDAC article](https://gm-techlink.com/?p=20327) (summary) |
| Press coverage says HP Tuners "cracked" the encrypted ECMs and TCMs of Global B. HP Tuners' own Global B page does not mention encryption; it describes a send-in service per controller and MPVI4. | 1 | [Muscle Cars & Trucks](https://www.musclecarsandtrucks.com/they-did-it-hp-tuners-cracks-gm-global-b-will-now-support-c8-corvette-new-trucks-cadillacs/) (summary); [HP Tuners Global B](https://www.hptuners.com/gmglobalb) (summary) |
| No source read states a seed or key size for Global B. | 1 (absence) | n/a |

What the SecurityAccess facts look like in open source (described, not reproduced): the handshake is the standard two-step request of a seed and return of a key. Each module is assigned a one-byte algorithm identifier; the identifier selects among a family of fixed arithmetic and bit-operation transforms; five-byte variants use a per-identifier parameter set. Three wrong keys give a lockout with a delay. The community decoder warns to test one key at a time and to stop after an invalid-key reply. Sources are in protocol.md section 4: [GM-ECU-Simulator security README](https://github.com/hjtrbo/GM-ECU-Simulator/blob/main/Core/Security/README.md) and [ECM-seedkey-decoder](https://github.com/malibuw/ECM-seedkey-decoder).

## 3. Public research

| Item | Type | License | What it covers | GM Global A? | Source |
|---|---|---|---|---|---|
| hjtrbo/GM-ECU-Simulator | GitHub, C# | dual: AGPL-3.0 personal use, paid for business | Simulated SecurityAccess for E38, E67, E92 and T43 families; the E92 five-byte cipher said to be recovered through a logging proxy and checked against 7 pairs; README says AI-written | partly (five-byte families) | [repo](https://github.com/hjtrbo/GM-ECU-Simulator) |
| malibuw/ECM-seedkey-decoder | GitHub, Python | none stated | Five-byte seed to five-byte key for a Delco E88 on Global A with an OBDLink MX+ | yes (E88) | [repo](https://github.com/malibuw/ECM-seedkey-decoder) (summary) |
| hjtrbo/GM-Security-Tester, kompumaster/E38-KEYFCKR | GitHub, C# and C | none stated | E38 two-byte seed and key through J2534; the second is a brute-force tester | no (E38) | [GM-Security-Tester](https://github.com/hjtrbo/GM-Security-Tester), [E38-KEYFCKR](https://github.com/kompumaster/E38-KEYFCKR) |
| PCM Hacking forum threads | forum | none | Discussion of GM five-byte seed and key, algorithm numbers, PCM Hammer | partly | [pcmhacking.net](https://pcmhacking.net) (403 on fetch; search summaries only) |
| "Comprehensive Experimental Analyses of Automotive Attack Surfaces" (Checkoway et al., USENIX Security 2011); Koscher et al., IEEE S&P 2010 | papers | copyright, open access | Early attack-surface studies including remote paths into a vehicle; they do not cover GM Global A SecurityAccess. The Koscher paper's title appeared in search results and I did not read it | no | [USENIX PDF](https://static.usenix.org/event/sec11/tech/full_papers/Checkoway.pdf) |
| Black Hat Asia 2026, Jianchi, "AlgoBuster" | conference slides | copyright | Attack vectors against UDS service 0x27 in general: firmware extraction, hard-coded key recovery, fault injection, weak seed entropy. Not GM-specific. I did not read the slides (the fetch exceeded its size limit), only the search excerpt. | no | [slides](https://i.blackhat.com/Asia-26/Presentations/BHAS26_Jianchi_AlgoBuster.pdf) |
| icanhack.nl ECU flashing knowledge base | web page | not stated | A generic UDS reflash sequence and four levels of image protection (CRC only; signed updates verified in the bootloader; secure boot with a symmetric CMAC in a hardware security module; secure boot with an asymmetric signature). Names Ford, Audi and VW schemes. GM is not mentioned. | no | [page](https://icanhack.nl/knowledge-base/reverse-engineering/ecu-flashing/) (summary) |

Searched for and not found: a conference talk, paper or repository on the E46 or T93 SecurityAccess, on GM Global A bootloader or flash image protection, on reverse engineering SDAC, or on decrypting Global B calibrations. Conf 1 (absence of results from the search tool used). GM-specific public work is community code for older Delco families and one commercial vendor's practice.

## 4. What commercial tools are documented to do on this platform

| Tool | Documented for the 2021 LM2 | Mechanism as documented | Price and licensing | Source |
|---|---|---|---|---|
| HP Tuners VCM Suite | ECM E46 (2020-2022 Silverado and Sierra 1500, non-Global B); TCM T93 | E46: send the original ECM, receive it upgraded; then license with 6 universal credits. T93: unlock, unlock with VIN pre-programming, or purchase unlocked. Interface MPVI2 or newer on the 2023 release; a later 2024 article for the E66 says MPVI3, and the Global B page says MPVI4. | E46 service $399.99; T93 $199.99, $299.99, $399.99; 4 credits for the TCM | [E46](https://www.hptuners.com/?p=855157), [T93 release](https://www.hptuners.com/?p=869630), [LM2 E66 article](https://www.hptuners.com/?p=1210365), [service table](https://support.hptuners.com/support/solutions/articles/153000064251-does-my-vehicle-modules-require-tcm-pcm-service-) (all summary) |
| HP Tuners Global B | E66, E90, E99, E01, E68, T93, T46 and others on 2020 to 2026 vehicles | Per-controller one-time send-in service, then credits | MPVI4 required | [Global B page](https://www.hptuners.com/gmglobalb) (summary) |
| EFILive | No documentation found for the 3.0L Duramax, E46, T93, Global A or Global B | The EFILive site text and the search results did not mention these. The only EFILive item found covered the 2.8L Duramax. | n/a | [efilive.com](https://www.efilive.com/) (summary); search results |
| EZ Lynk | Reseller listings for a "2019-2022 3.0 LM2 Duramax" EZ Lynk custom tune exist. One forum post says EZ Lynk's latest firmware flashes the E46 without an unlock; the post is secondhand and unverified. | not documented | not documented | [WCFAB listing](https://www.wcfab.com/i-31645889-2019-2022-3-0-lm2-duramax-truck-ez-lynk-custom-performance-ecm-tuning.html); search summary |
| Flex (Magic Motorsport) | T93 TCM: the vendor claims bench-mode programming of the T93 and an OBD path after a bench unlock, in a subscription; EEPROM read and write on the T93. | Bench unlock, then OBD programming. Vendor claim only. | subscription | [tuning-shop.com repost of the vendor news](https://tuning-shop.com/about-us/news/magic-motorsport-news-update-flex-63300/); the vendor page returned 403 |
| WAMS | BCM, 2019-2022 pre-refresh T1 1500 | Mail-in BCM programming | $299.99 headline | features.md section 3 |
| BT DieselWorks AutoSync-LE | BCM | Plug-in OBD flash of a purchased BCM calibration; $35 unlock for extra functions | tool plus tuning purchased separately | features.md section 3 |
| Plug-in calibrators | Rough Country 90045 (speedometer; fitment text lists LM2), Edge Pulsar LT (V8 and 2.7L trucks), Hypertech (2022 to 2024 only) | Vendor claims of changing the ECM or intercepting signals | product price | features.md section 4 |

Replacement ECMs: the dealer route is SPS2 "Replace and Program" (per VIN, files from GM; protocol.md section 5). HP Tuners sells a pre-unlocked T93 and, for some other GM controllers, an exchange unit programmed to the customer's VIN (the exchange offer is for the E41 only). No source offers a pre-unlocked or exchange E46.

## 5. Can a used ECM from a salvage truck serve as a bench target?

| Question | Finding | Conf | Source |
|---|---|---|---|
| Is the module tied to its donor vehicle? | Yes in general. A used ECM from another car has to be programmed to the receiving vehicle's VIN and synchronized with the immobilizer. On one GM example (a 2007 Cadillac CTS), a donor ECM programmed with SPS needed a manual VIN entry, and the theft-deterrent relearn then failed with an error. That is a different platform and year. | 1 | [diag.net thread](https://diag.net/discussion/scul3f3z27dsjwkssl0gpq35mq) (search summary); Acura and Honda parts guides |
| Does that matter for a bench? | For research on the module alone, immobilizer binding only matters if the module will not wake without its partner modules; no source says. A bench rig powers the module and talks to it over CAN, and the wake, ignition and CAN pins for the E46 are not in anything I found. The pinout is in GM wiring service information, which is subscription content and was not searched. | inf | n/a |
| Is there a documented bench read or write for the E46? | None found. For the T93, the Flex vendor claims bench-mode flash access and a bench unlock. | 1 | Flex row in section 4 |
| Is an E46 from a salvage truck likely to be stock? | Unknown. A used unit may already have been through the HP Tuners service, in which case it is tied to VCM Suite and behaves differently from the truck's own module. | inf | HP Tuners services page |
| Does a bench module reduce risk to the truck? | Yes: a lockout counter, a failed flash or an erased calibration happens on a spare. It also leaves the daily driver's module and immobilizer pairing alone. The cost is the harness and the unknown wake sequence. | inf | decision 1c |
| What does a bench need to be the right model of the truck? | The same module family and ideally the same calibration generation: E46 from a 2020 to 2022 Global A LM2 truck, T93 from a 2020 or later 8 or 10 speed transmission (the T93 spans gas and diesel), K9 BCM from a 2019 to 2022 T1. The donor VIN and part number should be recorded when it is bought. | inf | HP Tuners release; logging for part numbers via protocol.md section 3 |

## 6. Legal frame (a summary of the text, not legal advice)

| Point | Detail | Conf | Source |
|---|---|---|---|
| Rule | 17 U.S.C. 1201(a)(1)(A) bans circumventing a technological measure that controls access to a copyrighted work. The Librarian of Congress adopts temporary exemptions every three years; the vehicle exemptions are in 37 CFR 201.40. | 2+ | [Cornell LII, 37 CFR 201.40](https://www.law.cornell.edu/cfr/text/37/201.40) (summary); [Register's Recommendation, October 2024](https://www.copyright.gov/1201/2024/2024_Section_1201_Registers_Recommendation.pdf) (read as text) |
| Paragraph (b)(13) | Covers computer programs contained in and controlling the functioning of a lawfully acquired motorized land vehicle (personal automobiles are listed) when circumvention is a necessary step to allow diagnosis, repair or lawful modification of a vehicle function. | 2+ | same |
| Excluded in (b)(13) | Programs accessed through a separate subscription service; circumvention done to gain unauthorized access to other copyrighted works. The paragraph is no safe harbor from liability under other laws, and names Department of Transportation and Environmental Protection Agency regulations. | 2+ | same |
| Who may act | The (b)(13) text does not name an actor and does not use the word "owner". Paragraph (b)(14), for operational data (diagnostic and telematics data), names vehicle owners and lessees and "those acting on their behalf". The owner-vehicle framing is therefore not a stated element of (b)(13), but a lawfully acquired vehicle is. | 1 | Cornell text (summary) |
| Status | The exemptions were renewed in the ninth rulemaking (final rule effective 28 October 2024, 89 FR 85446) with no opposition to the vehicle renewal. The Office has opened the tenth proceeding for 2027, and a MEMA renewal petition for the vehicle data exemption appears on its 2027 page. | 1 | [Register's Recommendation, section J](https://www.copyright.gov/1201/2024/2024_Section_1201_Registers_Recommendation.pdf); [copyright.gov/1201](https://www.copyright.gov/1201/) (summary) |
| Tools | The Librarian has no authority to exempt trafficking in circumvention tools (1201(a)(2) and 1201(b)) or to excuse contractual obligations or non-copyright laws; the exemptions cover only the act of circumvention. Writing a tool for one's own use is a different question from distributing it. | 2+ | Register's Recommendation, the passage on anti-trafficking prohibitions near pages 11 and 12 (read as text) |
| Consequences for this project | Keep any access code private and out of any published repository; do not use GM's subscription software (SPS2, GDS2, Techline Connect) as the thing being circumvented; limit the target to the user's own lawfully acquired vehicles and a bench module the user owns; keep every change within lawful modification of emissions-certified equipment (decision 2). | inf | rows above |
| Not researched | State law, Clean Air Act tampering provisions and their enforcement, GM's end-user license terms for SPS2, warranty effects, and insurance. The CFR text itself names DOT and EPA rules; I did not read those rules. | n/a | n/a |

## 7. Open questions only the vehicle, a bench module or a lawyer can settle

| # | Question | How it is settled |
|---|---|---|
| Q20 | What seed width and access level does each of the E46, T93 and K9 return to a `27 01` request? | A seed-only request on the truck or a bench module; this is a write-adjacent probe and needs the user's approval under decision 7. Never follow it with a key attempt. |
| Q21 | Is the E46 or T93 flash image signed or encrypted? | A read of the bootloader behaviour from a bench module; no read is possible before access exists. |
| Q22 | Has the truck ever been through a tuner? Is its ECM or TCM already an HP Tuners upgraded unit? | Read the calibration and software identification DIDs (protocol.md section 3) and compare with GM part numbers. |
| Q23 | Does the 2021 gateway or any module filter writes from the DLC? | Network.md Q6. |
| Q24 | Does EFILive or EZ Lynk support the E46, and by what route? | Vendor documentation or support lists; none found. |
| Q25 | The wake, ignition and CAN pinout of the E46, T93 and K9 for a bench harness. | GM wiring service information for the VIN, or a wiring diagram source with permission. |
| Q26 | Whether the planned activity stays inside the exemption and the emissions rules. | A lawyer, since the sources above are a reading of the text only. |
