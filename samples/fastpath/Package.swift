// swift-tools-version:6.0
// The fast-path sample: a check that only picks between a fast way and a safe way to the same
// answer, whose two mutants no test can catch, for the docs on equivalent mutants.

import PackageDescription

let package = Package(
  name: "fastpath",
  targets: [
    .target(name: "FastPath"),
    .testTarget(name: "FastPathTests", dependencies: ["FastPath"]),
  ]
)
