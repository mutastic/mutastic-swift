//! What every test that runs the binary shares.

use std::process::Command;

/// The binary, without the variables a coding agent's harness sets in its shell, which pick the
/// agent format (decision 75): a test run from an agent's shell sees mutastic as a person does, as
/// CI does. A test that wants an agent's sets one.
pub fn mutastic() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mutastic-swift"));
    for harness in mutastic_core::harness::HARNESSES
        .iter()
        .chain(mutastic_core::harness::PROGRESS_ONLY)
    {
        command.env_remove(harness);
    }
    command
}
