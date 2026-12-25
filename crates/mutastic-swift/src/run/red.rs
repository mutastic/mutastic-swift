//! What a red baseline says, as the Java and Rust editions say it: which tests fail without any
//! mutant and how, where their output is, and the command that runs each alone ([`message`]); the
//! way past them, for a person or for an agent ([`way_past`]); and the tests it names, read back
//! for the gate ([`failing_tests`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mutastic_core::parts::{Outcome, Test};
use tastic_output::untrusted::{escape, shell_word};

use super::xcode::XcodeRun;
use crate::xcode::xcodebuild::Destination;

/// How many failing tests are said with how they failed, and given a command.
const SHOWN: usize = 3;

/// What a red baseline's first line ends with, after the tests it names.
const FAILS: &str = " without any mutant, so mutastic can't judge one.";

/// What an agent is told of tests failing without any mutant, in place of the way past them:
/// leaving a test out is the person's call.
const AGENT_WAY_PAST: &str = "Find out whether the change or the test is wrong. Don't leave the \
     test out yourself: tell the person, or propose leaving it out under exclude-tests: in \
     mutastic.yaml with its reason, for them to decide.";

/// Where a test is run alone: a SwiftPM package's directory, with the XCTest bundle each of its
/// test artifacts runs, by the artifact's index, as a path in the package; or an Xcode project's
/// scheme and the destination its run used.
pub enum Runner<'a> {
    Package {
        given: &'a str,
        xctest_bundles: BTreeMap<usize, PathBuf>,
    },
    Xcode {
        given: &'a str,
        xcode: &'a XcodeRun,
        destination: &'a Destination,
    },
}

impl Runner<'_> {
    /// The command that runs `test` alone, to copy into a shell.
    fn alone(&self, test: &Test) -> String {
        match self {
            Runner::Package {
                given,
                xctest_bundles,
            } => {
                let package = if *given == "." {
                    String::new()
                } else {
                    format!(" --package-path {}", shell_word(given))
                };
                let by_runtime_name = xctest_bundles
                    .get(&test.artifact)
                    .filter(|_| test.name != test.display);
                if let Some(bundle) = by_runtime_name {
                    return by_xctest(given, &package, test, bundle);
                }
                format!(
                    "swift test{package} --filter {}",
                    shell_word(&filter(&test.display))
                )
            }
            Runner::Xcode {
                given,
                xcode,
                destination,
            } => {
                let opened = if *given == "." {
                    xcode.opened.clone()
                } else {
                    Path::new(given).join(&xcode.opened)
                };
                let container = if opened.extension().is_some_and(|e| e == "xcworkspace") {
                    "-workspace"
                } else {
                    "-project"
                };
                format!(
                    "xcodebuild test {container} {} -scheme {} -destination {} -only-testing:{}",
                    shell_word(&opened.display().to_string()),
                    shell_word(&xcode.scheme),
                    shell_word(&destination.argument()),
                    shell_word(&test.name)
                )
            }
        }
    }
}

/// The command that runs `test`, a test of an XCTest class XCTest selects by its runtime name, on
/// macOS: one declared inside another type, or named with `@objc(…)`. No `swift test --filter`
/// selects it, as `swift test` hands XCTest the Swift names its filter matched, and XCTest finds the
/// class by its runtime name alone; so the package's tests are built, and Apple's `xctest` runs the
/// test by that name from the `bundle` they're built into, as proptastic's rerun line does.
fn by_xctest(given: &str, package: &str, test: &Test, bundle: &Path) -> String {
    let bundle = if given == "." {
        bundle.to_path_buf()
    } else {
        Path::new(given).join(bundle)
    };
    format!(
        "swift build --build-tests{package} && xcrun xctest -XCTest {} {}",
        shell_word(&test.name),
        shell_word(&bundle.display().to_string())
    )
}

/// `swift test --filter`'s pattern for the test `display`, which it matches as a regular
/// expression against the test's id: the id with what a pattern reads escaped. Swift Testing's id
/// ends in its parentheses and is followed by where the test is, so the parentheses end it; an
/// XCTest id is anchored at its end.
fn filter(display: &str) -> String {
    let mut pattern = String::new();
    for c in display.chars() {
        if r"\.^$|?*+()[]{}".contains(c) {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    if !display.ends_with(')') {
        pattern.push('$');
    }
    pattern
}

/// `PricingTests.bigOrders() fails without any mutant, so mutastic can't judge one.`, how each
/// failed, where their output is, and the command that runs each alone, as the other editions say
/// it. [`failing_tests`] reads the names back.
pub fn message(failing: &[(&Test, &Outcome)], runner: &Runner, log: &Path) -> String {
    let one = failing.len() == 1;
    let named: Vec<String> = failing
        .iter()
        .map(|(test, outcome)| {
            if outcome.timed_out {
                format!("{} (it timed out)", test.display)
            } else if outcome.failure.as_deref() == Some("crash") {
                format!("{} (it crashed)", test.display)
            } else {
                test.display.clone()
            }
        })
        .collect();
    let shown = &failing[..failing.len().min(SHOWN)];
    let how = shown.iter().filter_map(|(test, outcome)| {
        let issue = escape(issue(&outcome.stdout, test)?);
        Some(if one {
            format!("It failed: {issue}")
        } else {
            format!("{} failed: {issue}", test.display)
        })
    });
    let (its, it) = if one {
        ("Its", "it")
    } else {
        ("Their", "each")
    };
    let mut lines = vec![format!(
        "{} {}{FAILS}",
        named.join(", "),
        if one { "fails" } else { "fail" }
    )];
    lines.extend(how);
    lines.push(format!(
        "{its} output is in {}. To run {it} alone:",
        log.display()
    ));
    lines.extend(
        shown
            .iter()
            .map(|(test, _)| format!("  {}", runner.alone(test))),
    );
    lines.join("\n")
}

/// The first issue a run's `output` says of `test`: `✘ <test>: <issue>` from a package's run,
/// where a Swift Testing test's id has where it is after it, `✘ <test>/<file>:<line>:<column>:
/// <issue>`, and `<test>: <issues>` from an Xcode project's.
fn issue<'a>(output: &'a str, test: &Test) -> Option<&'a str> {
    output.lines().find_map(|line| {
        let line = line.strip_prefix("✘ ").unwrap_or(line);
        [&test.name, &test.display].into_iter().find_map(|id| {
            let rest = line.strip_prefix(id.as_str())?;
            match rest.strip_prefix(": ") {
                Some(issue) => Some(issue),
                None if rest.starts_with('/') => rest.split_once(": ").map(|(_, issue)| issue),
                None => None,
            }
        })
    })
}

/// The tests a red baseline's `message` names, with the way past them before where their output
/// is, so the commands that run them alone stay last, to copy: for a person, leaving them out with
/// a reason, or for this run; for an agent, never that, but finding out what's wrong and telling
/// the person. Any other message as it is.
pub fn way_past(message: &str, agent: bool) -> String {
    let Some((names, _)) = failing_tests(message) else {
        return message.to_owned();
    };
    let line = if agent {
        AGENT_WAY_PAST.to_owned()
    } else if let [name] = names.as_slice() {
        format!(
            "To run without it until it's fixed, list it under exclude-tests: in mutastic.yaml \
             with a reason, or for this run add --exclude-tests={}",
            shell_word(name)
        )
    } else {
        format!(
            "To run without them until they're fixed, list them under exclude-tests: in \
             mutastic.yaml with a reason, or for this run add --exclude-tests={}",
            shell_word(&names.join(","))
        )
    };
    let output = ["\nIts output is in ", "\nTheir output is in "]
        .iter()
        .filter_map(|said| message.rfind(said))
        .max();
    match output {
        Some(at) => format!("{}\n{line}{}", &message[..at], &message[at..]),
        None => format!("{message}\n{line}"),
    }
}

/// The tests [`message`] names, if `message` is one, and the same in one line, `the tests fail
/// without any mutant: a (it timed out), b; their output is in <log>`, as the gate quotes it.
pub fn failing_tests(message: &str) -> Option<(Vec<String>, String)> {
    let headline = message.lines().next()?.strip_suffix(FAILS)?;
    let list = headline
        .strip_suffix(" fails")
        .or_else(|| headline.strip_suffix(" fail"))?;
    let log = message
        .lines()
        .find_map(|line| line.split_once(" output is in ")?.1.split_once(". To run "))
        .map(|(log, _)| log)?;
    let names = listed(list)
        .into_iter()
        .map(|entry| entry.split(" (it ").next().unwrap_or(entry).to_owned())
        .collect();
    Some((
        names,
        format!("the tests fail without any mutant: {list}; their output is in {log}"),
    ))
}

/// The tests a red baseline's list names, each as it's listed, with how it failed when it timed
/// out or crashed.
pub fn listed(list: &str) -> Vec<&str> {
    list.split(", ").filter(|test| !test.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test(display: &str) -> Test {
        Test {
            artifact: 0,
            name: display.to_owned(),
            display: display.to_owned(),
            display_name: None,
        }
    }

    /// A run's output, as the run writes it, where `test` failed with `issue`: a Swift Testing
    /// test's id has where it is after it.
    fn failed(issue: &str, test: &Test) -> Outcome {
        Outcome {
            failure: Some("assertion".into()),
            stdout: if test.display.ends_with(')') {
                format!("✘ {}/PricingTests.swift:28:2: {issue}\n", test.display)
            } else {
                format!("✘ {}: {issue}\n", test.display)
            },
            ..Outcome::default()
        }
    }

    #[test]
    fn one_failing_test_is_said_as_the_other_editions_say_it() {
        let name = "PricingTests.loyalCustomersGetFiveOff()";
        let red = test(name);
        let outcome = failed("Expectation failed: (… → 0) == 5", &red);
        let said = message(
            &[(&red, &outcome)],
            &Runner::Package {
                given: "samples/pricing",
                xctest_bundles: BTreeMap::new(),
            },
            Path::new("samples/pricing/.build/mutastic/tests.log"),
        );
        assert_eq!(
            said,
            "PricingTests.loyalCustomersGetFiveOff() fails without any mutant, so mutastic can't \
             judge one.\n\
             It failed: Expectation failed: (… → 0) == 5\n\
             Its output is in samples/pricing/.build/mutastic/tests.log. To run it alone:\n  \
             swift test --package-path samples/pricing --filter \
             'PricingTests\\.loyalCustomersGetFiveOff\\(\\)'"
        );
        let past = way_past(&said, false);
        let lines: Vec<&str> = past.lines().collect();
        assert_eq!(
            lines[2],
            "To run without it until it's fixed, list it under exclude-tests: in mutastic.yaml \
             with a reason, or for this run add \
             --exclude-tests='PricingTests.loyalCustomersGetFiveOff()'"
        );
        assert!(lines[3].starts_with("Its output is in "));
        assert!(way_past(&said, true).contains("Don't leave the test out yourself"));
        assert_eq!(way_past("the build failed", false), "the build failed");
    }

    #[test]
    fn an_xcode_projects_failing_test_is_run_alone_by_xcodebuild() {
        use crate::project::xcode::pbxproj::Platform;
        let red = test("PricingTests/PricingTests/loyalCustomersGetFiveOff()");
        let outcome = Outcome {
            failure: Some("assertion".into()),
            stdout: format!("{}: Expectation failed: (… → 0) == 5\n", red.name),
            ..Outcome::default()
        };
        let xcode = XcodeRun {
            opened: "Pricing.xcodeproj".into(),
            scheme: "Pricing".into(),
            platform: Platform::MacOs,
            modules: Vec::new(),
            outside: Vec::new(),
        };
        let said = message(
            &[(&red, &outcome)],
            &Runner::Xcode {
                given: ".",
                xcode: &xcode,
                destination: &Destination::MacOs,
            },
            Path::new(".build/mutastic/tests.log"),
        );
        let lines: Vec<&str> = said.lines().collect();
        assert_eq!(lines[1], "It failed: Expectation failed: (… → 0) == 5");
        assert_eq!(
            lines[3],
            "  xcodebuild test -project Pricing.xcodeproj -scheme Pricing -destination \
             platform=macOS -only-testing:'PricingTests/PricingTests/loyalCustomersGetFiveOff()'"
        );
        assert!(
            way_past(&said, false)
                .contains("--exclude-tests='PricingTests/PricingTests/loyalCustomersGetFiveOff()'")
        );
    }

    /// On macOS XCTest selects a class declared inside another type only by its runtime name, and
    /// `swift test --filter` hands it the Swift name: the line that ran it alone once ran nothing
    /// and passed. Each library's artifact keeps its own index, so a Swift Testing test, whose
    /// name is its whole id, keeps its `--filter`.
    #[test]
    fn a_nested_xctest_class_is_run_alone_by_its_runtime_name() {
        let nested = Test {
            artifact: 1,
            name: "_TtCC9ShopTests13SurchargeCase5Inner/testAddsThree".to_owned(),
            display: "ShopTests.SurchargeCase.Inner/testAddsThree".to_owned(),
            display_name: None,
        };
        let top = Test {
            artifact: 1,
            ..test("ShopTests.SurchargeCase/testNothing")
        };
        let swift_testing = Test {
            artifact: 0,
            name: "ShopTests.adds()/ShopTests.swift:3:2".to_owned(),
            display: "ShopTests.adds()".to_owned(),
            display_name: None,
        };
        let bundle = PathBuf::from(".build/debug/ShopPackageTests.xctest");
        let failed = Outcome::default();
        let alone = |given| {
            let said = message(
                &[
                    (&nested, &failed),
                    (&top, &failed),
                    (&swift_testing, &failed),
                ],
                &Runner::Package {
                    given,
                    xctest_bundles: BTreeMap::from([(1, bundle.clone())]),
                },
                Path::new("tests.log"),
            );
            said.lines()
                .skip_while(|line| !line.ends_with("To run each alone:"))
                .skip(1)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            alone("."),
            [
                "  swift build --build-tests && xcrun xctest -XCTest \
                 _TtCC9ShopTests13SurchargeCase5Inner/testAddsThree \
                 .build/debug/ShopPackageTests.xctest",
                "  swift test --filter 'ShopTests\\.SurchargeCase/testNothing$'",
                "  swift test --filter 'ShopTests\\.adds\\(\\)'",
            ]
        );
        assert_eq!(
            alone("my shop")[0],
            "  swift build --build-tests --package-path 'my shop' && xcrun xctest -XCTest \
             _TtCC9ShopTests13SurchargeCase5Inner/testAddsThree \
             'my shop/.build/debug/ShopPackageTests.xctest'"
        );
    }

    #[test]
    fn a_red_baselines_tests_are_read_back_for_the_gate() {
        let (a, b) = (test("A.t()"), test("B/testB"));
        let timed_out = Outcome {
            timed_out: true,
            ..Outcome::default()
        };
        let said = message(
            &[(&a, &timed_out), (&b, &failed("XCTAssertTrue failed", &b))],
            &Runner::Package {
                given: ".",
                xctest_bundles: BTreeMap::new(),
            },
            Path::new("tests.log"),
        );
        assert!(said.contains("\nB/testB failed: XCTAssertTrue failed\n"));
        assert!(said.contains("\n  swift test --filter 'B/testB$'"));
        let (tests, line) = failing_tests(&said).unwrap_or_default();
        assert_eq!(tests, ["A.t()", "B/testB"]);
        assert_eq!(
            line,
            "the tests fail without any mutant: A.t() (it timed out), B/testB; their output is \
             in tests.log"
        );
        assert!(way_past(&said, false).contains("--exclude-tests='A.t(),B/testB'"));
    }
}
