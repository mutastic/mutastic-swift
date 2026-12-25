// swift-tools-version: 6.2
// A target that puts all it declares on the main actor by default, as Xcode 26's new apps do, with
// parameters a body can't use as numbers: `Int...`, an array, and `_`, which has no name.

import PackageDescription

let package = Package(
  name: "isolated",
  targets: [
    .target(name: "Parcels", swiftSettings: [.defaultIsolation(MainActor.self)]),
    .testTarget(name: "ParcelsTests", dependencies: ["Parcels"]),
  ]
)
