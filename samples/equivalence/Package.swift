// swift-tools-version:6.0
// The equivalence sample: a function for each of the Swift edition's equivalence skips, whose
// skipped mutant no input can tell from the code, for the docs on equivalent mutants.

import PackageDescription

let package = Package(
  name: "equivalence",
  targets: [
    .target(name: "Equivalence"),
    .testTarget(name: "EquivalenceTests", dependencies: ["Equivalence"]),
  ]
)
