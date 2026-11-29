// swift-tools-version: 6.0
import PackageDescription

// Code some of whose mutants can't compile, for the settle loop: a `%` on a `Double`, and a `<`
// between values that are only `Equatable`.
let package = Package(
  name: "Settle",
  targets: [
    .target(name: "Shapes"),
    .testTarget(name: "ShapesTests", dependencies: ["Shapes"]),
  ]
)
