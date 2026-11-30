// swift-tools-version:6.0
// A function for each operator the Swift edition has, a file for each family, for the operator
// pages in docs/operators/: their lists of mutants are what `mutastic mutants` finds here.

import PackageDescription

let package = Package(
  name: "operators",
  products: [
    .library(name: "Operators", targets: ["Operators"])
  ],
  targets: [
    .target(name: "Operators")
  ]
)
