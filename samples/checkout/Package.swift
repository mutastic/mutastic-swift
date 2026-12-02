// swift-tools-version:6.0
// The checkout sample, ported from the Java edition's samples/checkout and mutastic-rs's
// fixtures/checkout: the coverage page's example, whose tests run every line and check too little.

import PackageDescription

let package = Package(
  name: "checkout",
  products: [
    .library(name: "Checkout", targets: ["Checkout"])
  ],
  targets: [
    .target(name: "Checkout"),
    .testTarget(name: "CheckoutTests", dependencies: ["Checkout"]),
  ]
)
