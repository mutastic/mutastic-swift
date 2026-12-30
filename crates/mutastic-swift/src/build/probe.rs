//! The probes: a test for each function a suggested test can call, written into the copy's test
//! target beside the tests, which calls the function on each candidate input the core asks about
//! and writes what it gave back. `mutastic_core::suggest::find` runs one as the code is and with
//! a mutant live, and keeps the first input where the two answer differently: so every value a
//! suggested test writes is one the code really gave.
//!
//! A probe does nothing unless `MUTASTIC_PROBE` names its candidates, so a run of every test
//! passes it; and a run never lists one ([`is_probe`]). Each candidate is a line of whole
//! numbers, the receiver's first, each converted to its parameter's own type; each answer a line,
//! `r <value>`, `x` for a call that answered twice differently, or `p` for one that threw.

use std::path::PathBuf;
use std::{fs, io};

use crate::build::call::Call;
use crate::build::runtime;
use crate::build::settle::Build;

/// The probes' file name, in a test target's source directory.
pub const FILE: &str = "__mutasticProbes.swift";

/// The probe test of the function numbered `ordinal`, as its library names it: `probe7()`.
pub fn test(ordinal: u32) -> String {
    format!("{NAME}{ordinal}()")
}

/// Whether a test's name is a probe's, which a run never lists.
pub fn is_probe(name: &str) -> bool {
    name.contains(NAME)
}

/// What each probe's name starts with, before its function's number.
const NAME: &str = "__mutasticProbe";

/// Whether `line` is a probe's first, whatever marks it ([`Call::marks`]).
fn starts_a_probe(line: &str) -> bool {
    line.contains(&format!("@Test func {NAME}"))
}

/// How many lines a probe is.
const LINES: usize = 3;

/// A file of the copy with a test target's probes in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probed {
    pub path: PathBuf,
    /// The file as the project has it; none for one of mutastic's own.
    pub original: Option<String>,
    /// Its path from the copy's top, as the compiler's errors end one.
    pub shown: String,
}

impl Probed {
    /// The lines of the file the build's `output` has an error on, from 1.
    fn errors(&self, output: &str) -> Vec<usize> {
        output
            .lines()
            .filter(|line| line.contains(" error:"))
            .filter_map(|line| {
                let (_, after) = line.split_once(&format!("{}:", self.shown))?;
                let (at, _) = after.split_once(':')?;
                at.parse().ok()
            })
            .collect()
    }

    /// Takes the probes on `lines` out of the file, or all of them when an error is on none.
    fn drop_probes(&self, lines: &[usize]) -> io::Result<()> {
        let text = fs::read_to_string(&self.path)?;
        match without(&text, lines) {
            Some(rest) => fs::write(&self.path, rest),
            None => self.drop_all(),
        }
    }

    /// Leaves the file as the project has it.
    fn drop_all(&self) -> io::Result<()> {
        match &self.original {
            Some(original) => fs::write(&self.path, original),
            None if self.path.exists() => fs::remove_file(&self.path),
            None => Ok(()),
        }
    }
}

/// `text` without the probes that `lines` are in, from 1; none when one of them is in no probe.
fn without(text: &str, lines: &[usize]) -> Option<String> {
    let all: Vec<&str> = text.split_inclusive('\n').collect();
    let mut dropped = vec![false; all.len()];
    for line in lines {
        let at = line.checked_sub(1)?;
        let first = (at.saturating_sub(LINES - 1)..=at)
            .find(|start| all.get(*start).is_some_and(|line| starts_a_probe(line)))?;
        for each in dropped.iter_mut().skip(first).take(LINES) {
            *each = true;
        }
    }
    let kept = all.iter().zip(dropped).filter(|(_, dropped)| !dropped);
    Some(kept.map(|(line, _)| *line).collect())
}

/// `build`'s result with the `probed` files' probes in it. A probe that doesn't compile, a call to
/// another global actor's code say, costs its own function's suggestions and no other's: it's
/// dropped, and the build made again; when one still fails after [`TRIES`], every probe goes.
pub fn build(probed: &[Probed], mut build: impl FnMut() -> io::Result<Build>) -> io::Result<Build> {
    for _ in 0..TRIES {
        let built = build()?;
        let failed: Vec<(&Probed, Vec<usize>)> = probed
            .iter()
            .map(|file| (file, file.errors(&built.output)))
            .filter(|(_, lines)| !lines.is_empty())
            .collect();
        if built.passed || failed.is_empty() {
            return Ok(built);
        }
        crate::project::second::wait();
        for (file, lines) in failed {
            file.drop_probes(&lines)?;
        }
    }
    crate::project::second::wait();
    for file in probed {
        file.drop_all()?;
    }
    build()
}

/// How many builds drop the probes that fail in them. The compiler names every error of a file at
/// once, but for those it finds only once the others are gone.
const TRIES: usize = 2;

/// The probe file for a test target that tests `modules`, with a probe for each of `calls`, by
/// its function's number. `@testable` reaches a function that isn't public.
pub fn source(modules: &[String], calls: &[(u32, Call)]) -> String {
    let imports: String = modules
        .iter()
        .map(|module| format!("@testable import {module}\n"))
        .collect();
    let mut out = format!("{HEADER}{imports}\n{}", runtime::gated(RUNNER));
    for (ordinal, call) in calls {
        let arguments: Vec<String> = call
            .passed()
            .iter()
            .enumerate()
            .map(|(at, parameter)| format!("{}(values[{at}])!", parameter.type_name))
            .collect();
        let made = call.with_written(&arguments);
        out.push_str(&format!(
            "\n{} func {} throws {{\n  __mutasticProbe {{ values in String(describing: {made}) }}\n}}\n",
            call.marks(),
            test(*ordinal)
        ));
    }
    out
}

const HEADER: &str = r#"// Written by mutastic into its own copy of this test target: your tests have none of this.
#if canImport(Darwin)
  import Darwin
#elseif canImport(Glibc)
  import Glibc
#elseif canImport(Musl)
  import Musl
#elseif canImport(ucrt)
  import ucrt
#endif
import Testing
"#;

/// Reads the candidates, a line each, calls `call` on each, twice when asked, and writes each
/// answer, flushed at once: a probe the time limit stops has said what it reached. Its unsafe
/// expressions are marked for [`runtime::gated`].
const RUNNER: &str = r#"private func __mutasticProbe(_ call: ([String]) throws -> String) {
  guard let input = {unsafe}getenv("MUTASTIC_PROBE"),
    let output = {unsafe}getenv("MUTASTIC_PROBE_OUT"),
    let candidates = {unsafe}fopen(input, "r"), let answers = {unsafe}fopen(output, "w")
  else { return }
  defer {
    {unsafe}fclose(candidates)
    {unsafe}fclose(answers)
  }
  let twice = {unsafe}getenv("MUTASTIC_PROBE_TWICE") != nil
  var buffer = [CChar](repeating: 0, count: 4096)
  while {unsafe}fgets(&buffer, Int32(buffer.count), candidates) != nil {
    let bytes = buffer.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }
    let line = String(decoding: bytes, as: UTF8.self).split(separator: "\n").first.map(String.init) ?? ""
    let values = line.split(separator: " ").map(String.init)
    let answer: String
    do {
      let first = try call(values)
      let again = twice ? try call(values) : first
      answer = again == first ? "r \(first)" : "x"
    } catch {
      answer = "p"
    }
    {unsafe}fputs(answer + "\n", answers)
    {unsafe}fflush(answers)
  }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::sites::{Isolation, Owner, Parameter, Signature};

    #[test]
    fn a_probe_calls_its_function_on_each_candidate_in_its_types() {
        let parameter = |label: &str, type_name: &str, has_default: bool| Parameter {
            label: Some(label.to_owned()),
            name: label.to_owned(),
            type_name: type_name.to_owned(),
            has_default,
        };
        let signature = Signature {
            name: "Pricing.shipping(total:)".to_owned(),
            base: "shipping".to_owned(),
            parameters: vec![parameter("total", "Int", false)],
            returns: Some("Int".to_owned()),
            is_static: false,
            is_public: true,
            is_hidden: false,
            effects: vec!["throws".to_owned()],
            owner: Some(Owner {
                kind: "struct".to_owned(),
                name: "Pricing".to_owned(),
                initializers: vec![vec![parameter("freeShippingFrom", "UInt8", false)]],
            }),
            body_open: 0,
            returns_at: None,
            isolation: Isolation::Unsaid,
            inputs: Vec::new(),
        };
        let call = Call::of(&signature).unwrap_or_else(|| panic!("no call"));
        assert!(call.probed());
        assert_eq!(call.marks(), "@Test");
        let on_main_actor = Signature {
            isolation: Isolation::MainActor,
            ..signature.clone()
        };
        assert_eq!(
            Call::of(&on_main_actor).map(|call| call.marks()),
            Some("@MainActor @Test")
        );
        let source = source(&["Pricing".to_owned()], &[(7, call)]);
        assert!(source.contains("@testable import Pricing\n"), "{source}");
        assert!(
            source.contains(
                "@Test func __mutasticProbe7() throws {\n  __mutasticProbe { values in String(describing: try Pricing(freeShippingFrom: UInt8(values[0])!).shipping(total: Int(values[1])!)) }\n}"
            ),
            "{source}"
        );
        assert!(source.contains("  while unsafe fgets("), "{source}");
        assert!(source.contains("  while fgets("), "{source}");
        assert!(is_probe("PricingTests.__mutasticProbe7()"));
        assert!(!is_probe("PricingTests.bigOrders()"));
    }

    /// A probe that fails goes alone; an error that's in none of them, or a third failed build,
    /// takes them all, and the project's own file comes back.
    #[test]
    fn a_probe_that_doesnt_build_is_dropped_alone() {
        let held = crate::scratch::Scratch::new("probed").unwrap_or_else(|e| panic!("{e}"));
        let path = held.path().join("T.swift");
        let probe = |n: u32| format!("@Test func {NAME}{n}() throws {{\n  {n}\n}}\n");
        let text = format!("mine\n{}{}{}", probe(1), probe(2), probe(3));
        let probed = [Probed {
            path: path.clone(),
            original: Some("mine\n".to_owned()),
            shown: "Tests/T.swift".to_owned(),
        }];
        let run = |errors: &[&str]| {
            fs::write(&path, &text).unwrap_or_else(|e| panic!("{e}"));
            let mut builds = 0;
            let built = build(&probed, || {
                let output = errors
                    .get(builds)
                    .map(|e| format!("/c/Tests/{e}: error: no"));
                builds += 1;
                Ok(Build {
                    passed: output.is_none(),
                    output: output.unwrap_or_default(),
                })
            });
            assert!(built.is_ok_and(|built| built.passed));
            let left = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            (left, builds)
        };
        let but_the_second = format!("mine\n{}{}", probe(1), probe(3));
        assert_eq!(run(&[]), (text.clone(), 1));
        assert_eq!(run(&["T.swift:6:3"]), (but_the_second, 2));
        assert_eq!(run(&["T.swift:1:1"]), ("mine\n".to_owned(), 2));
        let every = ["T.swift:3:1", "T.swift:3:1"];
        assert_eq!(run(&every), ("mine\n".to_owned(), 3));
    }

    #[test]
    fn a_line_in_no_probe_is_no_probes_error() {
        let text = format!("mine\n@Test func {NAME}1() throws {{\n  1\n}}\nmine too\n");
        assert_eq!(
            without(&text, &[4]),
            Some("mine\nmine too\n".to_owned()),
            "the probe's last"
        );
        for line in [0, 1, 5, 9] {
            assert_eq!(without(&text, &[line]), None, "{line}");
        }
    }

    /// A build that passes, or fails for something else, is the answer as it is; one that can't be
    /// made, and a file that can't be written, are errors.
    #[test]
    fn only_a_failed_probe_has_another_build() {
        let held = crate::scratch::Scratch::new("probed").unwrap_or_else(|e| panic!("{e}"));
        let at = |name: &str, original: Option<&str>| Probed {
            path: held.path().join(name),
            original: original.map(str::to_owned),
            shown: name.to_owned(),
        };
        let own = at("P.swift", None);
        let write = || fs::write(&own.path, "mine\n").unwrap_or_else(|e| panic!("{e}"));
        let run = |probed: &[Probed], passed: bool, output: &str| {
            let mut builds = 0;
            let built = build(probed, || {
                builds += 1;
                Ok(Build {
                    passed,
                    output: output.to_owned(),
                })
            });
            (built.map(|built| built.passed).ok(), builds)
        };
        write();
        let error = "/c/P.swift:1:1: error: no";
        let probed = [own.clone()];
        assert_eq!(run(&probed, true, error), (Some(true), 1));
        assert_eq!(
            run(&probed, false, "/c/A.swift:1:1: error: no"),
            (Some(false), 1)
        );
        assert!(own.path.exists());
        assert!(own.drop_all().is_ok() && !own.path.exists());
        assert!(own.drop_all().is_ok());
        // Its probes can't be read to drop the one that failed.
        assert_eq!(run(&probed, false, error), (None, 1));
        assert!(build(&probed, || Err(io::Error::other("no swift"))).is_err());
        // A directory is where the second file was, which only the last build puts back.
        fs::create_dir(held.path().join("D.swift")).unwrap_or_else(|e| panic!("{e}"));
        let text = format!("@Test func {NAME}1() throws {{\n  1\n}}\n").repeat(3);
        fs::write(&own.path, text).unwrap_or_else(|e| panic!("{e}"));
        let both = [own.clone(), at("D.swift", Some(""))];
        assert_eq!(run(&both, false, error), (None, 2));
    }

    #[test]
    fn a_probed_files_errors_are_its_own_lines() {
        let probed = Probed {
            path: PathBuf::from("copy/Tests/KingfisherTests/A.swift"),
            original: Some(String::new()),
            shown: "Tests/KingfisherTests/A.swift".to_owned(),
        };
        // Built, the file is named in the compile step, with no error.
        let built = "SwiftCompile normal arm64 /work/copy/Tests/KingfisherTests/A.swift (in \
                     target 'KingfisherTests')";
        assert_eq!(probed.errors(built), Vec::<usize>::new());
        let own = "/work/copy/Tests/KingfisherTests/A.swift:812:43: error: 'alignedBytesPerRow' \
                   is inaccessible due to 'private' protection level";
        assert_eq!(probed.errors(own), [812]);
        let anothers = "/work/copy/Sources/Image/GraphicsContext.swift:12:3: error: cannot find \
                        'x' in scope";
        assert_eq!(probed.errors(anothers), Vec::<usize>::new());
        for not_an_error_of_a_line in [
            "/work/copy/Tests/KingfisherTests/A.swift:812:43: warning: unused",
            "/work/copy error: see Tests/KingfisherTests/A.swift:812",
            "/work/copy error: Tests/KingfisherTests/A.swift: no such file: A",
        ] {
            assert_eq!(probed.errors(not_an_error_of_a_line), Vec::<usize>::new());
        }
    }
}
