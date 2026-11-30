// swift-tools-version:6.0
// The arid sample: a type for each of the Swift edition's arid rules, the code it skips, and a
// test that checks the behaviour around it, as the Java edition's samples/arid has.

import PackageDescription

let package = Package(
  name: "arid",
  targets: [
    .target(name: "Arid"),
    .testTarget(name: "AridTests", dependencies: ["Arid"]),
  ]
)
