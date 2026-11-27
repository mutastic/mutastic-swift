//! The engine's modules keep to their layers. The engine is one crate, so nothing in Cargo stops a
//! module reaching up: the engine into the report, the project's model into the engine. The layers
//! are the table in ARCHITECTURE.md's "Layers", top first; each module may use the modules in its
//! own layer and those below it.
//!
//! This reads every `crate::` path in each module's files (`src/<module>.rs` and `src/<module>/`),
//! line comments left out, and fails on each one that names a module in a higher layer, with its
//! file and line. It fails too on a module `lib.rs` declares that the table doesn't place, and on
//! one the table names that isn't there. mutastic-rs's copy reads the paths with rust-analyzer's
//! parser; this one scans the text, which is enough until the engine takes that dependency.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The heading the layers' table is under.
const HEADING: &str = "## Layers";

#[test]
fn each_module_uses_only_its_own_layer_and_those_below() {
    let layers = layers();
    let layer_of: BTreeMap<&str, usize> = layers
        .iter()
        .enumerate()
        .flat_map(|(depth, (_, modules))| {
            modules.iter().map(move |module| (module.as_str(), depth))
        })
        .collect();
    let declared = declared();
    let placed: BTreeSet<&str> = layer_of.keys().copied().collect();
    let declared_names: BTreeSet<&str> = declared.iter().map(String::as_str).collect();
    let unplaced: Vec<&&str> = declared_names.difference(&placed).collect();
    let unknown: Vec<&&str> = placed.difference(&declared_names).collect();
    assert!(
        unplaced.is_empty() && unknown.is_empty(),
        "ARCHITECTURE.md's layers place every module lib.rs declares, and only those. Not placed \
         (put each in the lowest layer that has everything it uses): {unplaced:?}. Not modules: \
         {unknown:?}"
    );
    let upward: Vec<String> = declared
        .iter()
        .flat_map(|module| upward_uses(module, &layers, &layer_of))
        .collect();
    assert!(
        upward.is_empty(),
        "a module uses one in a layer above its own: move what it uses down, or the module up, \
         as ARCHITECTURE.md's layers say\n{}",
        upward.join("\n")
    );
}

#[test]
fn a_path_from_the_crate_names_its_first_module() {
    let text = "use crate::engine::{self, Status};\nuse crate::{report, sites::{Crate, Mutant}};\n\
                // crate::comment\nfn f() { format!(\"{}\", crate::words::INPUTS_SHOWN); }\n\
                pub(crate) fn g() {}\n";
    let expected = [("engine", 1), ("report", 2), ("sites", 2), ("words", 4)];
    assert_eq!(
        crate_paths(text),
        expected.map(|(module, line)| (module.to_string(), line))
    );
}

/// Each use in `module`'s files of a module in a higher layer, as `file:line: …`.
#[expect(
    clippy::unwrap_used,
    reason = "a test's helper: its unwrap is the test's assertion"
)]
fn upward_uses(
    module: &str,
    layers: &[(String, Vec<String>)],
    layer_of: &BTreeMap<&str, usize>,
) -> Vec<String> {
    let own = layer_of[module];
    let mut upward = Vec::new();
    for file in files(module) {
        let text = std::fs::read_to_string(&file).unwrap();
        for (used, line) in crate_paths(&text) {
            let Some(&theirs) = layer_of.get(used.as_str()) else {
                continue;
            };
            if theirs < own {
                let shown = file.strip_prefix(src()).unwrap_or(&file).display();
                upward.push(format!(
                    "src/{shown}:{line}: `{module}` ({}) uses `{used}` ({})",
                    layers[own].0, layers[theirs].0
                ));
            }
        }
    }
    upward
}

/// The layers, top first, each its name and its modules, from ARCHITECTURE.md's table.
#[expect(
    clippy::unwrap_used,
    reason = "a test's helper: its unwrap is the test's assertion"
)]
fn layers() -> Vec<(String, Vec<String>)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ARCHITECTURE.md");
    let text = std::fs::read_to_string(path).unwrap();
    let (_, section) = text
        .split_once(&format!("\n{HEADING}\n"))
        .expect("ARCHITECTURE.md has the layers");
    let rows: Vec<(String, Vec<String>)> = section
        .lines()
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .skip(2)
        .map(|row| {
            let cells: Vec<&str> = row.split('|').map(str::trim).collect();
            let modules = cells[2]
                .split(',')
                .map(|module| module.trim().trim_matches('`').to_string())
                .collect();
            (cells[1].to_string(), modules)
        })
        .collect();
    assert!(rows.len() > 1, "the layers' table has its rows");
    rows
}

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// The modules `lib.rs` declares: `pub mod cli;` and `mod cli;`.
#[expect(
    clippy::unwrap_used,
    reason = "a test's helper: its unwrap is the test's assertion"
)]
fn declared() -> Vec<String> {
    let text = std::fs::read_to_string(src().join("lib.rs")).unwrap();
    text.lines()
        .map(str::trim)
        .map(|line| line.strip_prefix("pub ").unwrap_or(line))
        .filter_map(|line| line.strip_prefix("mod "))
        .filter_map(|line| line.strip_suffix(';'))
        .map(str::to_string)
        .collect()
}

/// A module's files: `src/<module>.rs`, and every file under `src/<module>/`.
#[expect(
    clippy::unwrap_used,
    reason = "a test's helper: its unwrap is the test's assertion"
)]
fn files(module: &str) -> Vec<PathBuf> {
    let mut found = vec![src().join(format!("{module}.rs"))];
    let mut dirs = vec![src().join(module)];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for path in entries.map(|entry| entry.unwrap().path()) {
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    found.retain(|file| file.is_file());
    found.sort();
    found
}

/// The paths in `text` that start `crate::`, each as the module it names first and the line it's
/// on: for `use crate::{a, b::c}`, `a` and `b`. Line comments are left out.
fn crate_paths(text: &str) -> Vec<(String, usize)> {
    let mut named = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let code = line.split_once("//").map_or(line, |(code, _)| code);
        for (start, _) in code.match_indices("crate::") {
            let preceded_by_name = code[..start]
                .chars()
                .next_back()
                .is_some_and(|before| before.is_alphanumeric() || before == '_');
            if preceded_by_name {
                continue;
            }
            let rest = &code[start + "crate::".len()..];
            let heads = match rest.strip_prefix('{') {
                Some(group) => group_heads(group),
                None => vec![leading_name(rest)],
            };
            named.extend(
                heads
                    .into_iter()
                    .filter(|head| !head.is_empty())
                    .map(|head| (head.to_string(), at + 1)),
            );
        }
    }
    named
}

/// The name `text` starts with: `engine` in `engine::{self, Status};`.
fn leading_name(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// The first name of each path in a use group, after its `{`: in `a, b::{c, d}}`, `a` and `b`.
fn group_heads(group: &str) -> Vec<&str> {
    let mut heads = Vec::new();
    let mut depth = 0;
    let mut starts_path = true;
    for (at, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => break,
            '}' => depth -= 1,
            ',' if depth == 0 => starts_path = true,
            c if starts_path && depth == 0 && !c.is_whitespace() => {
                heads.push(leading_name(&group[at..]));
                starts_path = false;
            }
            _ => {}
        }
    }
    heads
}
