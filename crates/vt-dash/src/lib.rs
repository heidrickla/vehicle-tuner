//! vt-dash: a dashboard for the vehicles, served to a browser on this computer or a phone.
//!
//! | Module | Holds |
//! |---|---|
//! | `vehicle` | the vehicles, their saved reads, and the newest of each module's data |
//! | `settings` | the settings model and who may change what |
//! | `f150` | the Ford's settings, generated from the as-built map |
//! | `durango` | the Dodge's settings, from its list in `docs/map/durango` |
//! | `plan` | a planned write and its restore |
//! | `session` | one connection: live values, full reads, checked writes |
//! | `sim` | the simulated vehicle and adapter |
//! | `store` | voltage history, backups and the record of changes |
//! | `app` | what the pages show and may ask for |
//! | `web` | HTTP |

pub mod app;
pub mod durango;
pub mod f150;
pub mod plan;
pub mod session;
pub mod settings;
pub mod sim;
pub mod store;
pub mod vehicle;
pub mod web;
