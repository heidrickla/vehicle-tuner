# Prior art for GM Global A diagnostics and configuration

Desk research, 2026-10-28. Repository facts (license, language, pushed date, stars) were read from the GitHub API, the repository's commit feed, crates.io or the repository's own pages on 2026-10-28, except where a row says otherwise. Licenses are as the repository states them; none was legally reviewed. Nothing was downloaded or run.

## 1. Summary

Open-source work that is specific to GM Global A trucks is thin. What exists falls into four groups: capture-derived signal definitions (OBDb), car-port data for a driver-assist project (opendbc), SecurityAccess experiments for older Delco ECMs (E38, E88, E92 families), and generic UDS and ISO-TP libraries. No repository found documents the E46 ECM, the T93 TCM, BCM configuration or the LM2 diesel aftertreatment. No repository was found that reads or writes GM configuration the way FORScan does for Ford.

Cautions that apply across the list:

| Caution | Detail |
|---|---|
| AI-written code | The GM ECU simulator's README says the codebase was written 100 percent by an AI model and tells readers to read the code before trusting it. Treat its protocol tables and cipher descriptions as unverified leads. |
| No license | Several seed-key repositories state no license. Without one, no right to copy is granted. Use them only as pointers to the idea. |
| Copyleft | GPL-3.0 and AGPL-3.0 code cannot be linked into a project that is not under the same terms. A Rust crate under GPL-3.0-only (ecu_diagnostics) would bind the whole tool if linked. |
| Share-alike data | The OBDb data is CC-BY-SA-4.0. Copying signal rows into a repository makes those files share-alike; reading them as a reference and writing the typed map by hand does not. |
| Capture provenance | OBDb entries come from contributors' captures. The year and engine are not always stated, and the 2021 captures are from gasoline trucks (logging-diagnostics.md). |

## 2. Repositories

| Repository | License | Language | Last commit | Stars | What it gives this project | Source |
|---|---|---|---|---|---|---|
| [commaai/opendbc](https://github.com/commaai/opendbc) | MIT | Python, C, DBC files | 2026-10-28 | not read | GM Global A DBC files (powertrain, powertrain expansion, chassis, object, low speed); a firmware-version query table for GM ECUs using `1A` identification requests; evidence that 2020 and 2021 Silverado and Sierra 1500 share one platform definition. It decodes passive bus traffic only. | repo API; network.md and protocol.md rows |
| [OBDb/Chevrolet-Silverado-1500](https://github.com/OBDb/Chevrolet-Silverado-1500) | CC-BY-SA-4.0 | JSON and YAML | 2026-10-28 | | A signalset with mode 22 definitions (about 200 signals across ECM, TCM, brakes and body, several model years) and per-year test cases. Best open source for T1 mode 22 DIDs. | repo, commit feed |
| [OBDb/GMC-Sierra-1500](https://github.com/OBDb/GMC-Sierra-1500) | CC-BY-SA-4.0 | JSON and YAML | 2026-10-27 | | The same for the Sierra: 2021 captures of BCM tire data, ECM speed and oil pressure, TCM gear. Small. | repo, commit feed |
| [OBDb/SAEJ1979](https://github.com/OBDb/SAEJ1979) | CC-BY-SA-4.0 | JSON | 2026-10-10 | | Machine-readable J1979 mode 01 PIDs with bit offsets and scaling, including diesel aftertreatment PIDs. Basis for logging-diagnostics.md section 3. | repo |
| [hjtrbo/GM-ECU-Simulator](https://github.com/hjtrbo/GM-ECU-Simulator) | dual: AGPL-3.0 for personal and non-commercial use, a paid license for any business use | C# | 2026-07-04 | 16 | A J2534 simulator of GMW3110 ECUs (services 0x10, 0x1A, 0x22, 0x27, 0x28, 0x2C, 0x2D, 0x34, 0x36, 0x3B, 0x3E, 0xA2, 0xA5, 0xAA, 0xAE) with a model of SecurityAccess lockout, useful as a test target for the tool's own protocol code. Its README names seed-key families by module (E38, E67, E92, T43) and says the E92 five-byte cipher was recovered from a logging proxy and checked against 7 known seed and key pairs. The README says the code is AI-written. | repo, README, Core/Security README |
| [malibuw/ECM-seedkey-decoder](https://github.com/malibuw/ECM-seedkey-decoder) | none stated | Python | 2025-09-13 | 0 | Describes a decoder for the five-byte SecurityAccess of a Global A Delco E88, run with an OBDLink MX+ and python-can. Says the algorithm is selected by a one-byte ID with 256 variants, warns of lockout after a few wrong keys. Evidence that the OBDLink MX+ was used for SecurityAccess on a Global A ECM. Not the E46. | repo README (summary) |
| [hjtrbo/GM-Security-Tester](https://github.com/hjtrbo/GM-Security-Tester) | none stated | C# | 2026-05-13 | 2 | WPF tool for E38 seed and key through J2534. Different module. | API |
| [kompumaster/E38-KEYFCKR](https://github.com/kompumaster/E38-KEYFCKR) | none stated | C | 2023-12-27 | 7 | Brute-force tester for a two-byte seed on the E38. Different module, and a lockout risk; do not use. | API |
| [mikebb203/SeedtoKey](https://github.com/mikebb203/SeedtoKey) | not checked | not checked | 2021-01-29 | | Seed-to-key helper; listed for completeness. | commit feed only |
| [roffe/gocan](https://github.com/roffe/gocan) | MIT | Go | 2026-10-27 | 40 | A CAN library with a `gmlan` package (GMLAN client: ReadDataByIdentifier, SecurityAccess, programming mode), a `scantool` adapter package covering OBDLink SX and EX and STN1170 and STN2120 chips, and ELM327 support. Shows how an STN adapter carries GMLAN. It is a reference for the design in Rust. | repo (summary), [pkg.go.dev gmlan](https://pkg.go.dev/github.com/roffe/gocan/pkg/gmlan) |
| [rnd-ash/ecu_diagnostics](https://github.com/rnd-ash/ecu_diagnostics) | GPL-3.0 (crate GPL-3.0-only) | Rust | 2026-08-21 | 235 | UDS and KWP2000 client with ISO-TP and adapter abstractions. Rust, but GPL. Read for design only unless the tool is licensed GPL. | API, [crates.io](https://crates.io/crates/ecu_diagnostics) |
| [rnd-ash/OpenVehicleDiag](https://github.com/rnd-ash/OpenVehicleDiag) | GPL-3.0 | Rust | 2025-07-25 | 1021 | A Rust ECU diagnostics and car hacking application built on J2534 PassThru. Design reference. | API |
| [oxibus/automotive_diag](https://github.com/oxibus/automotive_diag) | Apache-2.0 (crate MIT OR Apache-2.0) | Rust | 2026-10-19 | 102 | Enumerations for UDS, KWP2000 and OBD services, error codes and session types. Directly usable for the service and negative-response names. | API, [crates.io](https://crates.io/crates/automotive_diag) |
| obd2-core ([crates.io](https://crates.io/crates/obd2-core)) | MIT OR Apache-2.0 | Rust | 2026-03-23 (crate update) | | A cross-platform OBD-II library, version 0.2.0. The repository record did not load from the API, so its GM coverage was not checked. | crates.io |
| [pylessard/python-udsoncan](https://github.com/pylessard/python-udsoncan) | MIT | Python | 2026-10-26 | 736 | A reference UDS client; useful to test the Rust engine against. | API |
| [pylessard/python-can-isotp](https://github.com/pylessard/python-can-isotp) | MIT | Python | 2026-08-22 | 315 | ISO-TP reference implementation. | API |
| socketcan-isotp and isotp-rs ([crates.io](https://crates.io/crates/socketcan-isotp), [isotp-rs](https://crates.io/crates/isotp-rs)) | BSD-3-Clause; GPL-3.0 | Rust | 2023-06-28; 2024-10-25 | | Rust ISO-TP crates. socketcan-isotp binds to the Linux kernel module, so it does not help over a serial adapter; isotp-rs is GPL. | crates.io |
| [collin80/SavvyCAN](https://github.com/collin80/SavvyCAN) | MIT | C++ | 2026-10-28 | 1898 | A CAN capture and analysis GUI. Useful for reading logs from the truck; it holds no GM data. | API |
| [iDoka/awesome-automotive-can-id](https://github.com/iDoka/awesome-automotive-can-id) | CC0-1.0 | list | 2026-08-12 | 1007 | A collected list of CAN IDs. Not checked for GM truck entries. | API |
| [maxpfeif/GMLAN](https://github.com/maxpfeif/GMLAN) | GPL-3.0 | C++ | 2018-10-01 | 13 | Old GMLAN traffic decoding tools. Pre-T1. | API |
| [tmkdev/gmlan_gw](https://github.com/tmkdev/gmlan_gw) | Unlicense | Python | 2017-08-01 | 16 | A gateway between GMLAN and GM 29-bit CAN. Pre-T1. | API |
| [andrew867/GMLAN](https://github.com/andrew867/GMLAN), [Afterglow/arduino-gmlan](https://github.com/Afterglow/arduino-gmlan) | GPL-2.0; none | Visual Basic; Arduino | 2013; 2012 | 16; 34 | Old GMLAN test programs. Historical only. | API |
| [zeroalphagit/delco-hacking](https://github.com/zeroalphagit/delco-hacking) | GPL-3.0 | Python | 2026-01-27 | 0 | Described as Delco hacking from the pcmhacking.net forum. Not reviewed. | API (description only) |

Forum sources worth naming as leads (not code, no license): the PCM Hacking forum threads on GM five-byte seed and key and the PCM Hammer tool that the decoder README recommends for checking the algorithm. The forum returned an access error from my fetch, so I read it only through search summaries.

Left out on purpose: a GitHub Pages site that hosts Vector technical reference PDFs for a GM T1XX power steering project (search hits for the GMW3110 service set, the gateway diagnostic add-on and the GM CANdesc layer). Its provenance is unclear and the material looks like supplier documentation. I did not use it, and anything it states is not cited elsewhere in these files.

## 3. What each group gives the design

| Need | Best open source | Gap |
|---|---|---|
| Mode 22 and J1979 definitions for reading | OBDb signalsets (data), OBDb SAEJ1979 (standard PIDs) | Diesel aftertreatment DIDs for a 2021 LM2 on 0x7E0 are absent |
| Module IDs and bus layout | opendbc, OBDb, the TechLink bulletins | IDs for K115, EBCM and the other modules |
| A Rust client for GMLAN and UDS framing | automotive_diag for names; gocan (Go) and ecu_diagnostics (GPL) as designs | No MIT or Apache Rust GMLAN client; write one |
| A test target for protocol code | GM-ECU-Simulator (AGPL for personal use; AI-written) | Only models older families; does not model the E46 or T93 |
| SecurityAccess for E46, T93, BCM | none | Neither width nor algorithm is public for these modules (security.md) |
| Configuration parameter layouts | none | Held by commercial editors only |
| Adapter handling of STN chips | gocan `scantool` package; the OBDLink FRPM | Project-specific |
