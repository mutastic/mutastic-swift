//! Everything that needs Xcode or macOS, behind one narrow interface: CI's macOS job runs when this
//! changes, and everything else is built and tested on Linux. What Xcode's tools print is recorded
//! on a Mac as fixtures, so reading it is tested on Linux too.

pub mod printed;
pub mod results;
pub mod run;
pub mod runtime_names;
pub mod simulators;
pub mod testing_helper;
pub mod xcodebuild;
