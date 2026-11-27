// swift-tools-version:6.0
// The pricing sample, ported from the Java edition's samples/pricing and mutastic-rs's
// fixtures/pricing, so the editions' cards can be read side by side.

import PackageDescription

let package = Package(
  name: "pricing",
  products: [
    .library(name: "Pricing", targets: ["Pricing"])
  ],
  targets: [
    .target(name: "Pricing"),
    .testTarget(
      name: "PricingTests",
      dependencies: ["Pricing"],
      resources: [.copy("orders.txt")]
    ),
  ]
)
