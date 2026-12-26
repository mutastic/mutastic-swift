import Foundation
import Notes
import Testing

/// A data file beside the test, by its whole path, as it's read wherever the tests run.
private let readme = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
  .appendingPathComponent("Data/README.md").path

@Test func theReadmeHasWords() throws {
  try write("", to: readme)
  #expect(size(readme) == 8)
}
