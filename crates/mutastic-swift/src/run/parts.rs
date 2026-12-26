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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mutastic_core::edition::Edition;
use mutastic_core::failure::{Code, Failure};
use mutastic_core::parts::{self, Building, Built, Outcome, Round, Switches, Test};
use mutastic_core::project::Project;
use mutastic_core::sites::{Change, Crate, File, Form, Function, Mutant};
use mutastic_core::twins;

use crate::build::args;
use crate::build::call::Call;
use crate::build::runtime;
use crate::build::settle::{self, Mutated};
use crate::build::sites::{self, Shape, Site, Span};
use crate::build::{probe, write};
use crate::project::xcode::pbxproj::Platform;
use crate::project::{conditions, copy, manifest, package};
use crate::run::edition::{DEFAULTS, STRONGER};
pub use crate::run::edition::{Declaration, Package, Swift, Toolchain};
use crate::run::squeeze::squeezed;
use crate::run::xcode::BuildSystem;
use crate::runner::binary::{self, Run};
use crate::runner::{Library, Outcome as TestOutcome, Report, TestId};

/// The parts are the edition's own: it holds what they need from outside.
pub type Parts = Swift;

/// What a test runs from: the package's test bundle, and the one library a run of it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    /// The `.xctest` bundle.
    pub bundle: PathBuf,
    /// The library whose tests it runs.
    pub library: Library,
    /// Where a run of it keeps its event stream.
    pub scratch: PathBuf,
    /// Where its tests run: the copy's package directory, never the person's own, so what a test
    /// writes by a relative path lands in the copy, where the core looks for it. The core gives
    /// [`run`](parts::TestRunner::run) the same, or a clean copy of it (decision 79).
    pub directory: PathBuf,
    /// For an Xcode project, where its tests run: `bundle` is then the `.xctestrun`.
    pub xcode: Option<XcodeArtifact>,
}

/// What a run of an Xcode project's tests needs besides its `.xctestrun`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcodeArtifact {
    pub destination: crate::xcode::xcodebuild::Destination,
}

impl parts::ProjectReader<Swift> for Parts {
    /// The project, once the build's arguments are ones the command that builds it takes.
    fn read(&self, dir: &str) -> Result<Project<Swift>, Failure> {
        let project = read_project(dir)?;
        let tool = if project.ext.xcode.is_some() {
            args::Tool::Xcodebuild
        } else {
            args::Tool::SwiftBuild
        };
        args::check_for(tool)?;
        Ok(project)
    }
}

/// A SwiftPM package, or the Xcode project beside or instead of it, as the run uses. Its workspace
/// is kept by its whole path, as the other editions keep theirs: SARIF's `%SRCROOT%` is it, or the
/// repository it's in, and a reader resolves each result's file against that, so `.` would send it
/// to `/./Sources/…`.
fn read_project(dir: &str) -> Result<Project<Swift>, Failure> {
    let workspace = std::path::absolute(dir).unwrap_or_else(|_| PathBuf::from(dir));
    let none = || {
        Code::NoProject.with(format!(
            "there's no Package.swift, .xcodeproj or .xcworkspace in {dir}."
        ))
    };
    let has_package = workspace.join("Package.swift").is_file();
    let has_xcode = crate::project::xcode::open(&workspace).is_some();
    match crate::run::xcode::build_system() {
        Some(BuildSystem::Xcode) => {
            return crate::run::xcode::read(dir, &workspace).unwrap_or_else(|| Err(none()));
        }
        Some(BuildSystem::SwiftPm) if !has_package => return Err(none()),
        None if !has_package => {
            return crate::run::xcode::read(dir, &workspace).unwrap_or_else(|| Err(none()));
        }
        _ => {}
    }
    let described =
        package::read(&workspace).map_err(|error| Code::NoProject.with(format!("{error}.")))?;
    if let Some(chosen) = beside_xcode(dir, &workspace, &described, has_xcode) {
        return chosen;
    }
    let package::Described {
        name,
        targets,
        test_targets,
        test_names,
        ..
    } = described;
    let build = conditions::Build {
        platform: std::env::consts::OS,
        compiler: Toolchain::here().major_and_minor().unwrap_or_default(),
        words: args::words(),
    };
    let conditions = conditions::read(&workspace, build)
        .map_err(|error| Code::NoProject.with(format!("{error}.")));
    let roots = targets
        .iter()
        .flat_map(|target| target.sources.clone())
        .collect();
    conditions.map(|conditions| Project {
        given: dir.to_owned(),
        target: workspace.join(".build"),
        workspace,
        package: name,
        package_dir: PathBuf::new(),
        roots,
        ext: Package {
            targets,
            tests: test_targets,
            test_names,
            xcode: None,
            conditions,
        },
    })
}

impl parts::SiteFinder<Swift> for Parts {
    fn find(&self, project: &Project<Swift>, operators: &[&str]) -> Result<Crate<Swift>, Failure> {
        // A package whose targets are all C's, or that has only tests, has no file to read.
        if (project.ext.targets.iter()).all(|target| target.sources.is_empty()) {
            return Ok(Crate::default());
        }
        let xcode = project.ext.xcode.as_ref();
        let mut command = self.finder(xcode.map_or(Platform::MacOs, |xcode| xcode.platform));
        let printed = crate::scratch::Scratch::new("conditions").ok();
        let printed = printed.as_ref().map(|printed| printed.path());
        for target in &project.ext.targets {
            let conditions = project.ext.conditions.get(&target.name);
            command
                .arg("--target")
                .args(
                    conditions
                        .map(|conditions| conditions.for_the_finder(printed))
                        .unwrap_or_default(),
                )
                .args(&target.sources);
        }
        let files = self.found(command.current_dir(&project.workspace))?;
        let mut found = Crate::default();
        for file in files {
            add_file(&mut found, project, &file, operators);
        }
        twins::mark(&mut found.mutants, DEFAULTS, STRONGER);
        Ok(found)
    }
}

impl Parts {
    /// What the site finder, run as `command`, found in each file. When it doesn't start, stops
    /// with an error or prints what can't be read, that's a failure: no files would say the code
    /// has nothing to test.
    fn found(&self, command: &mut Command) -> Result<Vec<sites::FileSites>, Failure> {
        let failed = |why: String| {
            Code::Other.with(format!(
                "couldn't look for mutants: {why}. Run it again. If it says this again, \
                 report it: https://github.com/mutastic/mutastic-swift/issues"
            ))
        };
        let output = command.output().map_err(|error| {
            let finder = self.synsites.display();
            failed(format!("the site finder, {finder}, didn't start ({error})"))
        })?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            let said = said.trim();
            let said = if said.is_empty() {
                output.status.to_string()
            } else {
                format!("{}: {said}", output.status)
            };
            return Err(failed(format!("the site finder stopped ({said})")));
        }
        sites::read(&String::from_utf8_lossy(&output.stdout))
            .map_err(|error| failed(error.to_string()))
    }

    /// The site finder, told what's the same for every target on `platform`: the compiler that
    /// builds the project, which decides `#if compiler(>=…)`, not the one that built the finder,
    /// and the SDK, if there's one.
    fn finder(&self, platform: Platform) -> Command {
        let toolchain = Toolchain::here();
        let version = toolchain.compiler_version().map(PathBuf::from);
        let sdk = conditions::sdk(platform);
        let mut command = Command::new(&self.synsites);
        command.args(
            [("--compiler-version", version), ("--sdk", sdk)]
                .into_iter()
                .filter_map(|(option, value)| Some([PathBuf::from(option), value?]))
                .flatten(),
        );
        command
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
        // Overloads that differ only in a type have one name: the site's is the first whose body
        // opens after its scope starts.
        let scope = &site.scope;
        let signature = file.functions.iter().find(|signature| {
            signature.name == scope.name && (scope.span.start..).contains(&signature.body_open)
        });
        let signature = signature.map(|signature| on_the_targets_actor(project, &path, signature));
        let function = function_for(found, project, &path, site, signature.as_ref());
        let occurrence = seen
            .entry((
                site.scope.name.clone(),
                operator,
                squeezed(&site.original),
                squeezed(&site.replacement),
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

/// `signature`, of a function in `path`, on the main actor when it doesn't say and its target puts
/// what doesn't there. An actor's own functions are on it.
fn on_the_targets_actor(
    project: &Project<Swift>,
    path: &Path,
    signature: &sites::Signature,
) -> sites::Signature {
    let mut signature = signature.clone();
    let in_an_actor = signature
        .owner
        .as_ref()
        .is_some_and(|owner| owner.kind == "actor");
    let conditions = project.ext.conditions.get(&module_of(project, path));
    if signature.isolation == sites::Isolation::Unsaid
        && !in_an_actor
        && conditions.is_some_and(|conditions| conditions.on_main_actor)
    {
        signature.isolation = sites::Isolation::MainActor;
    }
    signature
}

/// The index of the declaration `site` is in, added the first time one of its sites is seen, with
/// the site's closure among its own. A function's `signature` says where its body opens, its
/// whole-number parameters, and whether code outside its module can call it.
fn function_for(
    found: &mut Crate<Swift>,
    project: &Project<Swift>,
    path: &Path,
    site: &Site,
    signature: Option<&sites::Signature>,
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
                body_open: signature.map_or(range.start, |signature| signature.body_open),
                numbers: signature.map(sites::Signature::numbers).unwrap_or_default(),
                public: signature.is_some_and(|signature| signature.is_public),
                ext: Declaration {
                    kind: site.scope.kind.clone(),
                    inlinable: site.scope.inlinable,
                    closures: Vec::new(),
                    signature: signature.cloned(),
                    tests: test_place(project, path),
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
/// Where a test of the code in `path` goes: the first file of the first test target that tests
/// its module, by name, as the test target's files are ordered.
fn test_place(project: &Project<Swift>, path: &Path) -> Option<crate::run::edition::TestPlace> {
    let module = module_of(project, path);
    let target = project
        .ext
        .tests
        .iter()
        .find(|target| target.depends_on.contains(&module))?;
    let file = target.sources.iter().min()?.clone();
    let text = std::fs::read_to_string(project.workspace.join(&file)).unwrap_or_default();
    Some(crate::run::edition::TestPlace {
        module: target.name.clone(),
        file,
        text,
    })
}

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
/// declaration, its operator, its change as [`squeezed`] reads it, and which of the declaration's
/// same changes it is.
fn mutant(operator: &'static str, site: &Site, place: &Place<'_>) -> Mutant {
    let file = crate::run::shown_path(place.path);
    let nth = place.occurrence.to_string();
    let (id, fingerprint) = mutastic_core::id::of(
        Swift::NAME,
        &[
            &file,
            &site.scope.name,
            operator,
            &squeezed(&site.original),
            &squeezed(&site.replacement),
            &nth,
        ],
    );
    let arm = site.arm.start..site.arm.end;
    let (site_range, replacement, form) = match site.shape {
        // An insert holds its own switch, which the form writes; the mutant's replacement, which
        // its card, its report and its event show, is what that is while it's live.
        Shape::Insert => (
            site.change.start..site.change.start,
            site.replacement.replace(INSERTED_OFF, "false"),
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
    let mut mutant = Mutant {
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
        skipped: site.arid.clone().or_else(|| site.equivalent.clone()),
        twin_keys: Vec::new(),
    };
    mutant.claimed = claimed(place.text, site, &mutant);
    // Two operators that make the same arm are twins: a returned comparison made `true` by
    // mutastic/return-value and by mutastic/remove-conditional.
    mutant.twin_keys = vec![twins::code_key(&mutant)];
    mutant
}

/// An insert's switch, as the site finder writes it: `false` while the mutant is live.
const INSERTED_OFF: &str = "!__mutastic.on({n})";

/// The site's own change, when the core's claim, read from the change's words, isn't the edit the
/// arm makes: a returned value claimed for its whole `return` statement, or an operator written
/// as its whole expression claimed for the operator alone. The card's `+` line and the report's
/// replacement are the claim, so they show the code the mutant runs.
fn claimed(text: &str, site: &Site, mutant: &Mutant) -> Option<(Range<usize>, String)> {
    if site.shape == Shape::Insert {
        return None;
    }
    let change = site.change.start..site.change.end;
    let (range, with) = mutant.claim();
    let from = range.start.min(change.start);
    let to = range.end.max(change.end);
    let edited = |range: &Range<usize>, with: &str| -> Option<String> {
        Some(format!(
            "{}{with}{}",
            text.get(from..range.start)?,
            text.get(range.end..to)?
        ))
    };
    let arms = edited(&change, &site.replacement);
    (edited(&range, &with) != arms && arms.is_some()).then(|| (change, site.replacement.clone()))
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
    // A condition made always true or false changes no operator: its operands are its
    // comparison's sides, `total` and `30`, as the core reads a condition's edge from them.
    if site.operator == "mutastic/remove-conditional"
        && let Some(sides) = comparison_sides(&site.original)
    {
        return sides;
    }
    let (Some(left), Some(right)) = (
        text.get(site.arm.start..site.caret.start),
        text.get(site.caret.end..site.arm.end),
    ) else {
        return Vec::new();
    };
    vec![plain(left_side(left)), plain(right_side(right))]
}

/// The two sides of `condition` when it's one comparison, `total >= 30`: none for a condition
/// joined by `&&` or `||`, or with no comparison of its own.
fn comparison_sides(condition: &str) -> Option<Vec<String>> {
    if condition.contains("&&") || condition.contains("||") {
        return None;
    }
    let (left, right) = [" >= ", " <= ", " == ", " != ", " > ", " < "]
        .iter()
        .find_map(|operator| condition.split_once(operator))?;
    (!left.trim().is_empty() && !right.trim().is_empty())
        .then(|| vec![plain(left.trim()), plain(right.trim())])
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

pub use crate::run::edition::OPERATORS;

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
        let none = BTreeSet::new();
        let writes = Writes {
            live,
            recorders: &none,
        };
        self.build_recording(project, found, writes, progress)
    }
}

/// What a build writes into the code: the `live` mutants, and a recorder of the whole-number
/// inputs of each function in `recorders`, as the core's coverage pass asks.
#[derive(Clone, Copy)]
pub struct Writes<'a> {
    pub live: &'a BTreeSet<usize>,
    pub recorders: &'a BTreeSet<usize>,
}

impl Parts {
    /// The build of what `writes` says: its live mutants, and its recorders.
    pub(crate) fn build_recording(
        &self,
        project: &Project<Swift>,
        found: &Crate<Swift>,
        writes: Writes<'_>,
        progress: &(dyn Fn(Building) + Sync),
    ) -> Result<Built<Artifact>, Failure> {
        if let Some(xcode) = &project.ext.xcode {
            return crate::run::xcode_parts::build(project, found, writes, progress, xcode);
        }
        let copy = project.copy_dir();
        copy::forget_a_moved_build(&copy)
            .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
        copy::copy_package_keeping(&project.workspace, &copy, &[runtime::FILE, probe::FILE])
            .and_then(|_| manifest::keep_local_packages(&project.workspace, &copy))
            .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
        for target in &project.ext.targets {
            copy::write(
                &copy,
                &copy.join(&target.path).join(runtime::FILE),
                &runtime::source(found.mutants.len()),
            )
            .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
        }
        let files = mutated(found, writes, &copy);
        let probes = own_each(&copy, &files)
            .and_then(|()| write_probes(project, found, &copy))
            .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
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
            probe::build(&probes, || build_copy(&copy, &project.workspace))
        })
        .map_err(|stalled| stalled_build(project, &stalled))?;
        let bundles = binary::bundles_in(&copy.join(".build/debug"), &project.ext.test_names)
            .map_err(|error| mutastic_core::failure::disk(error.to_string()))?;
        if bundles.is_empty() {
            return Err(no_bundle(project));
        }
        Ok(Built {
            artifacts: artifacts(
                &bundles,
                &project.mutastic_dir().join("runs"),
                &copy.join(&project.package_dir),
            ),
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

/// The Xcode project's build, when a package beside one is the project's own and not where its
/// tests run: one with no tests (Kingfisher's), or for iOS and not macOS, which `swift build`
/// can't build here (clean-architecture-swiftui's). With tests in both, a run says which to use.
/// None when the package's build is the one, or a run was told which.
#[cfg(target_os = "macos")]
fn beside_xcode(
    dir: &str,
    workspace: &Path,
    described: &package::Described,
    has_xcode: bool,
) -> Option<Result<Project<Swift>, Failure>> {
    if !has_xcode
        || crate::run::xcode::build_system().is_some()
        || !crate::run::xcode::has_tests(workspace)
    {
        return None;
    }
    if described.tests == 0 || described.ios_only() {
        return crate::run::xcode::read(dir, workspace);
    }
    Some(Err(crate::run::xcode::both(dir, workspace)))
}

/// None: off a Mac there's no Xcode to build with.
#[cfg(not(target_os = "macos"))]
fn beside_xcode(
    _dir: &str,
    _workspace: &Path,
    _described: &package::Described,
    _has_xcode: bool,
) -> Option<Result<Project<Swift>, Failure>> {
    None
}

/// Frameworks only Apple's platforms have, which `swift build` can't find on Linux, nor for macOS
/// when they're iOS's.
const APPLE_ONLY: &[&str] = &[
    "UIKit",
    "AppKit",
    "Cocoa",
    "WatchKit",
    "SwiftUI",
    "Combine",
    "SwiftData",
    "CoreData",
    "MapKit",
    "StoreKit",
    "WidgetKit",
    "ActivityKit",
    "CoreLocation",
    "AVFoundation",
];

/// Why the build didn't settle: a framework the platform doesn't have, said as that, with the
/// Xcode project to build it with when there's one; else what the settle said.
fn stalled_build(project: &Project<Swift>, stalled: &settle::Stalled) -> Failure {
    let said = stalled.to_string();
    #[cfg(target_os = "linux")]
    if let Some(message) = apple_only_binary(&said, framework(project)) {
        return crate::run::xcode::Refusal::AppleOnly.with(message);
    }
    let missing = said
        .split("no such module '")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .filter(|module| APPLE_ONLY.contains(module));
    let Some(module) = missing else {
        return Code::CopyBuildFailed.with(format!("{stalled}."));
    };
    let platform = if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "macOS"
    };
    let xcode = crate::project::xcode::open(&project.workspace).map(|_| {
        format!(
            ": its Xcode project builds it for its platform\n  mutastic run {} --build-system=xcode",
            tastic_output::untrusted::shell_word(&project.given)
        )
    });
    crate::run::xcode::Refusal::AppleOnly.with(format!(
        "the package imports {module}, which swift build for {platform} doesn't have{}",
        xcode.unwrap_or_else(|| ".".to_owned())
    ))
}

/// The first `.xcframework` a target of `project` uses.
#[cfg(any(test, target_os = "linux"))]
fn framework(project: &Project<Swift>) -> Option<&str> {
    let conditions = project.ext.conditions.values();
    let mut frameworks = conditions.flat_map(|target| &target.frameworks);
    frameworks.next().map(String::as_str)
}

/// Why a build that `said` this can't work on Linux, when it's for a binary only Apple's platforms
/// have: an `.xcframework` the build found no library in, as Swift 6.4 says, or else `framework`,
/// one the package uses, as an older Swift says only that a type of it is missing.
#[cfg(any(test, target_os = "linux"))]
fn apple_only_binary(said: &str, framework: Option<&str>) -> Option<String> {
    let named = said
        .split_once("no library for this platform was found in '")
        .and_then(|(_, rest)| rest.split('\'').next())
        .and_then(|path| Path::new(path).file_stem()?.to_str())
        .or(framework)?;
    Some(format!(
        "the package uses {named}, an .xcframework, which holds a library for Apple's platforms \
         and none for Linux."
    ))
}

/// The build made no test bundle: the package has no test target, so there's nothing to judge a
/// mutant by, and an Xcode project beside it, when there's one, may have the tests.
fn no_bundle(project: &Project<Swift>) -> Failure {
    let beside = crate::project::xcode::open(&project.workspace).map(|opened| {
        format!(
            ". Its Xcode project, {}, may have them:\n  mutastic run {} --build-system=xcode",
            opened
                .file_name()
                .map_or(String::new(), |name| name.to_string_lossy().into_owned()),
            tastic_output::untrusted::shell_word(&project.given)
        )
    });
    Code::NoTests.with(format!(
        "the SwiftPM package in {} has no test target, so its build made no tests to run a \
         mutant against{}",
        project.given,
        beside.unwrap_or_default()
    ))
}

/// A round for each build the settle took, with the mutants it withdrew; the whole took is
/// the last's, as the settle doesn't time each.
pub(crate) fn rounds(settled: &settle::Settled, took: Duration) -> Vec<Round> {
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

/// Each bundle, once for each library, each with its own scratch directory: `runs/xctest` for the
/// one bundle, `runs/<bundle>/xctest` for each of several. Their tests run in `directory`.
fn artifacts(bundles: &[PathBuf], runs: &Path, directory: &Path) -> Vec<Artifact> {
    let mut all = Vec::new();
    for bundle in bundles {
        let named = bundle.file_name().filter(|_| bundles.len() > 1);
        let runs = named.map_or_else(|| runs.to_path_buf(), |name| runs.join(name));
        all.extend(
            [Library::SwiftTesting, Library::XCTest]
                .into_iter()
                .map(|library| Artifact {
                    bundle: bundle.clone(),
                    library,
                    scratch: runs.join(match library {
                        Library::SwiftTesting => "swift-testing",
                        Library::XCTest => "xctest",
                    }),
                    directory: directory.to_path_buf(),
                    xcode: None,
                }),
        );
    }
    all
}

/// Each file with mutants, its live ones as the writer takes them: the core's mutant back to the
/// site the writer writes, numbered by its ordinal.
pub(crate) fn mutated(found: &Crate<Swift>, writes: Writes<'_>, copy: &Path) -> Vec<Mutated> {
    let Writes { live, recorders } = writes;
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
            recorders: recorders
                .iter()
                .filter_map(|&index| found.functions.get(index))
                .filter(|function| function.file == file.path)
                .filter_map(recorder)
                .collect(),
        })
        .collect()
}

/// Makes each of `files` the copy's own, before the build writes mutants into it: a source that's a
/// link would take them to the project's own file.
pub(crate) fn own_each(copy: &Path, files: &[Mutated]) -> std::io::Result<()> {
    files
        .iter()
        .try_for_each(|file| copy::own(copy, &file.path))
}

/// The probe files written into the copy's test targets, one each: in each, a probe for every
/// function a suggested test can call in the modules the target tests.
fn write_probes(
    project: &Project<Swift>,
    found: &Crate<Swift>,
    copy: &Path,
) -> std::io::Result<Vec<probe::Probed>> {
    let mut written = Vec::new();
    for probes in probes(project, found) {
        let from_top = probes.target.path.join(probe::FILE);
        let path = copy.join(&from_top);
        copy::write(copy, &path, &probe::source(&probes.modules, &probes.calls))?;
        written.push(probe::Probed {
            path,
            original: None,
            shown: super::shown_path(&from_top),
        });
    }
    Ok(written)
}

/// A test target's probes: the mutated targets it tests, by name, and a call of each function of
/// theirs a suggested test can call, by the function's number.
pub(crate) struct Probes<'a> {
    pub target: &'a package::Target,
    pub modules: Vec<String>,
    pub calls: Vec<(u32, Call)>,
}

/// The probes each test target holds, for those that hold any. A function is probed once, by the
/// first test target that tests its module.
pub(crate) fn probes<'a>(project: &'a Project<Swift>, found: &Crate<Swift>) -> Vec<Probes<'a>> {
    let mut all = Vec::new();
    let mut probed = BTreeSet::new();
    for target in &project.ext.tests {
        let modules: Vec<String> = target
            .depends_on
            .iter()
            .filter(|module| {
                project
                    .ext
                    .targets
                    .iter()
                    .any(|mutated| &mutated.name == *module)
            })
            .cloned()
            .collect();
        let calls: Vec<(u32, Call)> = found
            .functions
            .iter()
            .filter(|function| modules.contains(&function.module))
            .filter(|function| probed.insert(function.ordinal))
            .filter_map(|function| {
                let call = Call::of(function.ext.signature.as_ref()?)?;
                call.probed().then_some((function.ordinal, call))
            })
            .collect();
        if !calls.is_empty() {
            all.push(Probes {
                target,
                modules,
                calls,
            });
        }
    }
    all
}

/// What records `function`'s whole-number arguments at its body's start, `__mutastic.seen(3,
/// __mutastic.mix(3, total)) { $0.put("total", total) }; `, adding no line break; none for a
/// function that takes none. The arguments are hashed as numbers, and a call's line is written
/// only the first time, by the runtime's `put`, which writes any integer type as its digits for
/// the core to read: recording a call allocates nothing.
fn recorder(function: &Function<Swift>) -> Option<write::Recorder> {
    if function.numbers.is_empty() {
        return None;
    }
    let ordinal = function.ordinal;
    let hash = function
        .numbers
        .iter()
        .fold(ordinal.to_string(), |hash, (name, _)| {
            format!("__mutastic.mix({hash}, {name})")
        });
    let values: Vec<String> = function
        .numbers
        .iter()
        .map(|(name, _)| {
            // A name written in backticks, `default`, is recorded without them.
            format!("$0.put(\"{}\", {name})", name.trim_matches('`'))
        })
        .collect();
    let record = format!(
        "__mutastic.seen({ordinal}, {hash}) {{ {} }}; ",
        values.join("; ")
    );
    // A body that is one expression returns it without a `return`: a statement before it would
    // leave the body none, so the recorder goes before the expression, and returns it.
    let implicit = function
        .ext
        .signature
        .as_ref()
        .and_then(|signature| signature.returns_at);
    Some(match implicit {
        Some(at) => write::Recorder {
            at,
            text: format!("{record}return "),
        },
        None => write::Recorder {
            at: function.body_open,
            text: record,
        },
    })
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
        equivalent: None,
    }
}

/// `swift build --build-tests` of `copy`, returned only once the second it ended in is over (see
/// [`into_the_next_second`]), so whatever is written in the copy after it is built by the next.
pub fn build_copy(copy: &Path, package: &Path) -> std::io::Result<settle::Build> {
    let tmp = package::ToolsTmp::of(package)?;
    into_the_next_second(|| {
        settle::Build::by(|saying| {
            Command::new("swift")
                .env("TMPDIR", tmp.path())
                .args(["build", "--build-tests", "--package-path"])
                .arg(copy)
                .args(crate::build::args::words())
                .args(saying.option())
                .output()
        })
    })
}

/// Does `work`, then sleeps into the next whole second, and a little past it. swift-driver takes a
/// source written in the same second its last build ended in for one it has already compiled, and
/// keeps the old object: a mutated file written straight after a build, as the next settle round
/// or the next run writes it, was built without its arms, and its tests reached no mutant
/// (mutastic-swift#146). The margin covers the coarse clock a file's time is taken from, which can
/// lag the wall clock by a tick.
fn into_the_next_second<T>(work: impl FnOnce() -> T) -> T {
    let done = work();
    if let Ok(since) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        std::thread::sleep(until_past_the_second(since));
    }
    done
}

/// How long from `since`, a time since the epoch, until 20 ms into its next whole second.
fn until_past_the_second(since: Duration) -> Duration {
    const MARGIN: Duration = Duration::from_millis(20);
    Duration::from_secs(1) - Duration::from_nanos(u64::from(since.subsec_nanos())) + MARGIN
}

impl parts::TestRunner for Parts {
    type Artifact = Artifact;

    fn list(&self, artifacts: &[Artifact], _cwd: &Path) -> Result<Vec<Test>, Failure> {
        if let Some((artifact, xcode)) = artifacts
            .first()
            .and_then(|artifact| Some((artifact, artifact.xcode.as_ref()?)))
        {
            return crate::run::xcode_parts::list(artifact, xcode);
        }
        let mut tests = Vec::new();
        for (index, artifact) in artifacts.iter().enumerate() {
            let names = binary::list(
                &self.launcher,
                &artifact.bundle,
                artifact.library,
                &artifact.scratch,
            )
            .map_err(|error| Code::NoTests.with(format!("{error}.")))?;
            // A probe is mutastic's, not the project's: never run, counted or shown as a test.
            tests.extend(
                names
                    .into_iter()
                    .filter(|listed| !probe::is_probe(&listed.name))
                    .map(|listed| Test {
                        artifact: index,
                        display: displayed(&listed.display),
                        name: listed.name,
                        display_name: listed.display_name,
                    }),
            );
        }
        Ok(tests)
    }

    fn run(
        &self,
        artifact: &Artifact,
        cwd: &Path,
        tests: &[&str],
        switches: Switches,
        timeout: Duration,
    ) -> Outcome {
        if let Some(xcode) = &artifact.xcode {
            // Not given `cwd`: Xcode runs tests in a directory of its own whatever xcodebuild's
            // is, an app's container or /private/tmp, so a clean copy (decision 79) can't help.
            return crate::run::xcode_parts::run(artifact, xcode, tests, switches, timeout);
        }
        let live = match switches {
            Switches::Live(number) => number,
            Switches::Off | Switches::Recording(_) => 0,
        };
        let mut environment = crate::run::environment(live);
        if let Switches::Recording(file) = switches {
            environment.push(("MUTASTIC_RECORD".into(), file.as_os_str().to_owned()));
        }
        // The core's words for how to run, not tests' names: a test's name never starts `--`.
        let serial = tests.contains(&ONE_AT_A_TIME);
        let run = Run {
            tests: tests
                .iter()
                .filter(|test| !test.starts_with("--"))
                .map(|test| TestId {
                    library: artifact.library,
                    id: (*test).to_owned(),
                })
                .collect(),
            environment,
            limit: Some(timeout),
            launcher: self.launcher.clone(),
            serial,
        };
        // A directory each run, as workers run the tests side by side, each with its own stream.
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let scratch = artifact
            .scratch
            .join(RUNS.fetch_add(1, Ordering::Relaxed).to_string());
        let _ = std::fs::create_dir_all(&scratch);
        let started = Instant::now();
        let ran = outcome(
            binary::run(&artifact.bundle, &run, cwd, &scratch),
            started.elapsed(),
        );
        let _ = std::fs::remove_dir_all(&scratch);
        ran
    }
}

/// What the core gives a run, in place of a test's name, for its tests to run one at a time.
pub const ONE_AT_A_TIME: &str = "--one-at-a-time";

/// What the core gives a run, in place of a test's name, for its output to be shown as it comes.
pub const UNCAPTURED: &str = "--uncaptured";

/// A test as the run shows it: Swift Testing's whole ID without where it's declared,
/// `PricingTests.bigOrders()` for `PricingTests.bigOrders()/PricingTests.swift:17:2`; XCTest's
/// `Module.Class/test` as it is.
pub fn displayed(name: &str) -> String {
    match name.rsplit_once('/') {
        Some((test, place)) if place.contains(".swift:") => test.to_owned(),
        _ => name.to_owned(),
    }
}

/// What the core's run reads of a run of one library's tests: how many it started, as its library
/// said, and how they went. A run that couldn't start, or started none, says so in `started`, and
/// the run judges it against the baseline (`Outcome::none_started`).
pub(crate) fn outcome(report: std::io::Result<Report>, took: Duration) -> Outcome {
    let Ok(report) = report else {
        return Outcome {
            took,
            ..Outcome::default()
        };
    };
    let skipped = report
        .results
        .iter()
        .filter(|result| matches!(result.outcome, TestOutcome::Skipped { .. }))
        .count();
    let started = report.results.len() - skipped;
    if report.timed_out {
        return Outcome {
            timed_out: true,
            took,
            started,
            skipped,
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
    let crashed = report.crashed() && started > 0;
    let stdout = crate::runner::origin::said(&report);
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
        started,
        skipped,
        signal: report.signal,
        stdout,
        ..Outcome::default()
    }
}

/// The pricing sample as a run has it, for the tests of what a build writes.
#[cfg(test)]
pub(crate) mod sample {
    use super::*;
    use crate::scratch::Scratch;

    /// A copy of the package, read, and its mutants, as the site finder recorded them.
    pub(crate) fn pricing() -> (Scratch, Project<Swift>, Crate<Swift>) {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let held = Scratch::new("pricing").unwrap_or_else(|error| panic!("{error}"));
        let workspace = held.path().join("pricing");
        copy::copy_package(&top.join("samples/pricing"), &workspace)
            .unwrap_or_else(|error| panic!("{error}"));
        let json = std::fs::read_to_string(top.join("helper/Fixtures/pricing-sample.json"))
            .unwrap_or_else(|error| panic!("{error}"));
        let json = json
            .replace("samples/pricing/", "")
            .replace("samples\\/pricing\\/", "");
        let file =
            sites::read_file(&json.replace('\n', " ")).unwrap_or_else(|error| panic!("{error}"));
        let target = |name: &str, path: &str, source: &str, depends_on: &[&str]| package::Target {
            name: name.to_owned(),
            path: PathBuf::from(path),
            sources: vec![PathBuf::from(path).join(source)],
            depends_on: depends_on.iter().map(|name| (*name).to_owned()).collect(),
        };
        let project = Project {
            given: "pricing".to_owned(),
            target: workspace.join(".build"),
            workspace,
            package: "pricing".to_owned(),
            package_dir: PathBuf::new(),
            roots: Vec::new(),
            ext: Package {
                targets: vec![target("Pricing", "Sources/Pricing", "Pricing.swift", &[])],
                tests: vec![target(
                    "PricingTests",
                    "Tests/PricingTests",
                    "PricingTests.swift",
                    &["Pricing"],
                )],
                ..Package::default()
            },
        };
        let mut found = Crate::default();
        add_file(&mut found, &project, &file, OPERATORS);
        (held, project, found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::write::Numbered;

    #[test]
    fn a_binary_only_apples_platforms_have_is_named() {
        let said = "error: /c/.build/artifacts/copy/F/F.xcframework While building for linux, no \
                    library for this platform was found in '/c/.build/artifacts/copy/F/F.xcframework'.";
        for (said, framework, named) in [
            (said, None, Some("F")),
            (said, Some("Other"), Some("F")),
            (
                "cannot find type 'RustBuffer' in scope",
                Some("Ffi"),
                Some("Ffi"),
            ),
            ("cannot find type 'RustBuffer' in scope", None, None),
            (
                "no library for this platform was found in ''",
                Some("Other"),
                Some("Other"),
            ),
        ] {
            let message = apple_only_binary(said, framework);
            let expected = named.map(|named| format!("the package uses {named}, an .xcframework,"));
            assert_eq!(message.is_some(), expected.is_some(), "{said}");
            assert!(
                message
                    .unwrap_or_default()
                    .starts_with(&expected.unwrap_or_default()),
                "{said}"
            );
        }
    }

    #[test]
    fn the_wait_ends_20_ms_into_the_next_second() {
        assert_eq!(
            until_past_the_second(Duration::from_millis(5_250)),
            Duration::from_millis(770)
        );
        assert_eq!(
            until_past_the_second(Duration::from_secs(5)),
            Duration::from_millis(1_020)
        );
    }

    /// What's written after the work is over has a later second than the work's end.
    #[test]
    fn work_is_over_a_second_before_what_follows_it() {
        let second = || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_else(|error| panic!("{error}"))
                .as_secs()
        };
        let ended = into_the_next_second(second);
        assert!(second() > ended);
    }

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

    /// One bundle's runs keep their places, `runs/xctest`; each of Swift Build's runners gets its
    /// own, so two runners' event streams never meet.
    #[test]
    fn each_runner_runs_each_library_in_a_scratch_of_its_own() {
        let runs = Path::new("/p/.build/mutastic/runs");
        let copy = Path::new("/p/.build/mutastic/copy");
        let scratches = |bundles: &[&str]| -> Vec<(String, Library, PathBuf)> {
            let bundles: Vec<PathBuf> = bundles.iter().map(PathBuf::from).collect();
            artifacts(&bundles, runs, copy)
                .into_iter()
                .map(|artifact| {
                    // Every runner's tests run in the copy (mutastic-swift#183).
                    assert_eq!(artifact.directory, copy);
                    let name = artifact.bundle.display().to_string();
                    (name, artifact.library, artifact.scratch)
                })
                .collect()
        };
        assert_eq!(
            scratches(&["/d/pPackageTests.xctest"]),
            [
                (
                    "/d/pPackageTests.xctest".to_owned(),
                    Library::SwiftTesting,
                    runs.join("swift-testing")
                ),
                (
                    "/d/pPackageTests.xctest".to_owned(),
                    Library::XCTest,
                    runs.join("xctest")
                ),
            ]
        );
        let two = scratches(&["/d/ATests-test-runner", "/d/BTests-test-runner"]);
        let places: Vec<&Path> = two
            .iter()
            .map(|(_, _, scratch)| scratch.as_path())
            .collect();
        assert_eq!(
            places,
            [
                runs.join("ATests-test-runner/swift-testing"),
                runs.join("ATests-test-runner/xctest"),
                runs.join("BTests-test-runner/swift-testing"),
                runs.join("BTests-test-runner/xctest"),
            ]
        );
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

    /// The site finder's recorded sites of `fixture`, in `helper/Fixtures`, and a project they're
    /// read in.
    fn recorded(fixture: &str) -> (Project<Swift>, sites::FileSites) {
        let (mut project, _) = pricing();
        let dir = project.workspace.join("helper/Fixtures");
        let json =
            std::fs::read_to_string(dir.join(fixture)).unwrap_or_else(|error| panic!("{error}"));
        let file =
            sites::read_file(&json.replace('\n', " ")).unwrap_or_else(|error| panic!("{error}"));
        project.workspace = dir;
        (project, file)
    }

    /// The card's `+` line and the report's replacement are the claim: written into the original,
    /// it gives the code the mutant runs, `return 0` for a returned value, never a bare `0`, and
    /// `if let user, false` for a binding, never the switch that stands for `false`.
    #[test]
    fn a_mutants_claim_is_the_code_its_arm_puts_in() {
        let mut kinds = BTreeSet::new();
        for (project, file) in [pricing(), recorded("conditions.json")] {
            let mut found = Crate::default();
            add_file(&mut found, &project, &file, OPERATORS);
            let text = &found.files[0].text;
            for mutant in &found.mutants {
                let (range, with) = mutant.claim();
                let claimed = format!("{}{with}{}", &text[..range.start], &text[range.end..]);
                let site = &mutant.site;
                let armed = format!(
                    "{}{}{}",
                    &text[..site.start],
                    mutant.replacement,
                    &text[site.end..]
                );
                assert_eq!(claimed, armed, "{} {}", mutant.id, mutant.operator);
                assert!(!with.contains("__mutastic"), "{} {with}", mutant.id);
                kinds.insert(match mutant.form {
                    Form::Insert { .. } => "insert",
                    _ if mutant.operator == "mutastic/return-value" => "return",
                    _ => "other",
                });
            }
        }
        assert_eq!(kinds.len(), 3, "the fixtures have each kind: {kinds:?}");
    }

    /// Two overloads that differ only in a type have one name. Recorded in the first one's body,
    /// the second's inputs left it two recorders, and a `return` between them that didn't build.
    #[test]
    fn overloads_of_one_name_are_each_recorded_in_their_own_body() {
        let (project, file) = recorded("overloads.json");
        let mut found = Crate::default();
        add_file(&mut found, &project, &file, OPERATORS);
        let bodies: Vec<&str> = found
            .functions
            .iter()
            .map(|function| {
                recorder(function).map_or("none", |recorder| {
                    let rest = &found.files[0].text[recorder.at..];
                    rest.lines().next().unwrap_or_default()
                })
            })
            .collect();
        // The getter that holds `half` has no inputs of its own to record.
        assert_eq!(bodies, ["bill / 2", "bill.count - tip", "n / 2 }", "none"]);
    }

    #[test]
    fn a_functions_signature_gives_its_body_its_numbers_and_its_reach() {
        let (project, file) = pricing();
        let mut found = Crate::default();
        add_file(&mut found, &project, &file, OPERATORS);
        let text = std::fs::read_to_string(project.workspace.join(&file.file))
            .unwrap_or_else(|error| panic!("{error}"));
        let discount = found
            .functions
            .iter()
            .find(|function| function.path == "Pricing.discount")
            .unwrap_or_else(|| panic!("no discount in {:?}", found.functions));
        assert!(text[..discount.body_open].ends_with("-> Int {"));
        assert_eq!(discount.numbers, [("total".to_owned(), "Int".to_owned())]);
        assert!(discount.public);
        let signature = discount
            .ext
            .signature
            .as_ref()
            .unwrap_or_else(|| panic!("no signature"));
        let owner = signature
            .owner
            .as_ref()
            .unwrap_or_else(|| panic!("no owner"));
        assert_eq!(
            (owner.kind.as_str(), owner.name.as_str()),
            ("struct", "Pricing")
        );
        assert_eq!(owner.initializers.len(), 1);
        assert_eq!(
            owner.initializers[0][0].label.as_deref(),
            Some("freeShippingFrom")
        );
        assert!(owner.initializers[0][0].has_default);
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
            equivalent: None,
        };
        assert_eq!(operands(text, &site), [r#""\(l)""#, r#""\(r)""#]);
        assert_eq!(
            comparison_sides("total >= 30"),
            Some(vec!["total".to_owned(), "30".to_owned()])
        );
        assert_eq!(comparison_sides("a > 1 && b < 2"), None);
        assert_eq!(comparison_sides("isEmpty"), None);
    }

    #[test]
    fn a_card_says_nil_for_the_runtimes_none() {
        assert_eq!(
            without_runtime("__mutastic.none(handlers.map { $0.level }.min()) ?? .trace"),
            "nil ?? .trace"
        );
        assert_eq!(without_runtime("a + b"), "a + b");
    }

    /// A run that exited before it wrote its event stream reads as no result at all: it said
    /// nothing, so the coverage pass runs it again rather than take it to reach no code
    /// (mutastic-swift#146). A disabled test starts nothing, yet was said to be skipped.
    #[test]
    fn a_run_with_no_stream_said_nothing_and_a_skipped_test_said_something() {
        use crate::runner::{Library, Outcome as Ran, Report, TestId, TestResult};
        let unwritten = Report {
            results: Vec::new(),
            ended: true,
            timed_out: false,
            signal: None,
        };
        let nothing = outcome(Ok(unwritten.clone()), Duration::ZERO);
        assert!(nothing.passed);
        assert!(nothing.said_nothing());
        let disabled = Report {
            results: vec![TestResult {
                test: TestId {
                    library: Library::SwiftTesting,
                    id: "M.S/skipped()".to_owned(),
                },
                outcome: Ran::Skipped { reason: None },
                took: None,
            }],
            ..unwritten
        };
        let skipped = outcome(Ok(disabled), Duration::ZERO);
        assert_eq!((skipped.started, skipped.skipped), (0, 1));
        assert!(!skipped.said_nothing());
    }

    /// The finder's told the compiler, the SDK where there's one, and each target's conditions
    /// before its files; what it prints is what's found.
    #[cfg(unix)]
    #[test]
    fn the_site_finder_is_told_what_decides_an_if() {
        let (held, mut project, _) = sample::pricing();
        let finder = held.path().join("finder");
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../helper/Fixtures");
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{0}'\ntr '\\n' ' ' < '{1}' | sed 's#samples/pricing/##'\n",
            held.path().join("told").display(),
            sample.join("pricing-sample.json").display(),
        );
        std::fs::write(&finder, script).unwrap_or_else(|error| panic!("{error}"));
        let executable = std::process::Command::new("chmod")
            .arg("+x")
            .arg(&finder)
            .status();
        assert!(executable.is_ok_and(|status| status.success()));
        let conditions = conditions::Conditions {
            modules: vec!["Kit".to_owned()],
            ..conditions::Conditions::default()
        };
        project
            .ext
            .conditions
            .insert("Pricing".to_owned(), conditions);
        let parts = Parts {
            synsites: finder,
            ..Parts::default()
        };
        let found = parts::SiteFinder::find(&parts, &project, OPERATORS)
            .unwrap_or_else(|error| panic!("{}", error.message));
        assert!(!found.mutants.is_empty());
        let told = std::fs::read_to_string(held.path().join("told"))
            .unwrap_or_else(|error| panic!("{error}"));
        let told: Vec<&str> = told.lines().collect();
        let version = Toolchain::here();
        let version = version.compiler_version().unwrap_or_default();
        assert_eq!(told[..2], ["--compiler-version", version]);
        assert_eq!(
            told.contains(&"--sdk"),
            conditions::sdk(Platform::MacOs).is_some()
        );
        assert_eq!(
            told[told.len() - 3..],
            ["--can-import", "Kit", "Sources/Pricing/Pricing.swift"]
        );
    }

    /// A site finder that doesn't start, stops or prints what can't be read is a failure that says
    /// so, never a project with no mutants. One with no Swift file has none, and doesn't run it.
    #[cfg(unix)]
    #[test]
    fn a_site_finder_that_fails_is_never_no_mutants() {
        let (held, mut project, _) = sample::pricing();
        let finder = held.path().join("finder");
        let parts = Parts {
            synsites: finder.clone(),
            ..Parts::default()
        };
        let said = |project: &Project<Swift>| {
            parts::SiteFinder::find(&parts, project, OPERATORS)
                .map(|found| found.mutants.len())
                .map_err(|error| error.message)
        };
        let why = said(&project).unwrap_err();
        let start = format!(
            "couldn't look for mutants: the site finder, {}, didn't start (",
            finder.display()
        );
        assert!(why.starts_with(&start), "{why}");
        for (script, expected) in [
            (
                "echo 'synsites: no room' >&2; exit 2",
                "the site finder stopped (exit status: 2: synsites: no room). Run it again.",
            ),
            (
                "exit 3",
                "the site finder stopped (exit status: 3). Run it again.",
            ),
            (
                "echo nonsense",
                "the site finder printed a line that isn't JSON: ",
            ),
        ] {
            std::fs::write(&finder, format!("#!/bin/sh\n{script}\n"))
                .unwrap_or_else(|error| panic!("{error}"));
            let executable = std::process::Command::new("chmod")
                .arg("+x")
                .arg(&finder)
                .status();
            assert!(executable.is_ok_and(|status| status.success()));
            let why = said(&project).unwrap_err();
            assert!(why.contains(expected), "{why}");
        }
        // A target of C's beside one of Swift's: there are still files to read.
        let mut of_c = project.ext.targets[0].clone();
        of_c.sources.clear();
        project.ext.targets.push(of_c);
        assert!(said(&project).is_err());
        for target in &mut project.ext.targets {
            target.sources.clear();
        }
        assert_eq!(said(&project), Ok(0));
    }

    /// A function that doesn't say its actor is on the main one when its target's are, but for an
    /// actor's own.
    #[test]
    fn a_function_is_on_its_targets_actor_unless_it_says() {
        let (_, file) = pricing();
        let (_held, mut project, _) = sample::pricing();
        let path = Path::new("Sources/Pricing/Pricing.swift");
        let mut signature = file.functions[0].clone();
        let on = |project: &Project<Swift>, signature: &sites::Signature| {
            on_the_targets_actor(project, path, signature).isolation
        };
        assert_eq!(on(&project, &signature), sites::Isolation::Unsaid);
        for on_main_actor in [false, true] {
            let conditions = conditions::Conditions {
                on_main_actor,
                ..conditions::Conditions::default()
            };
            project
                .ext
                .conditions
                .insert("Pricing".to_owned(), conditions);
            let expected = if on_main_actor {
                sites::Isolation::MainActor
            } else {
                sites::Isolation::Unsaid
            };
            assert_eq!(on(&project, &signature), expected);
        }
        signature.isolation = sites::Isolation::None;
        assert_eq!(on(&project, &signature), sites::Isolation::None);
        signature.isolation = sites::Isolation::Unsaid;
        if let Some(owner) = &mut signature.owner {
            owner.kind = "actor".to_owned();
        }
        assert_eq!(on(&project, &signature), sites::Isolation::Unsaid);
    }

    /// What a build can't write, it says, and nothing is written outside the copy.
    #[test]
    fn a_build_writes_only_in_its_copy() {
        let (held, project, found) = sample::pricing();
        let build = |project: &Project<Swift>| {
            let built = parts::Build::build(
                &Parts::default(),
                project,
                &found,
                &BTreeSet::new(),
                &|_| {},
            );
            built.err().map(|failure| failure.to_string())
        };
        let mut gone = project.clone();
        gone.workspace = held.path().join("gone");
        assert!(build(&gone).is_some());
        let refused = "isn't in mutastic's copy";
        let mut runtime_outside = project.clone();
        runtime_outside.ext.targets[0].path = PathBuf::from("../Runtime");
        assert!(build(&runtime_outside).is_some_and(|said| said.contains(refused)));
        let mut probes_outside = project.clone();
        probes_outside.ext.tests[0].path = PathBuf::from("../Probes");
        assert!(build(&probes_outside).is_some_and(|said| said.contains(refused)));

        let copy = project.copy_dir();
        let probed = write_probes(&project, &found, &copy).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(probed.len(), 1);
        assert_eq!(
            probed[0].shown,
            format!("Tests/PricingTests/{}", probe::FILE)
        );
        assert!(probed[0].path.is_file() && probed[0].original.is_none());
        let outside = Mutated {
            path: copy.join("../A.swift"),
            source: String::new(),
            sites: Vec::new(),
            recorders: Vec::new(),
        };
        assert!(own_each(&copy, &[]).is_ok());
        assert!(own_each(&copy, &[outside]).is_err());
        std::fs::remove_dir_all(project.target.clone()).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(&project.target, "").unwrap_or_else(|e| panic!("{e}"));
        assert!(build_copy(&copy, &project.workspace).is_err());
    }

    /// With an Xcode project beside the package, the package's own tests say which builds it.
    #[test]
    fn an_xcode_project_is_used_on_a_mac_when_the_package_has_no_tests() {
        let xcode = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode/hosted");
        let described = |tests: usize| package::Described {
            name: "Hosted".to_owned(),
            targets: Vec::new(),
            tests,
            test_targets: Vec::new(),
            test_names: Vec::new(),
            platforms: Vec::new(),
        };
        let chosen = |tests, has_xcode| {
            beside_xcode("hosted", &xcode, &described(tests), has_xcode)
                .map(|chosen| chosen.is_ok())
        };
        let on_a_mac = |chosen: bool| cfg!(target_os = "macos").then_some(chosen);
        assert_eq!(chosen(0, true), on_a_mac(true));
        assert_eq!(chosen(1, true), on_a_mac(false));
        assert_eq!(chosen(0, false), None);
    }

    /// On Linux a build that can't work for a framework of Apple's names it; elsewhere it's one
    /// that failed.
    #[test]
    fn a_framework_only_apple_has_is_why_a_build_stalled_on_linux() {
        let (_held, mut project, _) = sample::pricing();
        assert_eq!(framework(&project), None);
        let conditions = conditions::Conditions {
            frameworks: vec!["Ffi".to_owned()],
            ..conditions::Conditions::default()
        };
        project
            .ext
            .conditions
            .insert("Pricing".to_owned(), conditions);
        assert_eq!(framework(&project), Some("Ffi"));
        let stalled = settle::Stalled::NoError("cannot find type 'RustBuffer'".to_owned());
        let said = stalled_build(&project, &stalled).to_string();
        assert_eq!(
            said.contains("the package uses Ffi, an .xcframework"),
            cfg!(target_os = "linux"),
            "{said}"
        );
    }
}
