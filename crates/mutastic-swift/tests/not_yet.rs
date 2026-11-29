//! The command line as a person meets it: the help, a mistake, and every command every edition
//! has that the Swift edition is still building, each said as the core's parser says it.

use std::process::Command;

/// mutastic run with `args` in the pricing sample, a SwiftPM package: its status, stdout and
/// stderr.
fn mutastic(args: &[&str]) -> (Option<i32>, String, String) {
    let pricing = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pricing");
    let output = Command::new(env!("CARGO_BIN_EXE_mutastic-swift"))
        .args(args)
        .current_dir(pricing)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// With nothing to do, the help goes to stderr and mutastic exits 2: stdout holds only results.
#[test]
fn nothing_to_do_is_the_help_on_stderr() {
    let (code, stdout, stderr) = mutastic(&[]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
    assert!(stderr.contains("run [DIR] [OPTIONS]"), "{stderr}");
    assert!(stderr.contains("verify ID[,ID…] [DIR]"), "{stderr}");
}

/// A mistyped command or option is named, with the one meant and the line to run.
#[test]
fn a_mistake_is_corrected() {
    let (code, _, stderr) = mutastic(&["rnu", "."]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("There's one called run."), "{stderr}");
    let (code, _, stderr) = mutastic(&["run", ".", "--thresold=70"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("There's one called --threshold."),
        "{stderr}"
    );
}

/// A command every edition has that the Swift edition is still building says so, by its name,
/// and exits 2, rather than run as something else.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_command_still_being_built_names_itself() {
    // `gate` alone asks what to do; `open` is one of its actions.
    let lines: [&[&str]; 6] = [
        &["explain"],
        &["ignore"],
        &["next"],
        &["mutants"],
        &["gate", "open"],
        &["baseline"],
    ];
    for line in lines {
        let command = line[0];
        let (code, _, stderr) = mutastic(line);
        assert_eq!(code, Some(2), "{command}: {stderr}");
        assert!(
            stderr.starts_with(&format!(
                "mutastic: the Swift edition has no `{command}` yet"
            )),
            "{command}: {stderr}"
        );
    }
}
