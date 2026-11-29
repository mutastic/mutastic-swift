//! The Swift edition's parts, as the core's [`parts`](mutastic_core::parts) traits take them:
//! reading a SwiftPM package, finding its mutants with the site finder, building them all into the
//! copy and settling it, and listing and running the tests of its bundle. Each wraps what this
//! crate already does; the core's model holds what they find.
//!
//! The core's mutant replaces its `site` with its `replacement`. A Swift mutant is written in an
//! arm, so its site is its arm's bytes and its replacement the arm with only its change, and its
//! form is the arm's shape: a statement or a local's value is a `Statement`, a condition an
//! `Expression`, an insert an `Insert`. What a mutant's own change is, for its card, is its
//! `change` and `caret`.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use mutastic_core::edition::{Edition, Extension};
use mutastic_core::failure::{Code, Failure};
use mutastic_core::parts::{self, Building, Built, Outcome, Round, Switches, Test};
use mutastic_core::project::Project;
use mutastic_core::sites::{Change, Crate, File, Form, Function, Mutant};

use crate::build::runtime;
use crate::build::settle::{self, Mutated};
use crate::build::sites::{self, Shape, Site, Span};
use crate::project::{copy, package};
use crate::runner::binary::{self, Launcher, Run};
use crate::runner::{Library, Outcome as TestOutcome, Report, TestId};

/// The Swift edition, as the core names it. `Default`, as the core's `Crate` derives its own over
/// the edition's type.
#[derive(Debug, Clone, Copy, Default)]
pub struct Swift;

impl Edition for Swift {
    const NAME: &'static str = "swift";
    const ISSUES: &'static str = "https://github.com/mutastic/mutastic-swift/issues";
    const TOOLS: &'static [&'static str] = &["mutastic-swift ", "git ", "swift ", "xcrun "];
    const SOURCES: &'static [&'static str] = &["*.swift"];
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

impl Toolchain {
    /// The `swift` on `PATH`'s version: the number after `Swift version`.
    pub fn here() -> Self {
        let said = Command::new("swift")
            .arg("--version")
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
            .unwrap_or_default();
        let version = said
            .split("Swift version ")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .unwrap_or_default()
            .to_owned();
        Toolchain { version }
    }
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
}

/// What the edition knows of the package besides the core's model: its mutated targets.
#[derive(Debug, Clone, Default)]
pub struct Package {
    /// The targets whose Swift sources are mutated.
    pub targets: Vec<package::Target>,
}

/// The parts, with what they need from outside: the site finder, and how tests are started.
#[derive(Debug, Clone)]
pub struct Parts {
    /// The site finder, `synsites`.
    pub synsites: PathBuf,
    /// How the test binary is started here.
    pub launcher: Launcher,
}

/// What a test runs from: the package's test bundle, and the one library a run of it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    /// The `.xctest` bundle.
    pub bundle: PathBuf,
    /// The library whose tests it runs.
    pub library: Library,
    /// Where a run of it keeps its event stream.
    pub scratch: PathBuf,
}

impl parts::ProjectReader<Swift> for Parts {
    fn read(&self, dir: &str) -> Result<Project<Swift>, Failure> {
        let workspace = PathBuf::from(dir);
        if !workspace.join("Package.swift").is_file() {
            return Err(Code::NoProject.with(format!("there's no Package.swift in {dir}.")));
        }
        let targets = package::targets(&workspace)
            .map_err(|error| Code::NoProject.with(format!("{error}.")))?;
        let roots = targets
            .iter()
            .flat_map(|target| target.sources.clone())
            .collect();
        Ok(Project {
            given: dir.to_owned(),
            target: workspace.join(".build"),
            workspace,
            package: String::new(),
            package_dir: PathBuf::new(),
            roots,
            ext: Package { targets },
        })
    }
}

impl parts::SiteFinder<Swift> for Parts {
    fn find(&self, project: &Project<Swift>, operators: &[&str]) -> Crate<Swift> {
        let Ok(output) = Command::new(&self.synsites)
            .args(&project.roots)
            .current_dir(&project.workspace)
            .output()
        else {
            return Crate::default();
        };
        let Ok(files) = sites::read(&String::from_utf8_lossy(&output.stdout)) else {
            return Crate::default();
        };
        let mut found = Crate::default();
        for file in files {
            add_file(&mut found, project, &file, operators);
        }
        found
    }
}

/// The site finder's file, into the core's model: its text, a declaration for each scope with
/// mutants in it, and each mutant `operators` holds, numbered on from those before.
fn add_file(
    found: &mut Crate<Swift>,
    project: &Project<Swift>,
    file: &sites::FileSites,
    operators: &[&str],
) {
    let path = PathBuf::from(&file.file);
    let Ok(text) = std::fs::read_to_string(project.workspace.join(&path)) else {
        return;
    };
    let inactive = usize::try_from(file.inactive).unwrap_or(usize::MAX);
    if inactive > 0 {
        *found.not_built.entry("#if".to_owned()).or_default() += inactive;
    }
    let mut seen: BTreeMap<(String, &str, String, String), usize> = BTreeMap::new();
    for site in &file.sites {
        let Some(operator) = operator_named(&site.operator) else {
            continue;
        };
        if !operators.contains(&operator) {
            continue;
        }
        let function = function_for(found, project, &path, site);
        let occurrence = seen
            .entry((
                site.scope.name.clone(),
                operator,
                site.original.clone(),
                site.replacement.clone(),
            ))
            .or_default();
        *occurrence += 1;
        let place = Place {
            index: found.mutants.len(),
            path: &path,
            text: &text,
            function,
            occurrence: *occurrence,
        };
        let mutant = mutant(operator, site, &place);
        found.mutants.push(mutant);
    }
    found.files.push(File {
        path,
        text,
        unparsed: Vec::new(),
    });
}

/// The index of the declaration `site` is in, added the first time one of its sites is seen, with
/// the site's closure among its own.
fn function_for(
    found: &mut Crate<Swift>,
    project: &Project<Swift>,
    path: &Path,
    site: &Site,
) -> usize {
    let range = site.scope.span.start..site.scope.span.end;
    let index = match found
        .functions
        .iter()
        .position(|function| function.file == path && function.range == range)
    {
        Some(index) => index,
        None => {
            // `Pricing.discount(total:)`: the core writes a function as its name and `()`.
            let declared = site
                .scope
                .name
                .split('(')
                .next()
                .unwrap_or(&site.scope.name);
            let name = declared.rsplit('.').next().unwrap_or(declared);
            found.functions.push(Function {
                ordinal: u32::try_from(found.functions.len() + 1).unwrap_or(u32::MAX),
                name: name.to_owned(),
                path: declared.to_owned(),
                module: module_of(project, path),
                file: path.to_path_buf(),
                range: range.clone(),
                body_open: range.start,
                numbers: Vec::new(),
                public: false,
                ext: Declaration {
                    kind: site.scope.kind.clone(),
                    inlinable: site.scope.inlinable,
                    closures: Vec::new(),
                },
            });
            found.functions.len() - 1
        }
    };
    if let Some(closure) = site.closure {
        let closures = &mut found.functions[index].ext.closures;
        let range = closure.start..closure.end;
        if !closures.contains(&range) {
            closures.push(range);
        }
    }
    index
}

/// The target whose directory holds `path`.
fn module_of(project: &Project<Swift>, path: &Path) -> String {
    project
        .ext
        .targets
        .iter()
        .find(|target| path.starts_with(&target.path))
        .map(|target| target.name.clone())
        .unwrap_or_default()
}

/// Where a site is among what's been found: its index, its file and the file's text, its
/// declaration's index, and which of the declaration's same changes it is, from 1.
struct Place<'a> {
    index: usize,
    path: &'a Path,
    text: &'a str,
    function: usize,
    occurrence: usize,
}

/// A site, as the core's mutant. Its id is made from what it is, never where: its file, its
/// declaration, its operator, its change, and which of the declaration's same changes it is.
fn mutant(operator: &'static str, site: &Site, place: &Place<'_>) -> Mutant {
    let file = crate::run::shown_path(place.path);
    let nth = place.occurrence.to_string();
    let (id, fingerprint) = mutastic_core::id::of(
        Swift::NAME,
        &[
            &file,
            &site.scope.name,
            operator,
            &site.original,
            &site.replacement,
            &nth,
        ],
    );
    let arm = site.arm.start..site.arm.end;
    let (site_range, replacement, form) = match site.shape {
        Shape::Insert => (
            site.change.start..site.change.start,
            site.replacement.clone(),
            Form::Insert {
                text: site.replacement.clone(),
            },
        ),
        shape => (
            arm.clone(),
            arm_copy(place.text, site),
            if shape == Shape::Condition {
                Form::Expression
            } else {
                Form::Statement
            },
        ),
    };
    Mutant {
        ordinal: u32::try_from(place.index + 1).unwrap_or(u32::MAX),
        id,
        fingerprint,
        operator,
        change: change(operator, site),
        file: place.path.to_path_buf(),
        site: site_range,
        caret: site.caret.start..site.caret.end,
        replacement,
        operands: match site.shape {
            Shape::Insert => Vec::new(),
            _ => operands(place.text, site),
        },
        line: site.line,
        column: site.column,
        function: place.function,
        near_unsafe: None,
        form,
        claimed: None,
        skipped: site.arid.clone(),
        twin_keys: Vec::new(),
    }
}

/// The arm's bytes with only the site's change in them.
fn arm_copy(text: &str, site: &Site) -> String {
    let before = text
        .get(site.arm.start..site.change.start)
        .unwrap_or_default();
    let after = text.get(site.change.end..site.arm.end).unwrap_or_default();
    format!("{before}{}{after}", site.replacement)
}

/// What the mutant changes, in the core's words for its card.
///
/// Code is written as the card quotes it, its whitespace collapsed to one space; a condition, as
/// every edition's, in its backticks.
fn change(operator: &str, site: &Site) -> Change {
    let before = plain(&site.original);
    let after = without_runtime(&plain(&site.replacement));
    match operator {
        "mutastic/boundary" => Change::Boundary { before, after },
        "mutastic/comparison" => Change::Compared {
            differs: differs(&before, &after),
            before,
            after,
        },
        "mutastic/other-comparison" if after.starts_with('!') || before.starts_with('!') => {
            Change::Replaced { before, after }
        }
        "mutastic/other-comparison" => Change::Reversed { before, after },
        "mutastic/remove-conditional" => Change::Always {
            condition: format!("`{}`", site.subject.as_deref().map_or(before, plain)),
            truth: after == "true",
        },
        "mutastic/logical-connector" => Change::Connector { before, after },
        "mutastic/math" | "mutastic/other-arithmetic" | "mutastic/bitwise" => {
            Change::Math { before, after }
        }
        "mutastic/return-value" => Change::Returns { value: after },
        "mutastic/remove-void-call"
        | "mutastic/remove-discarded-call"
        | "mutastic/remove-assignment"
        | "mutastic/remove-field-write"
        | "swift/remove-guard" => Change::Removed { statement: before },
        "library/swap-string"
        | "library/swap-math"
        | "library/swap-ends"
        | "library/swap-index-of"
        | "stream/swap-match" => Change::Swapped { before, after },
        _ => Change::Replaced { before, after },
    }
}

/// Where a comparison and the one that agrees with it at its edge differ, as the operator the
/// core writes between the two sides: `<` and `!=` only where the left side is the greater, `>`;
/// `>=` and `==` there too.
fn differs(before: &str, after: &str) -> String {
    match (before, after) {
        ("<", "!=") | (">=", "==") | ("==", ">=") => ">".to_owned(),
        (">", "!=") | ("<=", "==") | ("==", "<=") => "<".to_owned(),
        _ => String::new(),
    }
}

/// The two sides of an operator a mutant changes, as its arm writes them: each from the operator
/// out to the nearest place an expression starts or ends (a bracket it's in, a comma, `=`,
/// `return`, a keyword's or a connector's edge), skipping over a bracket or a string of its own,
/// whitespace collapsed. The core's words for a comparison, a connector or arithmetic quote both.
fn operands(text: &str, site: &Site) -> Vec<String> {
    let (Some(left), Some(right)) = (
        text.get(site.arm.start..site.caret.start),
        text.get(site.caret.end..site.arm.end),
    ) else {
        return Vec::new();
    };
    vec![plain(left_side(left)), plain(right_side(right))]
}

/// Where an operand starts, looking left from its operator.
const LEFT_EDGES: &[&str] = &[
    "(", "[", "{", ",", " = ", "return ", "if ", "while ", "guard ", "&&", "||", "?", ": ",
];

/// Where an operand ends, looking right from its operator.
const RIGHT_EDGES: &[&str] = &[")", "]", "{", "}", ",", "&&", "||", "?", " else", "\n"];

/// The end of `before` that's the operand: back from its end to the first edge outside every
/// bracket and string it closes.
fn left_side(before: &str) -> &str {
    let mut depth = 0u32;
    let mut in_string = false;
    for (at, character) in before.char_indices().rev() {
        if in_string {
            in_string = character != '"';
            continue;
        }
        match character {
            '"' => in_string = true,
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            _ => {
                let end = at + character.len_utf8();
                if depth == 0 && LEFT_EDGES.iter().any(|edge| before[..end].ends_with(edge)) {
                    return &before[end..];
                }
            }
        }
    }
    before
}

/// The start of `after` that's the operand: on from its start to the first edge outside every
/// bracket and string it opens.
fn right_side(after: &str) -> &str {
    let mut depth = 0u32;
    let mut in_string = false;
    for (at, character) in after.char_indices() {
        if in_string {
            in_string = character != '"';
            continue;
        }
        if depth == 0 && RIGHT_EDGES.iter().any(|edge| after[at..].starts_with(edge)) {
            return &after[..at];
        }
        match character {
            '"' => in_string = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    after
}

/// A replacement as the code it stands for: `__mutastic.none(x)` is `nil` typed as `x` is, so a
/// card says `nil ?? .trace`, never the runtime's own call.
fn without_runtime(code: &str) -> String {
    const NONE: &str = "__mutastic.none(";
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(at) = rest.find(NONE) {
        out.push_str(&rest[..at]);
        let inside = &rest[at + NONE.len()..];
        let mut depth = 1u32;
        let close = inside.char_indices().find_map(|(index, character)| {
            match character {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(index)
        });
        let Some(close) = close else {
            out.push_str(&rest[at..]);
            return out;
        };
        out.push_str("nil");
        rest = &inside[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Code as a card quotes it: its whitespace, line breaks too, collapsed to one space.
fn plain(code: &str) -> String {
    code.split_whitespace().collect::<Vec<_>>().join(" ")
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

fn operator_named(id: &str) -> Option<&'static str> {
    OPERATORS.iter().copied().find(|operator| *operator == id)
}

impl parts::Build<Swift> for Parts {
    type Artifact = Artifact;
    type Ext = ();

    fn build(
        &self,
        project: &Project<Swift>,
        found: &Crate<Swift>,
        live: &BTreeSet<usize>,
        progress: &(dyn Fn(Building) + Sync),
    ) -> Result<Built<Artifact>, Failure> {
        let copy = project.copy_dir();
        copy::copy_package(&project.workspace, &copy)
            .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
        for target in &project.ext.targets {
            std::fs::write(copy.join(&target.path).join(runtime::FILE), runtime::SOURCE)
                .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
        }
        let files = mutated(found, live, &copy);
        let started = Instant::now();
        let mut round = 0;
        let settled = settle::settle(&files, || {
            round += 1;
            progress(Building {
                step: "build",
                round,
                units: files.len(),
                last: "",
            });
            build_copy(&copy)
        })
        .map_err(|stalled| Code::CopyBuildFailed.with(format!("{stalled}.")))?;
        let bundle = binary::bundle_in(&copy.join(".build/debug"))
            .map_err(|error| mutastic_core::failure::disk(error.to_string()))?
            .ok_or_else(|| Code::NoTests.with("the build made no test bundle to run."))?;
        Ok(Built {
            artifacts: artifacts(&bundle, &project.mutastic_dir().join("runs")),
            rounds: rounds(&settled, started.elapsed()),
            unviable: settled
                .withdrawn
                .iter()
                .map(|(number, withdrawn)| {
                    let index = usize::try_from(*number).unwrap_or(usize::MAX) - 1;
                    (index, withdrawn.reason())
                })
                .collect(),
            ext: (),
        })
    }
}

/// A round for each build the settle took, with the mutants it withdrew; the whole took is
/// the last's, as the settle doesn't time each.
fn rounds(settled: &settle::Settled, took: Duration) -> Vec<Round> {
    (1..=settled.rounds)
        .map(|round| {
            let withdrawn = settled.withdrawn.values().filter(|w| w.round == round);
            Round {
                phase: "build",
                took: if round == settled.rounds {
                    took
                } else {
                    Duration::ZERO
                },
                withdrawn: withdrawn.clone().count(),
                by_function: withdrawn
                    .filter(|w| w.blamed == settle::Blamed::InItsScope)
                    .count(),
            }
        })
        .collect()
}

/// The bundle, once for each library, each with its own scratch directory.
fn artifacts(bundle: &Path, runs: &Path) -> Vec<Artifact> {
    [Library::SwiftTesting, Library::XCTest]
        .into_iter()
        .map(|library| Artifact {
            bundle: bundle.to_path_buf(),
            library,
            scratch: runs.join(match library {
                Library::SwiftTesting => "swift-testing",
                Library::XCTest => "xctest",
            }),
        })
        .collect()
}

/// Each file with mutants, its live ones as the writer takes them: the core's mutant back to the
/// site the writer writes, numbered by its ordinal.
fn mutated(found: &Crate<Swift>, live: &BTreeSet<usize>, copy: &Path) -> Vec<Mutated> {
    found
        .files
        .iter()
        .map(|file| Mutated {
            path: copy.join(&file.path),
            source: file.text.clone(),
            sites: found
                .mutants
                .iter()
                .enumerate()
                .filter(|(index, mutant)| live.contains(index) && mutant.file == file.path)
                .map(|(_, mutant)| (mutant.ordinal, as_site(found, mutant)))
                .collect(),
        })
        .collect()
}

/// The writer's site for a core mutant: its arm is the mutant's site, its change the whole arm.
fn as_site(found: &Crate<Swift>, mutant: &Mutant) -> Site {
    let function = &found.functions[mutant.function];
    let span = |range: &Range<usize>| Span {
        start: range.start,
        end: range.end,
    };
    let (shape, replacement) = match &mutant.form {
        Form::Insert { text } => (Shape::Insert, text.clone()),
        Form::Expression => (Shape::Condition, mutant.replacement.clone()),
        Form::Statement | Form::Body => (Shape::Statement, mutant.replacement.clone()),
    };
    let closure = function
        .ext
        .closures
        .iter()
        .filter(|closure| closure.start <= mutant.caret.start && mutant.caret.end <= closure.end)
        .min_by_key(|closure| closure.end - closure.start)
        .map(span);
    Site {
        operator: mutant.operator.to_owned(),
        line: mutant.line,
        column: mutant.column,
        change: span(&mutant.site),
        original: String::new(),
        replacement,
        caret: span(&mutant.caret),
        shape,
        arm: span(&mutant.site),
        scope: sites::Scope {
            kind: function.ext.kind.clone(),
            name: function.path.clone(),
            span: span(&function.range),
            inlinable: function.ext.inlinable,
        },
        closure,
        subject: None,
        arid: None,
    }
}

/// `swift build --build-tests` in the copy.
fn build_copy(copy: &Path) -> std::io::Result<settle::Build> {
    let output = Command::new("swift")
        .args(["build", "--build-tests", "--package-path"])
        .arg(copy)
        .output()?;
    Ok(settle::Build {
        passed: output.status.success(),
        output: format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    })
}

impl parts::TestRunner for Parts {
    type Artifact = Artifact;

    fn list(&self, artifacts: &[Artifact], _cwd: &Path) -> Result<Vec<Test>, Failure> {
        let mut tests = Vec::new();
        for (index, artifact) in artifacts.iter().enumerate() {
            let names = binary::list(
                &self.launcher,
                &artifact.bundle,
                artifact.library,
                &artifact.scratch,
            )
            .map_err(|error| Code::NoTests.with(format!("{error}.")))?;
            tests.extend(names.into_iter().map(|name| Test {
                artifact: index,
                display: displayed(&name),
                name,
            }));
        }
        Ok(tests)
    }

    fn run(
        &self,
        artifact: &Artifact,
        _cwd: &Path,
        tests: &[&str],
        switches: Switches,
        timeout: Duration,
    ) -> Outcome {
        let live = match switches {
            Switches::Live(number) => number,
            Switches::Off | Switches::Recording(_) => 0,
        };
        let run = Run {
            tests: tests
                .iter()
                .map(|test| TestId {
                    library: artifact.library,
                    id: (*test).to_owned(),
                })
                .collect(),
            environment: crate::run::environment(live),
            limit: Some(timeout),
            launcher: self.launcher.clone(),
        };
        let started = Instant::now();
        let _ = std::fs::create_dir_all(&artifact.scratch);
        let report = binary::run(&artifact.bundle, &run, &artifact.scratch);
        outcome(report, started.elapsed())
    }
}

/// A test as the run shows it: Swift Testing's whole ID without where it's declared,
/// `PricingTests.bigOrders()` for `PricingTests.bigOrders()/PricingTests.swift:17:2`; XCTest's
/// `Module.Class/test` as it is.
pub fn displayed(name: &str) -> String {
    match name.rsplit_once('/') {
        Some((test, place)) if place.contains(".swift:") => test.to_owned(),
        _ => name.to_owned(),
    }
}

/// What the core's run reads of a run of one library's tests. A run that started none of them
/// isn't passed: the core has no word yet for a run that learned nothing ([`NOTHING_RAN`]).
fn outcome(report: std::io::Result<Report>, took: Duration) -> Outcome {
    let Ok(report) = report else {
        return Outcome {
            failure: Some(NOTHING_RAN.to_owned()),
            took,
            ..Outcome::default()
        };
    };
    if report.timed_out {
        return Outcome {
            timed_out: true,
            took,
            ..Outcome::default()
        };
    }
    if !report.started_any() {
        return Outcome {
            failure: Some(NOTHING_RAN.to_owned()),
            took,
            ..Outcome::default()
        };
    }
    let failures: Vec<String> = report
        .results
        .iter()
        .filter(|result| {
            matches!(
                result.outcome,
                TestOutcome::Failed { .. } | TestOutcome::Unfinished | TestOutcome::Crashed
            )
        })
        .map(|result| result.test.id.clone())
        .collect();
    let crashed = report.crashed();
    let failure = if crashed {
        Some("crash".to_owned())
    } else {
        failures.first().map(|_| "assertion".to_owned())
    };
    Outcome {
        passed: failures.is_empty() && !crashed,
        timed_out: false,
        failures,
        failure,
        took,
        ..Outcome::default()
    }
}

/// How an [`Outcome`] says no test of its library started: never passed, never caught.
pub const NOTHING_RAN: &str = "nothing-ran";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::write::{self, Numbered};

    /// The pricing sample's sites, as the site finder recorded them, and its source.
    fn pricing() -> (Project<Swift>, sites::FileSites) {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let json = std::fs::read_to_string(top.join("helper/Fixtures/pricing-sample.json"))
            .unwrap_or_else(|error| panic!("{error}"));
        let file =
            sites::read_file(&json.replace('\n', " ")).unwrap_or_else(|error| panic!("{error}"));
        let project = Project {
            given: String::new(),
            workspace: top.clone(),
            target: top.join(".build"),
            package: String::new(),
            package_dir: PathBuf::new(),
            roots: Vec::new(),
            ext: Package::default(),
        };
        (project, file)
    }

    #[test]
    fn a_site_through_the_cores_mutant_is_written_as_the_site_itself() {
        let (project, file) = pricing();
        let mut found = Crate::default();
        add_file(&mut found, &project, &file, OPERATORS);
        assert_eq!(found.mutants.len(), file.sites.len());
        let ids: BTreeSet<&str> = found
            .mutants
            .iter()
            .map(|mutant| mutant.id.as_str())
            .collect();
        assert_eq!(ids.len(), found.mutants.len(), "every id is its own");
        let text = &found.files[0].text;
        let direct: Vec<Numbered<'_>> = file
            .sites
            .iter()
            .zip(1..)
            .map(|(site, number)| Numbered { number, site })
            .collect();
        let through_the_core: Vec<Site> = found
            .mutants
            .iter()
            .map(|mutant| as_site(&found, mutant))
            .collect();
        let numbered: Vec<Numbered<'_>> = through_the_core
            .iter()
            .zip(found.mutants.iter())
            .map(|(site, mutant)| Numbered {
                number: mutant.ordinal,
                site,
            })
            .collect();
        let written = |sites: &[Numbered<'_>]| {
            write::write(text, sites)
                .unwrap_or_else(|error| panic!("{error}"))
                .text
        };
        assert_eq!(written(&numbered), written(&direct));
    }

    #[test]
    fn an_id_is_the_same_wherever_the_code_moves() {
        let (project, file) = pricing();
        let mut found = Crate::default();
        add_file(&mut found, &project, &file, OPERATORS);
        let mut moved = file.clone();
        for site in &mut moved.sites {
            site.line += 3;
        }
        let mut again = Crate::default();
        add_file(&mut again, &project, &moved, OPERATORS);
        let ids = |found: &Crate<Swift>| -> Vec<String> {
            found
                .mutants
                .iter()
                .map(|mutant| mutant.id.clone())
                .collect()
        };
        assert_eq!(ids(&found), ids(&again));
    }

    #[test]
    fn an_operators_sides_are_its_expressions_not_its_statements() {
        let (project, file) = pricing();
        let mut found = Crate::default();
        add_file(&mut found, &project, &file, OPERATORS);
        let sides = |operator: &str, replacement: &str| {
            found
                .mutants
                .iter()
                .zip(&file.sites)
                .find(|(mutant, site)| {
                    mutant.operator == operator && site.replacement == replacement
                })
                .map(|(mutant, _)| mutant.operands.clone())
                .unwrap_or_default()
        };
        assert_eq!(sides("mutastic/boundary", ">"), ["total", "100"]);
        assert_eq!(sides("mutastic/math", "*"), ["total", "10"]);
    }

    #[test]
    fn a_swift_testing_test_is_shown_without_where_it_is_declared() {
        assert_eq!(
            displayed("PricingTests.bigOrders()/PricingTests.swift:17:2"),
            "PricingTests.bigOrders()"
        );
        assert_eq!(
            displayed("LibTests.LibTests/testTwice"),
            "LibTests.LibTests/testTwice"
        );
    }

    #[test]
    fn a_side_cut_inside_a_string_is_the_arms_whole_side() {
        let text = r#"x = "\(l)" > "\(r)""#;
        let at = text.find(" > ").unwrap_or_default() + 1;
        let site = Site {
            operator: "mutastic/boundary".to_owned(),
            line: 1,
            column: 1,
            change: Span {
                start: at,
                end: at + 1,
            },
            original: ">".to_owned(),
            replacement: ">=".to_owned(),
            caret: Span {
                start: at,
                end: at + 1,
            },
            shape: Shape::Condition,
            arm: Span {
                start: 4,
                end: text.len(),
            },
            scope: sites::Scope {
                kind: "function".to_owned(),
                name: "f()".to_owned(),
                span: Span {
                    start: 0,
                    end: text.len(),
                },
                inlinable: false,
            },
            closure: None,
            subject: None,
            arid: None,
        };
        assert_eq!(operands(text, &site), [r#""\(l)""#, r#""\(r)""#]);
    }

    #[test]
    fn a_card_says_nil_for_the_runtimes_none() {
        assert_eq!(
            without_runtime("__mutastic.none(handlers.map { $0.level }.min()) ?? .trace"),
            "nil ?? .trace"
        );
        assert_eq!(without_runtime("a + b"), "a + b");
    }
}
