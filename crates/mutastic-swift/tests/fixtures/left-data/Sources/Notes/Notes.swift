import Foundation

/// Writes `text` to the file at `path`, unless it's empty. With the check gone, it empties a file
/// the tests only meant to read.
public func write(_ text: String, to path: String) throws {
  if text.isEmpty { return }
  try text.write(toFile: path, atomically: false, encoding: .utf8)
}

/// How long the file at `path` is, or -1 where there's none.
public func size(_ path: String) -> Int {
  (try? String(contentsOfFile: path, encoding: .utf8))?.utf8.count ?? -1
}
