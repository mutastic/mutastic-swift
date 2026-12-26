// swift-tools-version: 6.0
import PackageDescription

let package = Package(
  name: "left-data",
  targets: [
    .target(name: "Notes"),
    .testTarget(name: "NotesTests", dependencies: ["Notes"], exclude: ["Data"]),
  ]
)
