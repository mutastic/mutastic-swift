//! The Swift edition, as the core's traits name it: its own words ([`Edition`]), what it knows
//! besides the core's model ([`Extension`]), and how `mutastic.yaml` reads for it
//! ([`Configuring`]).

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;

use mutastic_core::config::Configuring;
use mutastic_core::edition::{Edition, Extension};

use crate::project::{conditions, package};
use crate::runner::binary::Launcher;

/// The Swift edition, as the core names it.
///
/// It holds what its parts need from outside: the site finder, and how tests are started here.
#[derive(Debug, Clone)]
pub struct Swift {
    /// The site finder, `synsites`.
    pub synsites: PathBuf,
    /// How the test binary is started here.
    pub launcher: Launcher,
}

impl Default for Swift {
    /// The site finder `MUTASTIC_SWIFT_SYNSITES` names, or `synsites` beside this binary; and this
    /// machine's launcher, or the direct one where Xcode's can't be found, whose run then fails
    /// to start, saying so.
    fn default() -> Self {
        Swift {
            synsites: synsites(),
            launcher: Launcher::here().unwrap_or_default(),
        }
    }
}

/// The site finder: `MUTASTIC_SWIFT_SYNSITES`, or `synsites` beside this binary, as a release and
/// `just install` lay them out (`scripts/package.sh`).
pub fn synsites() -> PathBuf {
    if let Some(named) = std::env::var_os("MUTASTIC_SWIFT_SYNSITES") {
        return PathBuf::from(named);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| beside(&exe))
        .unwrap_or_else(|| PathBuf::from("synsites"))
}

/// `synsites` in the directory the binary `exe` is really in: a link to it from elsewhere, such
/// as one on the `PATH`, is followed first, since macOS names the binary by the link.
fn beside(exe: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(exe).unwrap_or_else(|_| exe.to_path_buf());
    Some(real.parent()?.join("synsites"))
}

impl Edition for Swift {
    const NAME: &'static str = "swift";
    const ISSUES: &'static str = "https://github.com/mutastic/mutastic-swift/issues";
    const TOOLS: &'static [&'static str] = &["mutastic-swift ", "git ", "swift ", "xcrun "];
    const SOURCES: &'static [&'static str] = &["*.swift"];
    const PATH_SEPARATOR: &'static str = ".";
    const BUILD_STEPS: &'static [&'static str] = &["build"];
}

impl Extension for Swift {
    type Function = Declaration;
    type Project = Package;
    type Run = Toolchain;
}

/// The Swift a run built with, as `swift --version` names it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Toolchain {
    /// `6.3.3`, or empty when it couldn't be read.
    pub version: String,
}

/// The oldest Swift the edition builds a project's tests with: Swift 6.0, Xcode 16's.
pub const OLDEST_SWIFT: (u32, u32) = (6, 0);

impl Toolchain {
    /// The `swift` on `PATH`'s version, asked once: every command checks it, and a run names it.
    pub fn here() -> Self {
        static HERE: std::sync::OnceLock<Toolchain> = std::sync::OnceLock::new();
        HERE.get_or_init(Self::asked).clone()
    }

    /// Whether this Swift is [`OLDEST_SWIFT`] or later; `None` when its version couldn't be read.
    pub fn new_enough(&self) -> Option<bool> {
        Some(self.major_and_minor()? >= OLDEST_SWIFT)
    }

    /// The first two numbers of its version, `(6, 4)`; `None` when it couldn't be read.
    pub fn major_and_minor(&self) -> Option<(u32, u32)> {
        let mut numbers = self.version.split('.').map(str::parse::<u32>);
        let major = numbers.next()?.ok()?;
        let minor = numbers.next().unwrap_or(Ok(0)).ok()?;
        Some((major, minor))
    }

    /// The number after `Swift version`, as `swift --version` says it. It's given a temporary
    /// directory of its own, gone after, as it leaves one behind in any it's given.
    fn asked() -> Self {
        let tmp = crate::scratch::Scratch::new("toolchain").ok();
        let mut command = Command::new("swift");
        if let Some(tmp) = &tmp {
            command.env("TMPDIR", tmp.path());
        }
        let said = command
            .arg("--version")
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
            .unwrap_or_default();
        Self::said(&said)
    }

    /// The toolchain `swift --version` names in `said`: `Swift version 6.2.4 (…)`, Apple's
    /// `Apple Swift version 6.2 (…)`, or a snapshot's `Swift version 6.3-dev (…)`.
    fn said(said: &str) -> Self {
        let version = said
            .split("Swift version ")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .unwrap_or_default()
            .to_owned();
        Toolchain { version }
    }

    /// The compiler's version, for `#if compiler(>=…)`: its numbers, `6.3` of a snapshot's
    /// `6.3-dev`; `None` when the version couldn't be read.
    pub fn compiler_version(&self) -> Option<&str> {
        let end = self
            .version
            .find(|character: char| !character.is_ascii_digit() && character != '.')
            .unwrap_or(self.version.len());
        let numbers = self.version[..end].trim_end_matches('.');
        (!numbers.is_empty()).then_some(numbers)
    }
}

/// The covering tests in the order a card lists them, the same in every run, as the Rust and Java
/// editions list them: the mutant's own tests first, those of a suite or test target named for
/// its type or module and `Tests` or `Test` (`PricingTests.…` for `Pricing.discount`), then by
/// name. Swift Testing lists and runs its tests in an order of its own each time.
pub fn listed(path: &str, module: &str, tests: &mut [String]) {
    let mut named: Vec<&str> = path.split('.').collect();
    named.pop();
    named.push(module);
    let own: Vec<String> = named
        .iter()
        .filter(|name| !name.is_empty())
        .flat_map(|name| [format!("{name}Tests"), format!("{name}Test")])
        .collect();
    let is_own = |test: &str| {
        test.split(['.', '/'])
            .any(|part| own.iter().any(|name| name == part))
    };
    tests.sort_by(|a, b| (!is_own(a), a.as_str()).cmp(&(!is_own(b), b.as_str())));
}

/// What the edition knows of a declaration with mutants in it besides the core's model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declaration {
    /// `function`, `initializer`, `deinitializer` or `accessor`.
    pub kind: String,
    /// Whether it's `@inlinable`.
    pub inlinable: bool,
    /// The bytes of each closure in it that holds a mutant: an error outside every arm is blamed
    /// on the innermost one around it.
    pub closures: Vec<Range<usize>>,
    /// A function's signature, from the site finder: what a test needs to call it. None for an
    /// initializer, an accessor or a deinitializer.
    pub signature: Option<crate::build::sites::Signature>,
    /// Where a test of it goes: a file of the test target that tests its module.
    pub tests: Option<TestPlace>,
}

/// What the edition knows of the package besides the core's model: its mutated targets, and for
/// an Xcode project, the scheme a run uses.
#[derive(Debug, Clone, Default)]
pub struct Package {
    /// The targets whose Swift sources are mutated.
    pub targets: Vec<package::Target>,
    /// Its test targets, whose files the report finds each test in, and where its probes and
    /// suggested tests go. An Xcode project's are its scheme's, each depending on the target it
    /// tests.
    pub tests: Vec<package::Target>,
    /// Every test target's name, whatever its language, which its binary has. Empty for an Xcode
    /// project.
    pub test_names: Vec<String>,
    /// An Xcode project's or workspace's: what's opened, its scheme and platform. None for a
    /// SwiftPM package.
    pub xcode: Option<crate::run::xcode::XcodeRun>,
    /// What decides each target's `#if`s, by the target's name. Empty for an Xcode project, whose
    /// code is read as the platform's.
    pub conditions: BTreeMap<String, conditions::Conditions>,
}

/// The operators the site finder makes, by the ids every edition gives them where Swift has the
/// shape (`ARCHITECTURE.md`'s "The operators").
pub const OPERATORS: &[&str] = &[
    "mutastic/boundary",
    "mutastic/remove-conditional",
    "mutastic/logical-connector",
    "mutastic/comparison",
    "mutastic/other-comparison",
    "mutastic/math",
    "mutastic/other-arithmetic",
    "mutastic/remove-negation",
    "mutastic/bitwise",
    "mutastic/return-value",
    "mutastic/unwrap-try",
    "mutastic/remove-void-call",
    "mutastic/remove-discarded-call",
    "mutastic/remove-assignment",
    "mutastic/remove-field-write",
    "mutastic/boolean-constant",
    "library/swap-string",
    "library/swap-math",
    "library/swap-ends",
    "library/swap-index-of",
    "stream/swap-match",
    "stream/remove-stage",
    "optional/no-default",
    "optional/always-default",
    "swift/remove-guard",
    "swift/try-nil",
    "swift/chain-nil",
];

/// The operators a run uses unless it's told otherwise, as every edition chooses its defaults:
/// the Rust edition's, where Swift has the shape.
pub const DEFAULTS: &[&str] = &[
    "mutastic/boundary",
    "mutastic/remove-conditional",
    "mutastic/logical-connector",
    "mutastic/math",
    "mutastic/return-value",
    "mutastic/remove-void-call",
    "mutastic/remove-discarded-call",
    "mutastic/remove-assignment",
    "library/swap-string",
    "library/swap-math",
    "stream/swap-match",
    "stream/remove-stage",
    "mutastic/unwrap-try",
];

/// `stronger` adds what a test that catches the defaults' mostly catches too, and what is more
/// often noise, as the Rust edition's does: a comparison reversed or moved to its edge's partner,
/// other arithmetic, a write to a property removed, and the swaps of an optional's default.
pub const STRONGER: &[&str] = &[
    "mutastic/other-comparison",
    "mutastic/other-arithmetic",
    "mutastic/remove-field-write",
    "mutastic/comparison",
    "mutastic/remove-negation",
    "optional/always-default",
    "optional/no-default",
    "mutastic/bitwise",
    "library/swap-index-of",
    "library/swap-ends",
    "mutastic/boolean-constant",
];

impl Configuring for Swift {
    const SEPARATOR: &'static str = ".";
    const ROOT: &'static str = "";
    const NO_FILTERS: &'static str =
        "filters come from compiled plugins, which the Swift edition doesn't have";

    fn arid_rule(reason: &str) -> Option<&'static str> {
        match reason {
            "arid: only writes output"
            | "arid: only calls a function that only writes output"
            | "arid: only feeds a function that only writes output" => Some("mutastic:output"),
            "arid: only a failed check's message" => Some("mutastic:messages"),
            "arid: only checks a C call's result" => Some("mutastic:c-results"),
            "arid: only sizes a collection's first allocation" => Some("mutastic:capacity"),
            _ => None,
        }
    }

    fn arid_ids() -> Vec<&'static str> {
        vec![
            "mutastic:output",
            "mutastic:messages",
            "mutastic:capacity",
            "mutastic:c-results",
        ]
    }

    /// `defaults`, `stronger` (the defaults and more), or `extended` and `all`: every operator,
    /// Swift's own (`swift/…`) among them.
    fn set(name: &str) -> Vec<&'static str> {
        match name {
            "defaults" => DEFAULTS.to_vec(),
            "stronger" => DEFAULTS.iter().chain(STRONGER).copied().collect(),
            _ => OPERATORS.to_vec(),
        }
    }

    fn operators() -> Vec<&'static str> {
        OPERATORS.to_vec()
    }

    /// Every name that leaves out `test`, whose names are split by `.` or `/`:
    /// `Target/Suite/test()` under Xcode, `Module.Suite/testX` for XCTest, `Module.test()` for a
    /// Swift Testing function. A name is a run of them from the first (`Target`, `Target/Suite`,
    /// the test), or, when the test is in a suite, from the suite (`Suite`, `Suite/test()`), as the
    /// Java edition takes a class's name with its package or without it.
    fn test_names(test: &str) -> Vec<String> {
        let ends: Vec<usize> = test
            .char_indices()
            .filter(|&(_, c)| c == '.' || c == '/')
            .map(|(at, _)| at)
            .chain([test.len()])
            .collect();
        let mut names: Vec<String> = ends.iter().map(|&end| test[..end].to_string()).collect();
        if ends.len() >= 3 {
            let suite = ends[0] + 1;
            names.extend(ends[1..].iter().map(|&end| test[suite..end].to_string()));
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiler_version_is_read_from_what_swift_says() {
        let version = |said: &str| Toolchain::said(said).compiler_version().map(str::to_owned);
        assert_eq!(
            version(
                "Swift version 6.2.4 (swift-6.2.4-RELEASE)\nTarget: x86_64-unknown-linux-gnu\n"
            ),
            Some("6.2.4".to_owned())
        );
        assert_eq!(
            version("Apple Swift version 6.2 (swiftlang-6.2.0.19.9 clang-1700.3.19.1)\n"),
            Some("6.2".to_owned())
        );
        assert_eq!(
            version("Swift version 6.3-dev (LLVM 1a2b3c, Swift 4d5e6f)\n"),
            Some("6.3".to_owned())
        );
        assert_eq!(version("swift: command not found"), None);
        assert_eq!(version("Swift version dev (LLVM 1a2b3c)"), None);
    }

    #[test]
    fn a_suite_leaves_out_its_tests_with_its_target_or_without() {
        assert_eq!(
            Swift::test_names("App/Suite/test()"),
            [
                "App",
                "App/Suite",
                "App/Suite/test()",
                "Suite",
                "Suite/test()"
            ]
        );
        assert_eq!(
            Swift::test_names("PricingTests.bigOrders()"),
            ["PricingTests", "PricingTests.bigOrders()"]
        );
        assert_eq!(Swift::test_names("Suite/testX"), ["Suite", "Suite/testX"]);
    }

    #[test]
    fn covering_tests_are_listed_own_first_then_by_name() {
        let mut tests: Vec<String> = [
            "ShippingTests.free()",
            "PricingTests.smallOrders()",
            "AcceptanceTests/testCheckout",
            "PricingTests.bigOrders()",
        ]
        .map(str::to_owned)
        .to_vec();
        listed("Pricing.discount", "Pricing", &mut tests);
        assert_eq!(
            tests,
            [
                "PricingTests.bigOrders()",
                "PricingTests.smallOrders()",
                "AcceptanceTests/testCheckout",
                "ShippingTests.free()",
            ]
        );
    }

    #[test]
    fn swift_6_0_and_later_is_new_enough() {
        let swift = |version: &str| Toolchain {
            version: version.to_owned(),
        };
        assert_eq!(swift("6.0").new_enough(), Some(true));
        assert_eq!(swift("6.3.3").new_enough(), Some(true));
        assert_eq!(swift("7").new_enough(), Some(true));
        assert_eq!(swift("5.10.1").new_enough(), Some(false));
        assert_eq!(swift("").new_enough(), None);
    }

    #[test]
    fn every_set_is_made_of_the_site_finders_operators() {
        for set in ["defaults", "stronger", "all"] {
            for operator in Swift::set(set) {
                assert!(OPERATORS.contains(&operator), "{set}: {operator}");
            }
        }
        assert!(Swift::set("defaults").len() < Swift::set("stronger").len());
        assert!(Swift::set("stronger").len() < Swift::set("all").len());
    }

    #[cfg(unix)]
    #[test]
    fn the_site_finder_is_beside_the_binary_a_link_names() {
        let work = std::env::temp_dir().join(format!("mutastic-beside-{}", std::process::id()));
        let installed = work.join("swift-1.5.0");
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::create_dir_all(work.join("bin")).unwrap();
        std::fs::write(installed.join("mutastic-swift"), "").unwrap();
        let link = work.join("bin/mutastic-swift");
        std::os::unix::fs::symlink(installed.join("mutastic-swift"), &link).unwrap();
        let found = beside(&link);
        let real = std::fs::canonicalize(&installed).unwrap();
        std::fs::remove_dir_all(&work).unwrap();
        assert_eq!(found, Some(real.join("synsites")));
    }
}

/// Where a suggested test goes: a test target's file, and its text, for a free name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestPlace {
    /// The test target, `PricingTests`.
    pub module: String,
    /// Its file, from the package's top.
    pub file: PathBuf,
    pub text: String,
}
