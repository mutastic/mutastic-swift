// swift-tools-version:6.0
// A small sample whose ids the command line's tests keep.

import PackageDescription

let package = Package(
  name: "transfers",
  targets: [
    .target(name: "Transfers"),
    .testTarget(name: "TransfersTests", dependencies: ["Transfers"]),
  ]
)
