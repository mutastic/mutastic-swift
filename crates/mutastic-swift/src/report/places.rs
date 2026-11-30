//! Where a test is written: the file that holds it and the line and column of its name, from the
//! name a run shows it by. Swift Testing's `PricingTests.Shipping/isFree()` and XCTest's
//! `PricingTests.PricingTests/testSmall` are a module, the types the test is in, and the test: the
//! site finder's `--declarations` gives every function in the module's test files by the same name,
//! `Shipping.isFree()`. `mutation.json` keys its tests by file, and an HTML report shows each test
//! where it is.
//!
//! Only a SwiftPM package's test targets are read: an Xcode project's tests are left unplaced, as
//! they were.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use mutastic_core::project::Project;
use mutastic_core::report::Place;
use serde_json::Value;

use crate::run::parts::Swift;

/// The declarations schema this engine reads, the site finder's.
const SCHEMA: u64 = 1;

/// Where a package's tests are: its test files read once, the first time a test is placed.
pub struct Places<'a> {
    project: &'a Project<Swift>,
    index: OnceCell<Index>,
}

/// Each declaration by its module and name, or `None` for a name declared twice in one module,
/// which can't be told apart by the name a run shows.
type Index = HashMap<(String, String), Option<Place>>;

impl<'a> Places<'a> {
    pub fn new(project: &'a Project<Swift>) -> Places<'a> {
        Places {
            project,
            index: OnceCell::new(),
        }
    }

    /// Where the test a run shows as `id` is, or `None` when no test target declares it once.
    pub fn place(&self, id: &str) -> Option<Place> {
        let (module, name) = declared_as(id)?;
        let index = self.index.get_or_init(|| index(self.project));
        index.get(&(module.to_owned(), name))?.clone()
    }
}

/// The module and declaration name a test's id names: `PricingTests.Shipping/isFree()` is
/// `Shipping.isFree()` in `PricingTests`, and XCTest's `PricingTests.PricingTests/testSmall`, which
/// has no labels, is `PricingTests.testSmall()`.
fn declared_as(id: &str) -> Option<(&str, String)> {
    let (module, test) = id.split_once('.')?;
    if module.is_empty() || test.is_empty() {
        return None;
    }
    let mut name = test.replace('/', ".");
    if !name.ends_with(')') {
        name.push_str("()");
    }
    Some((module, name))
}

/// Every test target's declarations, from the site finder.
fn index(project: &Project<Swift>) -> Index {
    let mut index = Index::new();
    for target in &project.ext.tests {
        if target.sources.is_empty() {
            continue;
        }
        let Ok(output) = Command::new(crate::run::edition::synsites())
            .arg("--declarations")
            .args(&target.sources)
            .current_dir(&project.workspace)
            .output()
        else {
            continue;
        };
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            add(&mut index, &target.name, line);
        }
    }
    index
}

/// One file's line of `--declarations` output, into `index` under `module`.
fn add(index: &mut Index, module: &str, line: &str) {
    let Ok(file) = serde_json::from_str::<Value>(line) else {
        return;
    };
    if file["schema"].as_u64() != Some(SCHEMA) {
        return;
    }
    let (Some(path), Some(declarations)) = (file["file"].as_str(), file["declarations"].as_array())
    else {
        return;
    };
    for declaration in declarations {
        let (Some(name), Some(line), Some(column)) = (
            declaration["name"].as_str(),
            declaration["line"].as_u64(),
            declaration["column"].as_u64(),
        ) else {
            continue;
        };
        let place = Place {
            file: PathBuf::from(path),
            at: Some((
                usize::try_from(line).unwrap_or(0),
                usize::try_from(column).unwrap_or(0),
            )),
        };
        index
            .entry((module.to_owned(), name.to_owned()))
            .and_modify(|found| *found = None)
            .or_insert(Some(place));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tests_id_names_its_module_and_declaration() {
        assert_eq!(
            declared_as("PricingTests.bigOrders()"),
            Some(("PricingTests", "bigOrders()".to_owned()))
        );
        assert_eq!(
            declared_as("PricingTests.Shipping/Free/isFree(total:)"),
            Some(("PricingTests", "Shipping.Free.isFree(total:)".to_owned()))
        );
        assert_eq!(
            declared_as("PricingTests.PricingTests/testSmall"),
            Some(("PricingTests", "PricingTests.testSmall()".to_owned()))
        );
        assert_eq!(declared_as("bigOrders"), None);
    }

    #[test]
    fn a_name_declared_twice_in_a_module_is_not_placed() {
        let mut index = Index::new();
        let line = |file: &str, at: u64| {
            format!(
                r#"{{"schema":1,"file":"{file}","declarations":[{{"name":"Suite.same()","line":{at},"column":8}}]}}"#
            )
        };
        add(&mut index, "Tests", &line("Tests/A.swift", 3));
        let once = index.get(&("Tests".to_owned(), "Suite.same()".to_owned()));
        assert_eq!(
            once,
            Some(&Some(Place {
                file: PathBuf::from("Tests/A.swift"),
                at: Some((3, 8)),
            }))
        );
        add(&mut index, "Tests", &line("Tests/B.swift", 9));
        let twice = index.get(&("Tests".to_owned(), "Suite.same()".to_owned()));
        assert_eq!(twice, Some(&None));
        add(
            &mut index,
            "Tests",
            r#"{"schema":2,"file":"x","declarations":[]}"#,
        );
        assert_eq!(index.len(), 1);
    }
}
