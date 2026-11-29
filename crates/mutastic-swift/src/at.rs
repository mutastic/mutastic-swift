//! `--at=PATH:LINE[-LINE]`: the mutants on some lines of one of the package's source files, for
//! `run` and `mutants`, as every edition takes it. The core reads what's typed; the edition finds
//! the file among the package's sources and the mutants on its lines.
//!
//! A mutant is on a line when the line overlaps the lines its card points at: its claim's, from
//! the line the edit starts on to the one it ends on. Lines with no mutant on them are refused,
//! with the nearest that have one, never a run of none: a typo in a line number would otherwise
//! pass in silence.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mutastic_core::at::{At, Lines, listed};
use mutastic_core::failure::{Code, Failure};
use mutastic_core::project::{Project, slashed};
use mutastic_core::sites::{Crate, Mutant, line_of, line_starts};
use mutastic_output::untrusted::shell_word;

use crate::run::edition::Swift;

/// The most lines a refusal names.
const NEAREST: usize = 5;

/// Each `--at`'s file among the package's sources, with its lines. A path is taken as given when
/// it's absolute, else from where mutastic runs or from the package.
pub fn files(
    asked: &[At],
    project: &Project<Swift>,
    found: &Crate<Swift>,
) -> Result<Vec<Lines>, Failure> {
    let here = std::env::current_dir().unwrap_or_default();
    let bases = [here, project.workspace.clone()];
    let sources = source_dirs(project);
    asked
        .iter()
        .map(|at| file(at, &bases, &project.workspace, found, &sources))
        .collect()
}

/// The files `typed` can name: itself when it's absolute, else from each of `bases`.
fn candidates(typed: &str, bases: &[PathBuf]) -> Vec<PathBuf> {
    let path = PathBuf::from(typed.replace('\\', "/"));
    let all: Vec<PathBuf> = if path.is_absolute() {
        vec![path]
    } else {
        bases.iter().map(|base| base.join(&path)).collect()
    };
    let mut seen = BTreeSet::new();
    all.into_iter()
        .filter(|file| file.is_file())
        .filter_map(|file| std::fs::canonicalize(file).ok())
        .filter(|file| seen.insert(file.clone()))
        .collect()
}

/// The directories of the targets mutastic mutates, from the package: `Sources/Pricing`, as the
/// refusal of a file outside them names them.
fn source_dirs(project: &Project<Swift>) -> Vec<String> {
    let dirs: BTreeSet<String> = project
        .ext
        .targets
        .iter()
        .map(|target| slashed(&target.path))
        .collect();
    dirs.into_iter().collect()
}

/// The source file `at` names, its lines; refused when it's none of the package's, or isn't there.
fn file(
    at: &At,
    bases: &[PathBuf],
    workspace: &Path,
    found: &Crate<Swift>,
    sources: &[String],
) -> Result<Lines, Failure> {
    let there = candidates(&at.path, bases);
    let source = there.iter().find_map(|candidate| {
        found.files.iter().find(|file| {
            std::fs::canonicalize(workspace.join(&file.path)).is_ok_and(|real| &real == candidate)
        })
    });
    if let Some(source) = source {
        return Ok(Lines {
            file: source.path.clone(),
            shown: slashed(&source.path),
            at: at.clone(),
        });
    }
    let Some(first) = there.first() else {
        return Err(Code::OptionValue.with(format!(
            "there's no file {}, from here or from the package: --at takes a path from either",
            at.path
        )));
    };
    let real_workspace = std::fs::canonicalize(workspace).unwrap_or_else(|_| workspace.into());
    let shown = first
        .strip_prefix(&real_workspace)
        .map_or_else(|_| first.display().to_string(), slashed);
    let named = if sources.is_empty() {
        "none here".to_owned()
    } else {
        listed(sources, "or")
    };
    Err(Code::OutsideSources.with(format!(
        "{shown} isn't in the package's sources: --at takes a line of the code mutastic mutates, \
         in {named}"
    )))
}

/// The lines a mutant's card points at, first to last: its claim's, from the line the edit
/// starts on to the one it ends on, and the card's own line.
fn span(found: &Crate<Swift>, mutant: &Mutant) -> (usize, usize) {
    let Some(file) = found.files.iter().find(|file| file.path == mutant.file) else {
        return (mutant.line, mutant.line);
    };
    let (range, _) = mutant.claim();
    let starts = line_starts(&file.text);
    let line = |offset: usize| line_of(&starts, offset.min(file.text.len()));
    (
        line(range.start).min(mutant.line),
        line(range.end).max(mutant.line),
    )
}

/// The ids of `found`'s mutants `chosen` keeps that are on any of `asked`: refused when one of
/// them has none. `dir` is the package's directory as given, for the command a refusal ends in.
pub fn on(
    asked: &[Lines],
    found: &Crate<Swift>,
    chosen: &dyn Fn(&Mutant) -> bool,
    dir: &str,
) -> Result<BTreeSet<String>, Failure> {
    let mut ids = BTreeSet::new();
    for lines in asked {
        let in_file: Vec<&Mutant> = found
            .mutants
            .iter()
            .filter(|mutant| mutant.file == lines.file && chosen(mutant))
            .collect();
        let on: Vec<&&Mutant> = in_file
            .iter()
            .filter(|mutant| {
                let (first, last) = span(found, mutant);
                lines.at.from <= last && lines.at.to >= first
            })
            .collect();
        if on.is_empty() {
            return Err(none(lines, &in_file, dir));
        }
        ids.extend(on.iter().map(|mutant| mutant.id.clone()));
    }
    Ok(ids)
}

/// `no mutant on Pricing.swift:16; there are on 12, 13 and 15`, and the command that lists them;
/// or, with none in the file, the command that lists the package's.
fn none(lines: &Lines, in_file: &[&Mutant], dir: &str) -> Failure {
    let asked = lines.at.typed(&lines.name());
    let dir = shell_word(dir);
    let nearest = nearest(&lines.at, in_file);
    let (Some(&first), Some(&last)) = (nearest.first(), nearest.last()) else {
        return Code::NoMutantAt.with(format!(
            "no mutant on {asked}, nor on any other line of {}. To see the package's mutants:\n  \
             mutastic mutants {dir}",
            lines.name()
        ));
    };
    let numbers: Vec<String> = nearest.iter().map(usize::to_string).collect();
    let listed = listed(&numbers, "and");
    let around = At {
        path: lines.at.path.clone(),
        from: first,
        to: last,
    };
    let (there, them) = if nearest.len() == 1 {
        (format!("there's one on {listed}"), "it")
    } else {
        (format!("there are on {listed}"), "them")
    };
    let command = format!("--at={}", around.typed(&lines.shown));
    Code::NoMutantAt.with(format!(
        "no mutant on {asked}; {there}. To see {them}:\n  mutastic mutants {} {dir}",
        shell_word(&command)
    ))
}

/// The lines with a mutant nearest those asked for, at most [`NEAREST`], in order.
fn nearest(at: &At, in_file: &[&Mutant]) -> Vec<usize> {
    let lines: BTreeSet<usize> = in_file.iter().map(|mutant| mutant.line).collect();
    let distance = |line: usize| line.abs_diff(at.from).min(line.abs_diff(at.to));
    let mut by_distance: Vec<usize> = lines.into_iter().collect();
    by_distance.sort_by_key(|&line| (distance(line), line));
    by_distance.truncate(NEAREST);
    by_distance.sort_unstable();
    by_distance
}
