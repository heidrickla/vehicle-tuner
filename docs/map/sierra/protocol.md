# 2021 GMC Sierra 1500 (LM2): how GM configuration and programming work

Desk research, 2026-10-28. Nothing here was read from the truck. Confidence codes: 2+ confirmed by two or more independent sources; 1 single source; inf inferred (reason stated). "summary" in a Source cell means a fetch tool summarised the page and I did not read the raw text.

Plain statement of the model, because it differs from the Ford design: Ford F-150 configuration is as-built data in named blocks with a checksum. GM Global A configuration is calibration and parameter data held inside each module's flash, set at the factory or by a dealer download of a VIN-specific software and calibration set, or by an aftermarket edit of that calibration. No public source documents a GM DID that sets a feature the way a Ford as-built block does. The typed map for this truck therefore has two layers: (a) readable DIDs (identification and live data) that are well documented, and (b) writable calibration parameters whose location and encoding are not public and must be learned from the module itself. See features.md.

## 1. Which diagnostic dialects the 2021 truck speaks

| Dialect | Where it is used on this truck | Conf | Source |
|---|---|---|---|
| SAE J1979 / ISO 15765-4 (modes 01, 03, 04, 07, 09, 0A) on 0x7DF functional and 0x7E0 physical | ECM; legislated OBD | 2+ | OBDb 2021 captures include `7DF.0106` and `7E0.01xx`: [Silverado](https://github.com/OBDb/Chevrolet-Silverado-1500/tree/main/tests/test_cases/2021), [Sierra](https://github.com/OBDb/GMC-Sierra-1500/tree/main/tests/test_cases/2021); mode list at [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs) |
| Service 0x22 with a 2-byte parameter ID, positive reply 0x62, on ECM 0x7E0/0x7E8, TCM 0x7E2/0x7EA, BCM 0x241/0x641 | live data and some module state | 2+ | OBDb captures `7E2.7EA.221940` (reply `7EA 04 62 19 40 67`), `241.641.224005`, same repos |
| GMW3110 (GMLAN) service 0x1A with a 1-byte data identifier, positive reply 0x5A | identification data, part numbers | 1 | [opendbc values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/gm/values.py): requests `1A C0` to `1A DC`, response byte 0x5A, response ID is request ID plus 0x400, used on 2020-21 Silverado class cars |
| GMW3110 full service set (programming, security, periodic data) | programming and configuration; the dialect behind SPS | 2+ | [GM-ECU-Simulator README](https://github.com/hjtrbo/GM-ECU-Simulator) (services 0x10, 0x1A, 0x20, 0x22, 0x27, 0x28, 0x2C, 0x2D, 0x34, 0x36, 0x3B, 0x3E, 0xA2, 0xA5, 0xAA, 0xAE) and [roffe/gocan gmlan package](https://pkg.go.dev/github.com/roffe/gocan/pkg/gmlan) (same constants plus 0x23 and 0xA9) |
| ISO 14229 UDS | Global B (2022 and later) and, on Global A, only in a transient kernel loaded during programming per the simulator README | 1 plus inf | simulator README ("transient UDS (ISO 14229) kernel binding that takes over after a download"); that Global B is UDS is my inference, no source read states it |

Practical rule for the engine: speak J1979 and 0x22 for reads (proven on 2021 trucks), 0x1A for identification, and treat GMW3110 programming and security as a separate, gated profile that is not exercised until the user approves (decision 7).

## 2. Services the profile needs (GMW3110 name, UDS equivalent)

| GM SID | GMW3110 name | UDS equivalent | Use in this tool | Conf | Source |
|---|---|---|---|---|---|
| 0x10 | InitiateDiagnosticOperation | 0x10 DiagnosticSessionControl | open a session | 2+ | simulator README; gocan |
| 0x1A | ReadDataByIdentifier (1-byte DID) | 0x22 | identification, VIN, part numbers | 2+ | simulator README; opendbc |
| 0x20 | ReturnToNormalMode | 0x10 default session, 0x11 reset | leave programming or diagnostic state | 2+ | simulator README; gocan |
| 0x22 | ReadDataByParameterIdentifier (2-byte PID) | 0x22 | live data (the "mode 22" PIDs) | 2+ | OBDb; simulator README |
| 0x23 | ReadMemoryByAddress | 0x23 | not planned | 1 | gocan |
| 0x27 | SecurityAccess | 0x27 | gate before programming and some writes | 2+ | simulator README; gocan; see section 4 |
| 0x28 | DisableNormalCommunication | 0x28 CommunicationControl | quiet the bus before programming | 2+ | simulator README; gocan |
| 0x2C / 0x2D | DynamicallyDefineMessage / DefinePIDByAddress | 0x2C | build a packet of PIDs for periodic push | 1 | simulator README |
| 0x34 / 0x36 | RequestDownload / TransferData | 0x34 / 0x36 | programming only | 2+ | simulator README; gocan |
| 0x3B | WriteDataByIdentifier | 0x2E | writing parameters | 2+ | simulator README; gocan |
| 0x3E | TesterPresent | 0x3E | keepalive | 2+ | simulator README; gocan |
| 0x04 | ClearDiagnosticInformation | 0x14 | clear DTCs on enhanced path | inf | gocan exposes `ClearDiagnosticInformation`; the SID is not shown in the excerpt I read; J1979 mode 04 is the legislated route |
| 0xA2 | ReportProgrammedState | n/a | detect a module left in boot mode | 2+ | simulator README; gocan |
| 0xA5 | ProgrammingMode (sub-functions request, request high speed, enable) | 0x10 session 0x02 | enter programming | 2+ | simulator README; gocan; the enable step as `A5 03` is from a Vector reference summary in a search result |
| 0xA9 | ReadDiagnosticInformation: 0x80 by DTC number, 0x81 by status mask, 0x82 send on change | 0x19 | enhanced DTC read | 2+ | gocan constants `LEV_RSDTCBN`, `LEV_RSDTCBS`, `LEV_SOCDTCC` |
| 0xAA | ReadDataByPacketIdentifier (periodic UUDT push) | none | high-rate logging | 1 | simulator README (UUDT replies on 0x5E8 by default; an AI-written, unreviewed source) |
| 0xAE | DeviceControl | 0x2F / 0x31 | actuator tests and relearns | 1 | simulator README; gocan |
| 0x11 ECUReset | not in the GMW3110 list read | 0x11 | not available as such on Global A (inferred) | inf | absent from both service lists above |

UDS reference table (for the Global B profile, not this truck): [Wikipedia UDS](https://en.wikipedia.org/wiki/Unified_Diagnostic_Services) (single-source reference).

## 3. Identification DIDs (service 0x1A, 1 byte)

| DID | Meaning | Conf | Source |
|---|---|---|---|
| 0x90 | VIN | 1 | simulator README (editable identity DID) |
| 0xC0 | Boot software part number (opendbc: "likely does not contain anything useful") | 1 | opendbc values.py |
| 0xC1, 0xC2, 0xC3 | Software module 1, 2, 3 part numbers (4 bytes, decimal part number as hex) | 1 plus 1 | opendbc values.py; simulator README names 0xC1/0xC2 as part numbers |
| 0x9B | Compatibility ID of the XML configuration file | 1 | opendbc values.py |
| 0x9C | Part number of the XML data file that configures the ECU | 1 | opendbc values.py |
| 0xCB, 0xDB | End model part number and its alpha code | 1 | opendbc values.py |
| 0xCC, 0xDC | Base model part number and its alpha code per opendbc; the simulator README labels 0xCC "ECU diagnostic address" | conflict | opendbc values.py versus simulator README; opendbc is field-tested on real cars, the simulator is AI-written and unreviewed by its own disclaimer |
| 0x92, 0x98 | Supplier hardware identifiers | 1 | simulator README |

Live-data DIDs (service 0x22) are in logging-diagnostics.md. Tire sensor DIDs on the BCM: `22 4005` to `22 4008` (sensor IDs, 32-bit), `22 5005` to `22 5008` (pressure, 16-bit, raw/16 kPa) per OBDb (captured on both the 2021 Silverado and Sierra).

## 4. SecurityAccess (service 0x27)

Described, not reproduced. No key tables, constants or arithmetic are copied here.

| Fact | Conf | Source |
|---|---|---|
| Handshake: `27 01` requests a seed, `27 02 <key>` sends the key; a seed of all zeros means already unlocked | 1 | simulator [Core/Security/README.md](https://github.com/hjtrbo/GM-ECU-Simulator/blob/main/Core/Security/README.md) |
| Access levels seen in open code: 0x01, 0xFB, 0xFD | 1 | gocan constants |
| Two seed widths exist. Legacy: 2-byte seed, 2-byte key (E38, E67 ECMs and T43 TCM families in the simulator). Enhanced: 5-byte seed, 5-byte key (E92 family in the simulator; a Global A Delco E88 per the decoder repo). | 2+ | simulator README and Security README; [malibuw/ECM-seedkey-decoder README](https://github.com/malibuw/ECM-seedkey-decoder) |
| Each module is assigned a one-byte algorithm ID (0x00 to 0xFF) by GM; the same ID byte means different ciphers depending on seed width and on a "security table" selector (two 256-entry pools called GMLAN-0 and GMLAN-1) | 1 | simulator Security README |
| Five-byte algorithms use a per-ID parameter set (256 entries) bundled in the simulator repo and in the decoder repo; that data is not reproduced here | 2+ | both READMEs |
| Wrong key three times gives NRC 0x36 (exceeded attempts) and a delay (10 seconds in the simulator model); during the delay NRC 0x37; the decoder README warns of lockout after a few failed tries | 2+ | simulator Security README; decoder README |
| Reads over 0x22 on the ECM, TCM and BCM are answered with no security step in the third-party captures | 2+ | OBDb captures; the capture files do not show a session, so this is "no evidence a session was needed" |

Which 2021 Sierra modules need SecurityAccess, and which level and width:

| Module class | Needs SecurityAccess | Seed and key size | Algorithm in open source | Conf | Source |
|---|---|---|---|---|---|
| ECM (E46) | Yes to program or write; HP Tuners treats the module as locked and sells a send-in service | not found for the E46 specifically; Global A ECMs documented are 5-byte | E88 and E92 family only; none for E46 | inf | [HP Tuners E46](https://www.hptuners.com/?p=855157) (summary); decoder and simulator READMEs |
| TCM (T93) | Yes to program; HP Tuners sells unlock services | not found | none for T93 (the simulator has a T43 2-byte cipher, a different TCM) | inf | [HP Tuners T93](https://www.hptuners.com/?p=869630) (summary) |
| BCM (K9) | A BCM unlock exists as sold software ("BCM unlock software", $35) for extra functions on the OBD flash tool | not found | none | 1 | [BT DieselWorks AutoSync-LE](https://www.btdieselworks.com/products/2020-t1xx-autosync-g2-bcm-flash-tool) |
| EBCM, EPS, IPC, radio, HVAC, others | not found | not found | not found | none | no public source |

## 5. Dealer tools versus local tools

| Task | Dealer (GDS2, SPS2, Techline Connect) | Aftermarket and community | What is VIN-locked or server-authorised | Conf | Source |
|---|---|---|---|---|---|
| Read data and DTCs | GDS2 with an MDI 2 (required only for VIP vehicles) | any 15765 tool; OBDb users with consumer adapters | nothing for reads | 2+ | TechLink PDF; OBDb |
| Program software or calibration | SPS2 in Techline Connect: reads the VIN from the VIN master module, then downloads the software and calibration set for that VIN; the technician must confirm the VIN plate matches; wrong-VIN files cause later faults | HP Tuners VCM Suite over OBD (writes the whole calibration, "WRITE ENTIRE", 8 to 9 minutes on the LM2 ECM); mail-in BCM programming by WAMS; AutoSync-LE flashes a BCM calibration over OBD using the cruise-control buttons | SPS2: yes, per VIN, files come from GM over the internet; local tools: licence credits bound to the interface (HP Tuners), one VIN per order (WAMS) | 2+ | [GM bulletin 22-NA-150](https://static.nhtsa.gov/odi/tsbs/2023/MC-10244205-0001.pdf); [GM TechLink Mid-March 2021](https://gm-techlink.com/wp-content/uploads/2021/04/GM_TechLink_06_Mid-March_2021.pdf); [VSE LM2 flash instructions](https://runvse.com/content/LM2%20ECM-TCM%20Flash%20Instructions.pdf); [WAMS](https://www.whiteautoandmedia.com/product/silverado-sierra-bcm-programming-2019-2023/) |
| VIN master | ECM on VIP vehicles, BCM on "GEM" vehicles (GEM undefined in the bulletin) | n/a | the master module's VIN decides which files SPS offers | 2+ | GM bulletins 22-NA-150 and the same boilerplate in 25-NA-092 and others (search summary) |
| Replace a module | SPS2 "Replace and Program"; on VIP, SDAC afterwards (DTC U1962 if it fails) | HP Tuners "Replace TCM" in VCM Scanner before and after swapping a modified TCM, to avoid valve body error codes | SDAC: server involved per one podcast summary | 1 | [GM TechLink SDAC](https://gm-techlink.com/?p=20327) (summary); VSE PDF |
| Speed or tire calibration | no dealer procedure found | OBD plug-in calibrators and tuner software | none found | 1 | features.md |
| Service resets | GDS2 functions by name (section 7) | HP Tuners VCM Scanner special functions | none found | 1 | GM bulletins |

Access model for dealer software (price and licence): one forum post says a per-VIN purchase replaced the 72-hour pass; unverified and likely stale. Source: [tahoeyukonforum thread](https://tahoeyukonforum.com/threads/the-case-for-the-tech-2.108746/page-5) (search summary).

## 6. Module resets and relearns

| Operation | Mechanism | Conf | Source |
|---|---|---|---|
| Power-mode reset and sleep | After programming: clear all DTCs, then let the vehicle go to sleep; ignition must stay off or on as the tool prompts | 2+ | TechLink PDF; bulletin 22-NA-150 |
| Leave programming or diagnostic state | 0x20 ReturnToNormalMode | 2+ | simulator README; gocan |
| Reductant (DEF) tank level reset | GDS2 function "Reductant Fluid Tank Level Reset" on the K115 module; the routine ID is not public | 1 | bulletin 22-NA-150 |
| Fuel injection small-quantity data reset | GDS2 function after an ECM reprogram | 1 | [PIP5888A](https://static.nhtsa.gov/odi/tsbs/2022/MC-10227657-9999.pdf) |
| Serial data gateway learn | SPS function; on VIP a replaced or added module needs it | 1 | TechLink PDF |
| TCM replacement relearn | VCM Scanner "Replace TCM" with the stock TCM in place, then again with the replacement TCM | 1 | VSE PDF |
| Immobiliser, crank relearn | Not needed when a serviced ECM returns to the same truck | 1 | HP Tuners E46 page (summary) |

Each of these is a GM-private routine or DeviceControl, and the sources give only the function name. The typed map records each as a named function with an unknown identifier, to be learned from the vehicle, and never as guessed bytes.

## 7. DTC reading and GM's DTC format

| Item | Detail | Conf | Source |
|---|---|---|---|
| Legislated read | Mode 03 stored, mode 07 pending, mode 0A permanent, mode 04 clear. Each DTC is 2 bytes: bits A7-A6 give the system (00 P, 01 C, 10 B, 11 U), then 14 bits of number, shown as five characters such as U0158. | 2+ | [Wikipedia OBD-II PIDs](https://en.wikipedia.org/wiki/OBD-II_PIDs) (service 03 section); GM bulletins quote five-character DTCs |
| GM enhanced read, Global A | 0xA9 ReadDiagnosticInformation, sub-function 0x81 with a one-byte status mask, 0x80 by DTC number | 2+ | gocan constants and `ReadDiagnosticInformationStatusOfDTCByStatusMask(mask)` |
| Symptom byte | GM adds a two-hex-digit suffix to a DTC, the "symptom byte", shown as `B0014 0D` or `C028A:02`. First character of the byte gives a category: 00-0F general electrical, 70-7F bus signal or message failures, 80-8F reserved. Used heavily on body, chassis and communication codes. | 2+ | [GM bulletin PI1233](https://static.nhtsa.gov/odi/tsbs/2014/SB-10070965-9133.pdf) (read as text); [Vehicle Service Pros](https://vehicleservicepros.com/industry-news/article/53089709/error-codes-explained) (summary) |
| Symptom byte, examples of meaning | 02 short to ground, 04 open or high resistance (on the Vehicle Service Pros examples) | 1 | Vehicle Service Pros |
| Powertrain DTCs with failure type | GM bulletins write `U3000 42` (general memory failure) and `U3002 56` (VIN invalid or incompatible configuration), so the two-digit suffix also appears on U codes | 1 | [TechLink PDF](https://gm-techlink.com/wp-content/uploads/2021/04/GM_TechLink_06_Mid-March_2021.pdf) |
| Wire layout of the symptom byte on Global A | Not documented in the sources read. If the module answers a UDS-style 0x19 request the third DTC byte is the ISO failure type byte; whether Global A modules do is unknown. | none | open question Q7 |
| Gateway DTCs on the 2019-2020 trucks | B2B0D and B2B0E, central gateway cannot talk to HSLAN or LSLAN | 1 | PI0546A |
| Networks and aftertreatment DTCs of note for LM2 | P0402 EGR flow excessive, P11D5 NOx sensor 2 learning limit, P14D9 NOx sensor bank 1 sensor 3 learning limit, P20EE and P2C7A NOx catalyst efficiency, P0421 catalyst efficiency | 1 | [GM bulletin 22-NA-168](https://static.nhtsa.gov/odi/tsbs/2023/MC-10234171-0001.pdf) |

The symptom byte must be stored with the DTC and the module that set it (PI1233).

## 8. Open questions (need the vehicle)

| # | Question |
|---|---|
| Q7 | Do the E46, T93 and K9 answer UDS 0x19 or only 0xA9? What is the wire form of the symptom byte? |
| Q8 | Do reads of the 0x1A DIDs above answer on the three known modules, and with what lengths? |
| Q9 | Which seed width does each module return to `27 01` (a read of the seed alone is not a key attempt; the tool must still not send a key)? That is itself a write-adjacent probe and needs the user's approval under decision 7. |
| Q10 | What are the routine or DeviceControl identifiers for the resets in section 6? |
