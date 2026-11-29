//! Every command but `run` on Linux and macOS, run as a person runs it, says the edition can't
//! test anything yet, and exits 2.

use std::process::Command;

#[test]
fn every_command_but_a_run_says_the_edition_is_not_ready() {
    let mut commands = vec![&[][..], &["--version"][..], &["explain", "m1"][..]];
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        commands.push(&["run", "."][..]);
    }
    for args in commands {
        let output = Command::new(env!("CARGO_BIN_EXE_mutastic-swift"))
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(
            output.stdout.is_empty(),
            "{args:?}: stdout holds only results"
        );
        assert_eq!(
            stderr,
            "mutastic: the Swift edition can't test a project yet: it's still being built.\n\
             Until its first release, mutastic tests Java and Rust projects. To test one:\n  \
             mutastic run <project directory>\n",
            "{args:?}"
        );
    }
}
