// swift-tools-version:6.0
// The allocations sample: a hot path whose tests hold it to allocating nothing, as a project's
// zero-allocation tests do. The coverage pass records each call the tests make, and that mustn't
// allocate in the code under test, or such a test fails only under mutastic.

import PackageDescription

let package = Package(
  name: "allocations",
  targets: [
    .target(name: "Days"),
    // Counts a thread's allocations, for the tests: C, to stand in front of the allocator.
    .target(name: "Counting"),
    .testTarget(name: "DaysTests", dependencies: ["Days", "Counting"]),
  ]
)
