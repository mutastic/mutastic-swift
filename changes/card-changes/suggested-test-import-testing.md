- **A suggested test for an XCTest file says to add `import Testing`.** The test a card writes is a
  Swift Testing `@Test`, and a file that imports only XCTest doesn't build with it pasted in. Its
  place now says so, as the Rust edition's says when a `#[cfg(test)] mod tests` is to be added:
  `// in Tests/PricingTests/PricingTests.swift, adding import Testing`.
