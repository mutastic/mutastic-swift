//! The command line as a person meets it: the help, a mistake, and the commands every edition
//! has, run by the core, each said as the core says it.

mod common;

/// mutastic run with `args` in the pricing sample, a SwiftPM package: its status, stdout and
/// stderr.
fn mutastic(args: &[&str]) -> (Option<i32>, String, String) {
    let pricing = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pricing");
    let output = common::mutastic()
        .args(args)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .current_dir(pricing)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Held by each test that runs pricing's mutants: two runs on one package rewrite each other's
/// `.build/mutastic`, until the core locks it (the plan's "one run a package").
static PRICING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The lock on pricing's runs, whether or not a test that held it failed.
fn pricing_runs() -> std::sync::MutexGuard<'static, ()> {
    PRICING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Without the site finder, a command says where it looked and how to build it.
#[cfg(target_os = "linux")]
#[test]
fn a_missing_site_finder_is_named_with_the_way_to_build_it() {
    let pricing = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pricing");
    let output = common::mutastic()
        .args(["mutants"])
        .env("MUTASTIC_SWIFT_SYNSITES", "/nowhere/synsites")
        .current_dir(pricing)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("the site finder, synsites, isn't at /nowhere/synsites"),
        "{stderr}"
    );
    assert!(
        stderr.contains("swift build --package-path helper --product synsites"),
        "{stderr}"
    );
}

/// With nothing to do, the help goes to stderr and mutastic exits 2: stdout holds only results.
/// With nothing to do, what to run first, on stderr, and where the rest is (decision 77); `--help`
/// starts with the same before the whole reference.
#[test]
fn nothing_to_do_is_where_to_start_on_stderr() {
    let (code, stdout, stderr) = mutastic(&[]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
    assert!(stderr.contains("Start here:"), "{stderr}");
    assert!(stderr.contains("mutastic run --since=HEAD"), "{stderr}");
    assert!(stderr.contains("mutastic init --agents"), "{stderr}");
    assert!(
        stderr.contains("mutastic --help shows every command"),
        "{stderr}"
    );
    assert!(!stderr.contains("run [DIR] [OPTIONS]"), "{stderr}");
    let (code, help, stderr) = mutastic(&["--help"]);
    assert_eq!(code, Some(0), "{stderr}");
    let start = help.find("Start here:").unwrap_or_else(|| panic!("{help}"));
    let usage = help.find("Usage:").unwrap_or_else(|| panic!("{help}"));
    assert!(start < usage, "{help}");
    assert!(help.contains("run [DIR] [OPTIONS]"), "{help}");
}

/// `init --agents` prints the notes for a coding agent's instructions on stdout and nothing else,
/// and `--write` writes them into DIR's AGENTS.md: neither reads a package or needs Swift's tools
/// (decision 76).
#[test]
fn init_prints_the_agents_notes_and_writes_them_when_asked() {
    let version = env!("CARGO_PKG_VERSION");
    let (code, stdout, stderr) = mutastic(&["init", "--agents"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.starts_with(&format!("<!-- mutastic {version} agent notes")),
        "{stdout}"
    );
    assert!(stdout.contains("mutastic run --since=HEAD"), "{stdout}");
    assert!(
        stdout.ends_with("<!-- end of mutastic agent notes -->\n"),
        "{stdout}"
    );
    let dir = std::env::temp_dir().join(format!("mutastic-swift-init-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(dir.join("AGENTS.md"), "# Our agents\n")
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(["init", "--agents", "--write"])
        .current_dir(&dir)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let written = std::fs::read_to_string(dir.join("AGENTS.md")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(written.starts_with("# Our agents\n"), "{written}");
    assert!(written.contains(&stdout), "{written}");
}

/// `doctor` reads files alone (decision 87), so it needs neither Swift nor the site finder, and
/// runs on any system: here there's neither. What's broken fails it; what's to improve doesn't.
#[test]
fn doctor_needs_none_of_swifts_tools() {
    let dir = std::env::temp_dir().join(format!("mutastic-swift-doctor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(dir.join("Package.swift"), "").unwrap_or_else(|error| panic!("{error}"));
    let doctor = || {
        let output = common::mutastic()
            .arg("doctor")
            .current_dir(&dir)
            .env("PATH", "")
            .env("MUTASTIC_SWIFT_SYNSITES", dir.join("none"))
            .output()
            .unwrap_or_else(|error| panic!("{error}"));
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        (output.status.code(), stdout)
    };
    let well = doctor();
    std::fs::write(dir.join("mutastic.yaml"), "threshold: 90\n")
        .unwrap_or_else(|error| panic!("{error}"));
    let broken = doctor();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(well.0, Some(0), "{}", well.1);
    assert!(
        well.1.ends_with("[PASS] 1 to improve · 5 fine\n"),
        "{}",
        well.1
    );
    assert_eq!(broken.0, Some(1), "{}", broken.1);
    assert!(broken.1.contains("mutastic.yaml:1\n"), "{}", broken.1);
}

/// The version is the release train's, as the other editions', never the placeholder `0.0.0`
/// that the banner, the reports and the shards once said.
#[test]
fn the_version_is_the_trains() {
    let version = env!("CARGO_PKG_VERSION");
    assert_ne!(version, "0.0.0");
    let (code, stdout, stderr) = mutastic(&["--version"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(stdout, format!("mutastic-swift {version}\n"));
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

/// `mutants` lists the package's mutants, by id, without building anything.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn mutants_lists_them_by_id() {
    let (code, stdout, stderr) = mutastic(&["mutants"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.contains("m86f9a31d Sources/Pricing/Pricing.swift:12:14 mutastic/boundary"),
        "{stdout}"
    );
}

/// A directory inside the package walks up to it, as `swift build` finds the package: the same
/// mutants as the package's own directory, whether it's typed from here or whole.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_directory_inside_the_package_is_the_package() {
    let (_, package, _) = mutastic(&["mutants"]);
    let (code, inside, stderr) = mutastic(&["mutants", "Sources/Pricing"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(inside, package);
    let whole = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/pricing/Tests")
        .display()
        .to_string();
    let (code, from_tests, stderr) = mutastic(&["mutants", &whole]);
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(from_tests, package);
}

/// `gate check` with no task open says so, and exits 2.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn the_gate_has_nothing_to_check_until_a_task_opens() {
    let (code, _, stderr) = mutastic(&["gate", "check"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.starts_with("mutastic"), "{stderr}");
}

/// `--at` takes the mutants on a line: pricing's three on its `total >= 100`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn at_takes_the_mutants_on_a_line() {
    let (code, stdout, stderr) = mutastic(&["mutants", "--at=Sources/Pricing/Pricing.swift:12"]);
    assert_eq!(code, Some(0), "{stderr}");
    let ids: Vec<&str> = stdout
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|word| word.starts_with('m') && word.len() == 9)
        .collect();
    assert_eq!(ids, ["m8dfdbb10", "mee8738a6", "m86f9a31d"], "{stdout}");
}

/// The transfers sample's mutants keep their ids: users' ignores and baselines name them.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn the_transfers_sample_keeps_its_ids() {
    let transfers =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/transfers");
    let output = common::mutastic()
        .args(["mutants", "--operators=all"])
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .current_dir(transfers)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let ids: Vec<&str> = stdout
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|word| word.starts_with('m') && word.len() == 9)
        .collect();
    assert_eq!(
        ids,
        [
            "ma1d3d322",
            "mf1324cbf",
            "m2dbd48ca",
            "mc2562a20",
            "mf3e34b58",
            "m716127f1",
            "mb304461c",
            "m4db36c5a",
            "m38b6c713",
        ],
        "{stdout}"
    );
}

/// A line with no mutant on it is refused, with the nearest lines that have one and the command
/// that lists them, never a run of none; and a file mutastic doesn't mutate is named as such.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn at_refuses_a_line_with_no_mutant_and_names_the_nearest() {
    let (code, _, stderr) = mutastic(&["mutants", "--at=Sources/Pricing/Pricing.swift:1"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("no mutant on Pricing.swift:1; there are on 12, 13, 15, 20 and 21."),
        "{stderr}"
    );
    assert!(
        stderr.contains("mutastic mutants --at=Sources/Pricing/Pricing.swift:12-21 ."),
        "{stderr}"
    );
    let (code, _, stderr) = mutastic(&["mutants", "--at=Package.swift:3"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("isn't in the package's sources"),
        "{stderr}"
    );
    assert!(stderr.contains("in Sources/Pricing"), "{stderr}");
}

/// A run split in two shares, put back together with `--from-shards`, is the whole run: pricing's
/// 11 mutants, 10 caught and 1 missed.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn shares_put_together_are_the_whole_run() {
    let _runs = pricing_runs();
    for share in ["--shard=1/2", "--shard=2/2"] {
        let (code, _, stderr) = mutastic(&["run", share, "--threshold=0", "--report=json"]);
        assert_eq!(code, Some(0), "{share}: {stderr}");
    }
    let (code, stdout, stderr) = mutastic(&[
        "run",
        "--from-shards=.build/mutastic/shares",
        "--format=concise",
        "--report=none",
    ]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stdout.contains("✓ 10 caught · ✗ 1 missed"), "{stdout}");
    assert!(stdout.contains("90.9%"), "{stdout}");
}

/// An argument after `--` that fights how mutastic builds is refused by name, as is one in
/// `MUTASTIC_BUILD_ARGS`, before anything is built.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_build_argument_that_fights_mutastic_is_refused() {
    let (code, _, stderr) = mutastic(&["run", "--", "-c", "release"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("-c can't be passed to swift build: mutastic runs the debug build's tests"),
        "{stderr}"
    );
    let pricing = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pricing");
    let output = common::mutastic()
        .args(["mutants"])
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .env("MUTASTIC_BUILD_ARGS", "--triple x86_64-unknown-linux-musl")
        .current_dir(pricing)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("MUTASTIC_BUILD_ARGS: --triple can't be passed to swift build"),
        "{stderr}"
    );
}

/// An Xcode project's arguments are xcodebuild's: a build setting and `-jobs` are taken, and one
/// that chooses what mutastic chooses is refused as xcodebuild's.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn an_xcode_projects_build_arguments_are_xcodebuilds() {
    let hosted =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode/hosted");
    let mutants = |args: &[&str]| {
        let output = common::mutastic()
            .arg("mutants")
            .args(args)
            .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
            .current_dir(&hosted)
            .output()
            .unwrap_or_else(|error| panic!("{error}"));
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), stderr)
    };
    let (code, stderr) = mutants(&["--", "SWIFT_ACTIVE_COMPILATION_CONDITIONS=CI", "-jobs", "2"]);
    assert_eq!(code, Some(0), "{stderr}");
    let (code, stderr) = mutants(&["--", "-destination", "platform=macOS"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("-destination can't be passed to xcodebuild"),
        "{stderr}"
    );
}

/// What follows `--` reaches `swift build`: an option it doesn't take fails the build, where the
/// same run without it passes.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn the_build_gets_what_follows_the_double_dash() {
    let _runs = pricing_runs();
    let (code, _, stderr) = mutastic(&["run", "--only=m86f9a31d", "--", "--sanitize", "nonsense"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(stderr.contains("build"), "{stderr}");
    let (code, stdout, stderr) = mutastic(&[
        "run",
        "--only=m86f9a31d",
        "--format=concise",
        "--",
        "-Xswiftc",
        "-DMUTASTIC_TEST_FLAG",
    ]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stdout.contains("m86f9a31d is still missed"), "{stdout}");
}

/// An Xcode project's mutants are listed as a package's are, from the targets its scheme's tests
/// test; with several schemes it could use and none named, it names them and the commands that
/// choose each.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn an_xcode_projects_mutants_are_listed_and_its_scheme_chosen() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode");
    let list = |dir: &str, extra: &[&str]| {
        let output = common::mutastic()
            .arg("mutants")
            .arg(dir)
            .args(extra)
            .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
            .current_dir(&fixtures)
            .output()
            .unwrap_or_else(|error| panic!("{error}"));
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };
    let (code, stdout, stderr) = list("synced-folders", &[]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.contains("Shop/Cart/Cart.swift:10:16 mutastic/boundary >= becomes > in Cart.total"),
        "{stdout}"
    );
    assert!(stdout.contains("9 mutants"), "{stdout}");
    let (code, _, stderr) = list("alamofire", &[]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("has 2 schemes with tests mutastic can run, and none was named"),
        "{stderr}"
    );
    assert!(
        stderr.contains("mutastic run alamofire --scheme='Alamofire macOS'"),
        "{stderr}"
    );
    let (code, stdout, stderr) = list("synced-folders", &["--scheme=Shop"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stdout.contains("9 mutants"), "{stdout}");
}

/// mutastic run with `args` in a copy of the pricing sample that has `config` as its
/// `mutastic.yaml`: its status, stdout and stderr.
fn configured(config: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let pricing = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pricing");
    let copy = mutastic_swift::scratch::Scratch::in_dir(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")),
        "configured",
    )
    .unwrap_or_else(|error| panic!("{error}"));
    mutastic_swift::project::copy::copy_package(&pricing, copy.path())
        .unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(copy.path().join("mutastic.yaml"), config)
        .unwrap_or_else(|error| panic!("{error}"));
    let output = common::mutastic()
        .args(args)
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .current_dir(copy.path())
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A package's `mutastic.yaml` is read, from the package's directory or one inside it: what it
/// chooses is used, and a key or a value it doesn't have is refused, with the file and line,
/// before anything runs.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_packages_mutastic_yaml_is_read_and_checked() {
    let (code, _, stderr) = configured("rulez:\n  - skip: Pricing.*\n", &["mutants"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("mutastic.yaml line 1: rulez: isn't a section. There's one called rules:."),
        "{stderr}"
    );
    let (code, _, stderr) = configured("operators:\n  - strem\n", &["mutants", "Sources"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains("mutastic.yaml line 2: strem isn't an operator mutastic has."),
        "{stderr}"
    );
    let (code, stdout, stderr) = configured("operators:\n  - mutastic/math\n", &["mutants"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stdout.contains("mutastic/math"), "{stdout}");
    assert!(!stdout.contains("mutastic/boundary"), "{stdout}");
}

/// A directory that isn't there is said as typed, with where it was looked for, then what to test
/// instead and the command on it: a directory beside it a slip away from its name, else the package
/// it would be in.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_missing_directory_ends_in_the_command_to_run_instead() {
    let pricing = std::fs::canonicalize(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pricing"),
    )
    .unwrap_or_else(|error| panic!("{error}"));
    let (code, _, stderr) = mutastic(&["run", "Sorces", "--format=brief"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.ends_with(&format!(
            "there's no directory Sorces in {}.\nThere's a directory called Sources. To test \
             it:\n  mutastic run Sources --format=brief\n",
            pricing.display()
        )),
        "{stderr}"
    );
    let (code, _, stderr) = mutastic(&["run", "nosuch"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.ends_with("\nThe package here is pricing. To test it:\n  mutastic run\n"),
        "{stderr}"
    );
}

/// A directory with no project in it or above it says where mutastic looked, and for what, then
/// the command to run on a project.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn no_project_ends_in_the_command_to_run_on_one() {
    let empty = mutastic_swift::scratch::Scratch::new("no-project")
        .unwrap_or_else(|error| panic!("{error}"));
    let typed = empty.path().display().to_string();
    let (code, _, stderr) = mutastic(&["verify", "m86f9a31d", &typed]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.starts_with(&format!(
            "mutastic: there's no project in {typed} for mutastic to test.\nIt looked in "
        )),
        "{stderr}"
    );
    assert!(
        stderr.ends_with(
            "for a Package.swift, an .xcodeproj or an .xcworkspace.\nGo to your project, or \
             name its directory:\n  mutastic verify m86f9a31d <project directory>\n"
        ),
        "{stderr}"
    );
}

/// A Swift older than 6.0 first on the `PATH` is refused by name, with where to get one, before
/// anything is built.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_swift_older_than_6_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let old = mutastic_swift::scratch::Scratch::new("old-swift")
        .unwrap_or_else(|error| panic!("{error}"));
    let swift = old.path().join("swift");
    std::fs::write(
        &swift,
        "#!/bin/sh\necho 'Swift version 5.10.1 (swift-5.10.1-RELEASE)'\n",
    )
    .unwrap_or_else(|error| panic!("{error}"));
    std::fs::set_permissions(&swift, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|error| panic!("{error}"));
    let path = format!(
        "{}:{}",
        old.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let pricing = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pricing");
    let output = common::mutastic()
        .args(["run", "--format=jsonl"])
        .env("MUTASTIC_SWIFT_SYNSITES", common::synsites())
        .env("PATH", path)
        .current_dir(pricing)
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.starts_with(
            "mutastic: the swift on the PATH is 5.10.1, and the Swift edition builds and runs a \
             project's tests with Swift 6.0 or later.\n"
        ),
        "{stderr}"
    );
    assert!(stdout.contains("\"reason\":\"run-failed\""), "{stdout}");
}
