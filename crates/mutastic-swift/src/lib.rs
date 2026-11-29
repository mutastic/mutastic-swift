//! mutastic for Swift: the engine and the command line. Each module is in a layer, and uses only
//! its own layer and those below it, as ARCHITECTURE.md's "Layers" has them (`tests/layers.rs`).

pub mod at;
pub mod build;
pub mod cli;
pub mod commanding;
pub mod commands;
pub mod failure;
pub mod project;
pub mod report;
pub mod run;
pub mod runner;
pub mod scratch;
pub mod xcode;
