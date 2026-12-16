//! The suggested test for a missed mutant, found as every edition finds one
//! (`mutastic_core::suggest`): the function's probe ([`crate::build::probe`]) calls it on candidate
//! inputs as the code is and with the mutant live, and the first input where the two answer
//! differently is the test's. The candidates are the constants on the mutant's line and either
//! side of each, the whole numbers the tests passed, then a few small ones.
//!
//! A SwiftPM package's probe runs through its test binary; an Xcode project's through
//! `test-without-building`, with `-only-testing` and the probe's variables passed as `TEST_RUNNER_`
//! ones ([`crate::run::xcode_parts::run_probe`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use mutastic_core::engine::Options;
use mutastic_core::parts::Built;
use mutastic_core::project::Project;
use mutastic_core::run::{MutantResult, Suggestion};
use mutastic_core::sites::Crate;
use mutastic_core::status::Status;
use mutastic_core::suggest::{self, Numbers, PROBE, PROBE_OUT, PROBE_TWICE};

use super::parts::{Artifact, Swift, XcodeArtifact};
use super::xcode_parts;
use crate::build::call::Call;
use crate::build::probe;
use crate::runner::binary::{self, Launcher, Run};
use crate::runner::{Library, TestId};

/// How long a probe's run may take: hundreds of calls of one function.
const PROBE_TIME: Duration = Duration::from_secs(5);

/// What a thrown error is called in a suggestion, as a card says what the mutant does.
const THROWS: &str = "throws";

/// Swift's whole numbers, for the core's candidates.
pub struct SwiftNumbers;

impl Numbers for SwiftNumbers {
    /// `100`, `1_000`, `0x7F`, `0o17`, `0b101`: Swift's integer literals, which take no suffix.
    fn literal(text: &str) -> Option<i128> {
        let (negative, digits) = match text.trim().strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.trim()),
        };
        let digits = digits.replace('_', "");
        let value = match digits.get(..2) {
            Some("0x") => i128::from_str_radix(&digits[2..], 16).ok()?,
            Some("0o") => i128::from_str_radix(&digits[2..], 8).ok()?,
            Some("0b") => i128::from_str_radix(&digits[2..], 2).ok()?,
            _ => digits.parse().ok()?,
        };
        Some(if negative { -value } else { value })
    }

    fn fits(value: i128, ty: &str) -> bool {
        let (min, max): (i128, i128) = match ty {
            "Int8" => (i8::MIN.into(), i8::MAX.into()),
            "Int16" => (i16::MIN.into(), i16::MAX.into()),
            "Int32" => (i32::MIN.into(), i32::MAX.into()),
            "Int" | "Int64" => (i64::MIN.into(), i64::MAX.into()),
            "UInt8" => (0, u8::MAX.into()),
            "UInt16" => (0, u16::MAX.into()),
            "UInt32" => (0, u32::MAX.into()),
            "UInt" | "UInt64" => (0, u64::MAX.into()),
            _ => (i128::MIN, i128::MAX),
        };
        (min..=max).contains(&value)
    }
}

/// What finds suggested tests in one run: the probes its build holds, by their function's number,
/// each with what it runs through.
pub struct Suggestions<'a> {
    found: &'a Crate<Swift>,
    throughs: Vec<Through>,
    probes: BTreeMap<u32, Probe>,
    /// Where the probes' candidates and answers go.
    dir: PathBuf,
}

impl<'a> Suggestions<'a> {
    /// `None` when the run doesn't look, or its build has no probe.
    pub fn new<O>(
        swift: &Swift,
        project: &Project<Swift>,
        found: &'a Crate<Swift>,
        built: &Built<Artifact>,
        options: &Options<O>,
    ) -> Option<Suggestions<'a>> {
        if !options.suggestions {
            return None;
        }
        let listed = if project.ext.xcode.is_some() {
            through_xcode(built).into_iter().collect()
        } else {
            through_binary(swift, built)
        };
        let mut throughs = Vec::new();
        let mut probes = BTreeMap::new();
        for (through, names) in listed {
            let numbered = names
                .into_iter()
                .filter_map(|name| Some((ordinal_of(&name)?, name)));
            let at = throughs.len();
            for (ordinal, name) in numbered {
                probes.entry(ordinal).or_insert(Probe { name, through: at });
            }
            throughs.push(through);
        }
        if probes.is_empty() {
            return None;
        }
        let dir = project.mutastic_dir().join("probes");
        std::fs::create_dir_all(&dir).ok()?;
        Some(Suggestions {
            found,
            throughs,
            probes,
            dir,
        })
    }

    /// A test that would catch `result`'s mutant, when it's missed or no test reaches it and its
    /// function has a probe.
    pub fn suggest(&self, result: &MutantResult) -> Option<Suggestion> {
        if !matches!(result.status, Status::Survived | Status::NoCoverage) {
            return None;
        }
        let mutant = &self.found.mutants[result.mutant];
        let function = &self.found.functions[mutant.function];
        let probe = self.probes.get(&function.ordinal)?;
        let call = Call::of(function.ext.signature.as_ref()?)?;
        let types: Vec<&str> = call
            .passed()
            .iter()
            .map(|parameter| parameter.type_name.as_str())
            .collect();
        let text = &self
            .found
            .files
            .iter()
            .find(|file| file.path == mutant.file)?
            .text;
        let line = text.lines().nth(mutant.line.checked_sub(1)?)?;
        let constants = suggest::constants::<SwiftNumbers>(line);
        let candidates = suggest::candidates::<SwiftNumbers>(&types, &constants, &result.inputs);
        suggest::find(
            &self.dir,
            mutant.ordinal,
            &candidates,
            THROWS,
            |input, output, active| self.run(probe, input, output, active),
        )
    }

    /// Runs `probe` on the candidates at `input`, writing its answers to `output`, with mutant
    /// `active` live or none, calling each twice then; whether it ran out of time.
    fn run(&self, probe: &Probe, input: &Path, output: &Path, active: Option<u32>) -> bool {
        let _ = std::fs::remove_file(output);
        let mut environment = super::environment(active.unwrap_or(0));
        environment.push((PROBE.into(), input.as_os_str().to_owned()));
        environment.push((PROBE_OUT.into(), output.as_os_str().to_owned()));
        if active.is_none() {
            environment.push((PROBE_TWICE.into(), "1".into()));
        }
        match &self.throughs[probe.through] {
            Through::Binary {
                bundle,
                scratch,
                directory,
                launcher,
            } => {
                let run = Run {
                    tests: vec![TestId {
                        library: Library::SwiftTesting,
                        id: probe.name.clone(),
                    }],
                    environment,
                    limit: Some(PROBE_TIME),
                    launcher: launcher.clone(),
                    serial: true,
                };
                // A directory each run, as missed mutants are looked at side by side.
                static RUNS: AtomicUsize = AtomicUsize::new(0);
                let scratch =
                    scratch.join(format!("probe-{}", RUNS.fetch_add(1, Ordering::Relaxed)));
                let _ = std::fs::create_dir_all(&scratch);
                let report = binary::run(bundle, &run, directory, &scratch);
                let _ = std::fs::remove_dir_all(&scratch);
                report.is_ok_and(|report| report.timed_out)
            }
            Through::Xcode { artifact, xcode } => {
                xcode_parts::run_probe(artifact, xcode, &probe.name, &environment, PROBE_TIME)
            }
        }
    }
}

/// A probe test, by its name, and what it runs through, by its place in [`Suggestions`]'
/// `throughs`.
struct Probe {
    name: String,
    through: usize,
}

/// What a probe runs through: a SwiftPM package's test binary, or an Xcode project's
/// `.xctestrun`.
enum Through {
    Binary {
        bundle: PathBuf,
        scratch: PathBuf,
        /// Where the tests run: the copy's package directory.
        directory: PathBuf,
        launcher: Launcher,
    },
    Xcode {
        artifact: Artifact,
        xcode: XcodeArtifact,
    },
}

/// A SwiftPM package's Swift Testing binaries, one for each test target with Swift Build, and the
/// tests each lists.
fn through_binary(swift: &Swift, built: &Built<Artifact>) -> Vec<(Through, Vec<String>)> {
    built
        .artifacts
        .iter()
        .filter(|artifact| artifact.library == Library::SwiftTesting)
        .filter_map(|artifact| {
            let names = binary::list(
                &swift.launcher,
                &artifact.bundle,
                artifact.library,
                &artifact.scratch,
            )
            .ok()?
            .into_iter()
            .map(|listed| listed.name)
            .collect();
            let through = Through::Binary {
                bundle: artifact.bundle.clone(),
                scratch: artifact.scratch.clone(),
                directory: artifact.directory.clone(),
                launcher: swift.launcher.clone(),
            };
            Some((through, names))
        })
        .collect()
}

/// An Xcode project's `.xctestrun`, and the probes the run of every test found in it.
fn through_xcode(built: &Built<Artifact>) -> Option<(Through, Vec<String>)> {
    let artifact = built.artifacts.first()?;
    let xcode = artifact.xcode.clone()?;
    let listed = xcode_parts::listed(artifact, &xcode).ok()?;
    let through = Through::Xcode {
        artifact: artifact.clone(),
        xcode,
    };
    Some((through, listed.probes))
}

/// The function number a probe test's name holds: 7 for `PricingTests.__mutasticProbe7()`.
fn ordinal_of(name: &str) -> Option<u32> {
    if !probe::is_probe(name) {
        return None;
    }
    let (_, after) = name.split_once("__mutasticProbe")?;
    after.split('(').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_literals_and_types_are_read_as_swift_has_them() {
        assert_eq!(SwiftNumbers::literal("1_000"), Some(1000));
        assert_eq!(SwiftNumbers::literal("0x7F"), Some(127));
        assert_eq!(SwiftNumbers::literal("0b101"), Some(5));
        assert_eq!(SwiftNumbers::literal("-3"), Some(-3));
        assert_eq!(SwiftNumbers::literal("100.0"), None);
        assert!(SwiftNumbers::fits(255, "UInt8"));
        assert!(!SwiftNumbers::fits(256, "UInt8"));
        assert!(!SwiftNumbers::fits(-1, "UInt"));
        assert_eq!(
            suggest::constants::<SwiftNumbers>("if total >= 1_00 && n < 0x10 {"),
            [100, 16]
        );
    }

    #[test]
    fn a_probes_name_says_its_functions_number() {
        assert_eq!(ordinal_of("PricingTests.__mutasticProbe7()"), Some(7));
        assert_eq!(ordinal_of("PricingTests.bigOrders()"), None);
    }
}
