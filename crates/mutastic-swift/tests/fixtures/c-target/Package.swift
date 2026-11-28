// swift-tools-version: 6.0
import PackageDescription

// A Swift target over a C one, as swift-nio's NIOCore is over CNIOAtomics: a copy that keeps only
// the Swift sources can't build it.
let package = Package(
  name: "CTarget",
  targets: [
    .target(name: "CHelpers"),
    .target(name: "Uses", dependencies: ["CHelpers"]),
    .testTarget(name: "UsesTests", dependencies: ["Uses"]),
  ]
)
