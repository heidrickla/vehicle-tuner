//! The diagnostic layer: OBD services and UDS reads over the adapter link, with positive,
//! negative and response-pending parsing, and the vehicle profiles the probe reads by.
//!
//! | Module | Holds |
//! |---|---|
//! | `response` | one request, its outcome, NRC 0x78 handling |
//! | `uds` | 0x22 ReadDataByIdentifier, 0x19 ReadDTCInformation, 0x2E WriteDataByIdentifier |
//! | `obd` | modes 01, 03, 07, 09, 0A |
//! | `pids` | mode 01 live-data PIDs and their scalings |
//! | `dtc` | DTC text forms, status bits and failure types |
//! | `nrc` | negative response code names |
//! | `profile` | vehicle profiles: buses, modules, identification DIDs |
//! | `identity` | the VIN a read names (the PCM's, else two agreeing modules') and whether it is the vehicle a profile or file names |

pub mod dtc;
pub mod identity;
pub mod nrc;
pub mod obd;
pub mod pids;
pub mod profile;
pub mod response;
pub mod uds;

pub use response::{DiagError, Outcome, Read, request};
