// Starts from whatever the outbox holds, as the Java and Rust editions' `left-files` do. A mutant
// that keeps a sent message leaves it there, so from then on this test fails with or without a
// mutant, until the file goes.

import Outbox
import Testing

@Test func aSentMessageIsNotLeftUnsent() throws {
  #expect(try send("hello") == "sent hello")
  #expect(unsent() == [])
}
