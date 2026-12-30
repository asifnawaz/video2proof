//! The core of video2proof: the film format, the reader, the maths, the check contract, the runner and the reports.
//! See docs/DESIGN.md and docs/FORMAT.md.
/// The name of the program, as a literal. It stands here, in the Cargo.toml files, in NAME of the two film writers under
/// recorders/ and in the documents; nothing else in the code spells it.
#[macro_export]
macro_rules! name {
    () => {
        "video2proof"
    };
}
pub const NAME: &str = name!();
/// The file with limits, intent and waivers.
pub const CONFIG_FILE: &str = concat!(name!(), ".toml");

pub mod color;
pub mod config;
pub mod contract;
mod fast;
pub mod film;
pub mod math;
pub mod model;
pub mod registry;
pub mod report;
pub mod solve;
pub mod sound;
#[doc(hidden)]
pub mod testkit;
