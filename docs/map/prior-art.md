# Prior art: open source, Ford's lookup and FORScan limits

Desk research only, 2026-10-28. Confidence marks: 2+ = confirmed by two or more independent sources, 1 = single source, inf = inferred. Licenses and dates come from the GitHub API checked on 2026-10-28; the date column is the repository's last push, which can differ from the last commit on the default branch by a little. Reading a repository for ideas is the intent here: the licenses of GPL and AGPL code mean it cannot be copied into this project without taking on the same terms (decision 8 makes new code Rust, so the algorithms and formats are what carry over).

## 1. Repositories

Coverage column: does it speak to a 2015-2020 F-150, the truck's generation.

| Repo | License | Language | Last push | What it gives this project | Covers 2015-2020 F-150 | Conf |
|---|---|---|---|---|---|---|
| [commaai/opendbc](https://github.com/commaai/opendbc) | MIT | Python | 2026-10-28 | Ford DBCs for the Ford CAN and CAN FD platforms openpilot supports, and the only code that fixes the as-built DID base (DATA_IDENTIFIER_FORD_ASBUILT = 0xDE00) and blocks used for module fingerprints. Newer platforms only | No: the Ford list in `values.py` is the 2020 and later platforms (Escape, Explorer, Bronco Sport, Mach-E, Focus, Ranger and the 2021 and later F-150). A 2015-2017 F-150 is not in it | 2+ ([values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py), [fingerprints.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/fingerprints.py)) |
| [OBDb/Ford-F-150](https://github.com/OBDb/Ford-F-150) | CC-BY-SA-4.0 | JSON signal sets | 2026-10-28 | 116 read commands in a v3 signal set: 93 PCM (7E0) DIDs, BCM (726) tire pressures and battery, 760 parking brake, 720 odometer; community data with attribution and share-alike terms | Yes by name (all years in one repo); the signals are not tagged by model year, so each DID needs a truck read | 1 ([default.json](https://github.com/OBDb/Ford-F-150/blob/main/signalsets/v3/default.json)) |
| [consp/apim-asbuilt-decode](https://github.com/consp/apim-asbuilt-decode) | GPL-3.0 | Python | 2025-06-26 | The best reference for as-built file formats (ABT old and new, AB, UCDS XML), the checksum rule, per-block byte layouts and a bit-field decoder for the Sync 3 APIM; a web front end is at [asbuilt.cyanlabs.net](https://asbuilt.cyanlabs.net/) | APIM only, which a 2016 XLT may have as Sync 2 or Sync 3 (unconfirmed); the format and checksum parts apply to every module | 2+ ([asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py), forum worked example) |
| [Ol-Swamp-Donkey/ford-f150-ipc-securityaccess](https://github.com/Ol-Swamp-Donkey/ford-f150-ipc-securityaccess) | none stated (all rights reserved by default) | not recorded | 2026-10-23 | A write-up with sniffed FORScan sessions on a 2019 F-150: which modules ask for a seed, the legacy cipher, level 1 versus level 3, and the monitor-mode STN setup that worked | Adjacent: a 2019 F-150 (same generation family, one refresh later) | 1 |
| [JJTech0130 gist](https://gist.github.com/JJTech0130/3ff9b5c0b348326f12f7c41d30464158) | not stated | Python | not recorded | Public description of both Ford SecurityAccess schemes (24-bit LFSR, and HMAC-SHA1 variants on newer gateways); marked untested by its author; cites the academic paper "Beneath the Bonnet" ([PDF](https://flaviodgarcia.com/publications/BtB.pdf), not read) | Algorithm only; model-agnostic | 1 |
| [jakka351/Ford-ECU-Bruteforcer](https://github.com/jakka351/Ford-ECU-Bruteforcer) | NOASSERTION | C# | 2026-05-19 | The legacy LFSR in a working tool plus a keybag of about 349 known secrets; its readme names the tested modules (audio, interface, cluster) | Pre-2011 stated; the cipher is the same family a 2019 F-150 used for IPC, RCM, OCS and PSCM | 1 |
| [Radzio442/Ford-UDS-Studio-MAC](https://github.com/Radzio442/Ford-UDS-Studio-MAC) | GPL-3.0 | Python | 2026-09-29 | A desktop UDS tool with the legacy key algorithm and a handful of per-module level-1 secrets (IPC, ACM, APIM, IPMA) | Unspecified | 1 |
| [jglim/UnlockECU](https://github.com/jglim/UnlockECU) | MIT | C# | 2026-06-04 | A seed-key catalog (3038 definitions, checked in `db.json`) with a clean provider interface. No Ford provider | No Ford content | 2+ (repo list plus the Ford search finding nothing) |
| [nicremo/open-obd-gui](https://github.com/nicremo/open-obd-gui) | MIT | Swift | 2026-10-23 | A read-only OBD and UDS client with a STN driver, module discovery, a DID table (`dids.json`) and a read-only policy. Closest in shape to this tool | Ford DID names generic; no per-truck coverage | 1 ([README](https://github.com/nicremo/open-obd-gui)) |
| [jasonPenner83/DashDeck](https://github.com/jasonPenner83/DashDeck) | MIT | C# | 2026-10-28 | A dashboard app; pull request 50 adds the `STP 53` plus `STPBR` MS-CAN path on STN adapters | Not truck specific | 1 ([PR 50](https://github.com/jasonPenner83/DashDeck/pull/50)) |
| [TheTom/elm327_obd_for_mac](https://github.com/TheTom/elm327_obd_for_mac) | Apache-2.0 | Rust | 2026-03-24 | A Rust ELM327 and STN client with two docs worth reading: module lists for a 2017 F-150 (3.5L) and notes from decompiling FORScan's adapter handling. Closest to this project's language | 2017 F-150 3.5L; addresses are approximate and the author's gloss of STCSTM is wrong against the OBDLink manual | 1 ([modules](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/ford_f150_modules.md), [findings](https://github.com/TheTom/elm327_obd_for_mac/blob/main/docs/forscan_decompile_findings.md)) |
| [johnsirmon/forscan_tools](https://github.com/johnsirmon/forscan_tools) | MIT | Python | 2026-03-12 | Utilities around FORScan files and as-built reading | Not verified for this truck | 1 |
| [carp3/AsBuilt-Browser](https://github.com/carp3/AsBuilt-Browser) | MIT | TypeScript | 2026-06-06 | A browser for as-built files | Generic | 1 |
| [RMantis/ford-asbuilt-downloader](https://github.com/RMantis/ford-asbuilt-downloader) | Unlicense | Python | 2026-06-11 | Automates Ford's by-VIN lookup with Selenium and OCR on the CAPTCHA. Listed to be avoided: defeating the CAPTCHA is outside the project's rules | n/a | 1 |
| [thisisbalu/sniff-ford-pids](https://github.com/thisisbalu/sniff-ford-pids) | none stated | Python | 2026-06-05 | A DID sweep method for Ford: which negative replies mean absent, which mean retry, and which DIDs need the extended session | Not truck specific | 1 |
| [jakka351/libre-automotive-diagnostic](https://github.com/jakka351/libre-automotive-diagnostic) | AGPL-3.0 | Python | 2026-07-03 | An open diagnostic tool project with Ford-oriented UDS code | Unspecified | 1 |
| [Ircama/ELM327-emulator](https://github.com/Ircama/ELM327-emulator) | NOASSERTION | Python | 2026-09-17 | A scriptable ELM327 emulator, a candidate for the replay transport and for tests without a truck | Not truck specific | 1 |

Flagged and not used: [ford-ids-license-kit](https://github.com/ford-ids-license/ford-ids-scan-tool-license-kit) and [UCDS-V1-27-015](https://github.com/UCDS-V1-27-015-for-Win/ucds) are repositories that look like license cracks or malware wrappers. They were identified from search results only, nothing was opened or run.

### Ford DBC coverage in opendbc

| Question | Finding | Conf | Source |
|---|---|---|---|
| Is there a DBC for the 2015-2020 F-150 | No. The supported Ford platforms start at 2020; the F-150 entry is the 2021 and later generation | 1 (inf for the exact boundary) | [values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py) |
| What the DBCs describe | Control-plane frames on the camera and radar buses, not diagnostics | inf | [opendbc repository](https://github.com/commaai/opendbc) |
| What opendbc does give | The as-built DID base, module addresses used for fingerprinting, and firmware version regexes | 1 | [values.py](https://github.com/commaai/opendbc/blob/master/opendbc/car/ford/values.py) |

For live data from a passive tap this project would need its own signal list, built from OBDb and from reads off the truck. No source found describes broadcast frames on the 2015-2017 F-150 buses.

## 2. Ford's own as-built lookup

| Item | Finding | Conf | Source |
|---|---|---|---|
| Location | The as-built data page of the Ford Motorcraft service site | 2+ | [motorcraftservice.com/AsBuilt](https://www.motorcraftservice.com/AsBuilt), [AsBuilt-Browser](https://github.com/carp3/AsBuilt-Browser) (a VehicleServicePros article was also seen in search results; its URL was not recorded) |
| Entry | A country and language selection form comes first (viewed 2026-10-28 in a browser; nothing was submitted) | 1 (observed) | [motorcraftservice.com/AsBuilt](https://www.motorcraftservice.com/AsBuilt) |
| Input | A 17-character VIN | 2+ | [AsBuilt-Browser](https://github.com/carp3/AsBuilt-Browser), [ford-asbuilt-downloader](https://github.com/RMantis/ford-asbuilt-downloader) |
| Output | Per-module lists of as-built lines in hex, with notes such as SSM and Inst, and a Download File button giving `<VIN>.ab` (Ford's XML: BCE_MODULE, LABEL, CODE) | 2+ | [consp asbuilt.py](https://github.com/consp/apim-asbuilt-decode/blob/master/src/asbuilt.py), [ford-asbuilt-downloader](https://github.com/RMantis/ford-asbuilt-downloader) |
| CAPTCHA | The VIN request is guarded by one, per the downloader repository. A person has to do it; the project will not bypass it | 1 | [ford-asbuilt-downloader](https://github.com/RMantis/ford-asbuilt-downloader) |
| What it holds | The factory configuration for the VIN. It is a baseline to diff against a read from the truck, which holds the current state | inf | [FORScan forum t=17208](https://forum.forscan.org/viewtopic.php?t=17208) |
| Not done here | No sign-in, form submission or download happened during this research | n/a | n/a |

## 3. FORScan with and without its extended license

| Function | Standard license | Extended license | Conf | Source |
|---|---|---|---|---|
| Connect, vehicle info, read live data | yes | yes | 2+ | [FORScan home](https://forscan.org/home.html), [license page](https://forscan.org/support/show_content.php?lang=en&product_id=fswf&issue=el_what_is_it) |
| Read and clear DTCs, tests, service functions | yes | yes | 2+ | same |
| Module configuration (named parameters) | no | yes | 2+ | same |
| As-built format configuration, save, load, write | no | yes | 2+ | same, [FORScan forum t=17208](https://forum.forscan.org/viewtopic.php?t=17208) |
| Central configuration, module reset or configuration, PATS programming | no | yes | 2+ | [license page](https://forscan.org/support/show_content.php?lang=en&product_id=fswf&issue=el_what_is_it) |
| Platform | Windows (full), iOS and Android Lite (no configuration) | Windows | 2+ | [FORScan home](https://forscan.org/home.html) |
| Trial | A free two-month extended license per user account; behavior of the trial not fully verified | 1 | [FORScan home](https://forscan.org/home.html) |
| Adapters it names | The OBDLink EX for Windows configuration and the MX+ for mobile; the independent guide site discusses dropped Bluetooth links during writes | 2+ | [FORScan home](https://forscan.org/home.html), [forscan.com start page](https://forscan.com/start-here/) |

Decision 4 notes that no Windows laptop is available, so the extended license cannot be exercised on this setup today. That is the reason the protocol map matters: this tool would have to do what extended FORScan does, over a wireless link.

## 4. What the prior art settles and what it leaves open

| Topic | Settled | Left open |
|---|---|---|
| As-built bytes | Format, decimal block numbers, DID mapping, checksum rule | Whether a module checks the checksum or only the length |
| Security | Legacy cipher and its public tooling; which modules asked for a key on a 2019 truck | The 2016 truck's behavior; the HMAC variants are not expected here |
| Live data | OBDb gives 116 F-150 reads, mostly PCM | Which of them answer on this 2.7 |
| Bus tap | Monitor mode and the MS-CAN switch on STN chips | Whether pins 3/11 carry 125 or 500 kbps here |
| Ford baseline | The by-VIN lookup returns the factory as-built | Retrieval needs a person for the CAPTCHA |
