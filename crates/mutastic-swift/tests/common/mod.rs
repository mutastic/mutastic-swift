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

/// The site finder, built as the helper's tests build it, once for each test binary: each build
/// links `.build/debug` again, so one beside another test's run could leave it with no finder to
/// start.
#[allow(dead_code, reason = "not every test binary needs the site finder")]
pub fn synsites() -> &'static std::path::Path {
    static BUILT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let helper = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../helper");
        let built = std::process::Command::new("swift")
            .env("TMPDIR", env!("CARGO_TARGET_TMPDIR"))
            .args([
                "build",
                "--product",
                "synsites",
                "--force-resolved-versions",
            ])
            .current_dir(&helper)
            .status()
            .unwrap_or_else(|error| panic!("swift build: {error}; is Swift on PATH?"));
        assert!(built.success(), "swift build failed for the site finder");
        helper.join(".build/debug/synsites")
    })
}
