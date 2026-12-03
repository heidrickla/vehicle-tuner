# Prior art for FCA diagnostics and configuration

Desk research, 2026-10-28. Repository metadata (license, language, last commit) was read from the GitHub API on that date; crate rows use the crates.io API (release date in place of last commit). "Read" says how much of the project was actually opened: README and docs, a data file, or only the metadata. Nothing was cloned, built or run.

Confidence column: C = metadata confirmed from two places (GitHub API and the repo page or crates.io), S = single place, I = inferred.

## 1. Open-source projects that bear on the Durango

| Repo | License | Language | Last commit | What it gives this project | Read | Conf | URL |
|---|---|---|---|---|---|---|---|
| OBDb/Dodge-Durango | CC-BY-SA-4.0 | JSON signalset | 2026-10-28 | The only public enhanced-PID set for the WD: PCM and TCM service 0x21 and 0x22 IDs with bit layout and scaling, RFH tire data, SCCM state. Updated several times a day. Share-alike applies to copied rows. | signalset JSON read in full | C | [repo](https://github.com/OBDb/Dodge-Durango) |
| OBDb/.schemas | CC-BY-SA-4.0 | Python, JSON schema | 2026-10-23 | The signal format (bit index, length, mul, div, add, enumerations, model-year filters) and a test harness that pairs a recorded reply with an expected value. A ready format for a replay transport. | schema read | C | [repo](https://github.com/OBDb/.schemas) |
| OBDb/SAEJ1979 | CC-BY-SA-4.0 | JSON signalset | 2026-10-10 | Standard mode 01 PIDs in the same schema. | README read | C | [repo](https://github.com/OBDb/SAEJ1979) |
| OBDb/Jeep-Grand-Cherokee | CC-BY-SA-4.0 | JSON signalset | 2026-10-28 (pushed) | Sibling platform (WK2) with 112 PCM commands; a cross-check for IDs the Durango set lacks. Also uses 29-bit addresses in places. | headers only | S | [repo](https://github.com/OBDb/Jeep-Grand-Cherokee) |
| commaai/opendbc | MIT | Python, DBC | 2026-10-28 | Confirmed ECU request IDs and the response offset for Grand Cherokee 2016-18 (same platform as the WD) and Durango 2020-21, plus Chrysler CAN-C DBC files for passive message decoding. The DBCs target the Pacifica and Ram families, so WD message layouts are not guaranteed. | fingerprints and values read | C | [repo](https://github.com/commaai/opendbc) |
| yorch/pacifica-obd | MIT | Python | 2026-10-19 | The closest working reference for this tool: STN-based UDS over both FCA buses (STP 33 and STP 53), module discovery, address rule engine, DTC and DID reads, SQLite log. Its docs hold a 2021 Pacifica module map, a 901-field BCM list and a proxi CRC note. It also ships a generated seed-key module whose algorithms come from a decompile of a commercial app (provenance and licence risk; see protocol.md section 5). | docs read; code not read | C | [repo](https://github.com/yorch/pacifica-obd) |
| latonita/jeep-canbus | MIT | HTML (mixed C++ and hardware) | 2026-10-20 | CAN message maps and wiring notes for Jeep WH-era vehicles (file names indicate the 2005 to 2010 Grand Cherokee), a VES and aux enabler. Different generation; content not read beyond the listing. | listing only | S | [repo](https://github.com/latonita/jeep-canbus) |
| rstellhorn/jeep-jl-powernet-scripts | none stated | Python, shell | 2026-09-22 | Scripts for the 2018+ Wrangler JL Powernet bus: DTC reading (`dtc.py`), a read-by-identifier scan (`ridscan.sh`), SocketCAN setup. No licence, so it is reference reading only. A different generation with an SGW. | listing only | S | [repo](https://github.com/rstellhorn/jeep-jl-powernet-scripts) |
| pylessard/python-udsoncan | MIT | Python | 2026-10-26 | A reference UDS client (sessions, security access flow, read and write by identifier, negative response handling) to test the Rust engine against. | metadata | C | [repo](https://github.com/pylessard/python-udsoncan) |
| CaringCaribou/caringcaribou | GPL-3.0 | Python | 2026-06-12 | Method reference for ID discovery, DID scanning and seed-randomness tests. GPL: do not copy into a differently licensed codebase. | metadata and one doc page | C | [repo](https://github.com/CaringCaribou/caringcaribou) |
| collin80/SavvyCAN | MIT | C++ | 2026-10-28 | Offline analysis of captured traffic, DBC editing, frame graphing. | metadata | C | [repo](https://github.com/collin80/SavvyCAN) |
| brendan-w/python-OBD | GPL-2.0 | Python | 2025-04-07 | ELM327 and STN command patterns and a PID table in a mature codebase; reference only. | metadata | C | [repo](https://github.com/brendan-w/python-OBD) |

## 2. Rust components for the new code (decision 8)

| Project | License | Release or last commit | What it gives | Gap | Read | URL |
|---|---|---|---|---|---|---|
| I-CAN-hack/automotive (crate `automotive` 0.5.0) | MIT | 2026-10-28 | Async CAN, ISO-TP, UDS and XCP; adapters for J2534, Panda, PEAK, SocketCAN and Vector. | No ELM327 or STN serial or TCP adapter, so the OBDLink transport is new code. | README read | [repo](https://github.com/I-CAN-hack/automotive), [crate](https://crates.io/crates/automotive) |
| luminartech/uds_stack (crates `uds_protocol`, `uds_services`, `uds_on_ip`, 0.7.0) | Apache-2.0 (crates say MIT OR Apache-2.0) | 2026-10-22 (crates 2026-10-19) | Typed encoding and decoding of ISO 14229 messages and service dispatch over caller-defined identifiers. | UDS only; no KWP 0x21 style local IDs. | metadata | [repo](https://github.com/luminartech/uds_stack), [crate](https://crates.io/crates/uds_protocol) |
| rnd-ash/ecu_diagnostics (crate) | GPL-3.0 | 2026-08-21 | UDS, KWP2000 and OBD2 servers with passthru hardware APIs. | GPL-3.0 constrains reuse; no ELM or STN adapter. | README read | [repo](https://github.com/rnd-ash/ecu_diagnostics) |
| rnd-ash/OpenVehicleDiag | GPL-3.0 | 2025-07-25 | A full Rust diagnostic and car-hacking application for architecture reference. | GPL-3.0; passthru adapters. | metadata | [repo](https://github.com/rnd-ash/OpenVehicleDiag) |
| trepidity/obd2-core (crate) | MIT OR Apache-2.0 | 2026-03-23 | Cross-platform OBD-II library with an SQLite store crate, per its description. | Not read; maturity unknown (157 downloads). | description only | [crate](https://crates.io/crates/obd2-core) |
| facorazza/obd2-rs (crate) | GPL-3.0-or-later | 2026-08-18 | ELM327 driver, OBD protocols and decoders, per its description. | Not read; GPL. | description only | [crate](https://crates.io/crates/obd2-rs) |
| rsammelson/obd2 (crate) | MIT OR Apache-2.0 | 2023-05-21 (pre-release) | Reading vehicle data over OBD-II with ELM327 hardware. | Old and a pre-release; not read. | description only | [crate](https://crates.io/crates/obd2) |
| socketcan-isotp (crate) | BSD-3-Clause | 2023-06-28 | Linux ISO-TP sockets; useful only if the tool also supports a SocketCAN transport. | Not applicable to the OBDLink path. | metadata | [crate](https://crates.io/crates/socketcan-isotp) |

## 3. Projects that look relevant and are not

| Item | Why it does not help | Conf | URL |
|---|---|---|---|
| ludwig-v/psa-seedkey-algorithm (GPL-3.0, C#, 2026-04-27) and ludwig-v/arduino-psa-diag (GPL-3.0, C++, 2025-06-07) | Peugeot, Citroen, DS and Opel only. | C | [seedkey](https://github.com/ludwig-v/psa-seedkey-algorithm), [diag](https://github.com/ludwig-v/arduino-psa-diag) |
| jakka351/GenericDiagnosticTool (license not stated, C#, 2026-10-21) | J2534 tool for Ford, Mazda, JLR and Volvo; no FCA. Possibly useful on the Ford side only. | S | [repo](https://github.com/jakka351/GenericDiagnosticTool) |
| grantUser/seedkey-fca-stellantis, grantUser/fca-ecu-diagnostics, grantUser/obd2-pids | Named in the pacifica-obd documents as sources of FCA seed-key and ECU data. All three return HTTP 404 on 2026-10-28. | C | [GitHub API](https://api.github.com/repos/grantUser/seedkey-fca-stellantis) |
| GitHub repositories named for AlfaOBD "unlocked" or "crack" editions | Piracy and malware lures. None were opened or downloaded. | S | [GitHub search result](https://api.github.com/search/repositories?q=alfaobd) |

## 4. Closed tools that act as the behavioral oracle

No source code is public. The project can observe them only through what they do on a car or through their documentation.

| Tool | Platform | Durango WD coverage | Adapter | Source |
|---|---|---|---|---|
| AlfaOBD | Windows, Android | WD 2011+ listed; years 2005 to 2025 across Chrysler, Dodge, Ram and Jeep | OBDLink MX+ or EX recommended; STN11xx to STN21xx devices supported | [AlfaOBD](https://alfaobd.com/), [supported vehicles](https://alfaobd.com/supported_cars.html) |
| JScan | iOS, Android | Durango 2014 and later per the store listing (end year varies by store); the docs do not mention the Durango; Grand Cherokee WK2 is documented | ELM327 devices; MS-CAN capable adapter needed on 2014+ | [JScan docs](https://jscan-docs.readthedocs.io/en/latest/index.html), [App Store listing](https://apps.apple.com/au/app/obd-jscan/id1445903514) |
| Appcar DiagFCA | Windows | Durango WD 2014 to 2022, 41 modules listed | needs a CAN-IHS capable interface | [Appcar](https://appcar-diagfca.com/en/supported-vehicles/dodge-durango-wd-2014-2022/) |
| Abrites FN021 and FCA PROXI Tool | Windows, vendor hardware | proxi alignment and BCM replacement across FCA | vendor CAN adapter | [Abrites](https://abrites.com/news/proxi-alignment-for-fca-vehicles-by-abrites), [FCA PROXI Tool](https://fcaproxitool.com/proxi-alignment.html) |
| wiTECH | dealer | full programming, sales codes, alignment | dealer interface | [pacifica-obd chrysler-sgw.md](https://github.com/yorch/pacifica-obd/blob/main/docs/chrysler-sgw.md) |

## 5. Reading across the table

| Need | Best open starting point |
|---|---|
| Module address map and bus presets | opendbc fingerprints plus pacifica-obd, checked against a scan |
| Enhanced PIDs | OBDb Dodge-Durango, rebuilt from the user's own captures to avoid the share-alike copy |
| Proxi and BCM configuration blocks | none for the WD; read the blocks from the car (protocol.md section 2) |
| Seed-key | none with clean provenance for the WD (protocol.md section 5) |
| Rust transport | new OBDLink STN transport; `automotive` or `uds_protocol` for the UDS layer |
| Replay format | OBDb schema tests, or a plain frame log in SavvyCAN's format |
