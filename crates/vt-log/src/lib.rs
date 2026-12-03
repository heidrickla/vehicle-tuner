//! vt-log: vehicle PIDs and the phone's sensors in one recording, and what is read from it.
//!
//! | Module | Holds |
//! |---|---|
//! | `phone` | the phone's sensor stream format and its line splitter |
//! | `entry` | the recording format |
//! | `record` | the logging run |
//! | `speedo` | the speedometer summary |

pub mod entry;
pub mod phone;
pub mod record;
pub mod speedo;
