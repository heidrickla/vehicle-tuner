//! The as-built map of a 2015-2020 F-150 built from the community FORScan spreadsheet:
//! modules, blocks and the fields inside them, plus feature recipes and reference tables;
//! and the reader that decodes Ford's factory as-built file for a VIN against that map.

pub mod build;
pub mod compare;
pub mod decode;
pub mod diff;
pub mod factory;
pub mod factory_doc;
pub mod grid;
pub mod model;
pub mod parse;
pub mod sheets;
pub mod styles;
pub mod text;
pub mod workbook;
