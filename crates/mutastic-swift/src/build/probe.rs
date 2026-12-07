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

use crate::build::call::Call;
use crate::build::runtime;

/// The probes' file name, in a test target's source directory.
pub const FILE: &str = "__mutasticProbes.swift";

/// The probe test of the function numbered `ordinal`, as its library names it: `probe7()`.
pub fn test(ordinal: u32) -> String {
    format!("__mutasticProbe{ordinal}()")
}

/// Whether a test's name is a probe's, which a run never lists.
pub fn is_probe(name: &str) -> bool {
    name.contains("__mutasticProbe")
}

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
            "\n@Test func {}() throws {{\n  __mutasticProbe {{ values in String(describing: {made}) }}\n}}\n",
            test(*ordinal).trim_end_matches("()")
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
    use crate::build::sites::{Owner, Parameter, Signature};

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
            inputs: Vec::new(),
        };
        let call = Call::of(&signature).unwrap_or_else(|| panic!("no call"));
        assert!(call.probed());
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
}
