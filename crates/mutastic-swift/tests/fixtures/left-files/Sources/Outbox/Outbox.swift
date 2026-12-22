// Messages kept in `outbox.txt`, by a path relative to the directory the tests run in, until
// they're sent, as an embedded database keeps its journal. Nothing clears it: a message a run
// leaves there is still there for the next run.

import Foundation

private let file = "outbox.txt"

/// Sends `message`: kept in the outbox while it's on its way, and taken out once it's gone.
public func send(_ message: String) throws -> String {
  try keep(unsent() + [message])
  try forget(message)
  return "sent \(message)"
}

/// The messages not sent yet.
public func unsent() -> [String] {
  let kept = (try? String(contentsOfFile: file, encoding: .utf8)) ?? ""
  return kept.split(separator: "\n").map(String.init)
}

private func forget(_ message: String) throws {
  var left = unsent()
  if let at = left.firstIndex(of: message) {
    left.remove(at: at)
  }
  try keep(left)
}

private func keep(_ messages: [String]) throws {
  try messages.joined(separator: "\n").write(toFile: file, atomically: true, encoding: .utf8)
}
