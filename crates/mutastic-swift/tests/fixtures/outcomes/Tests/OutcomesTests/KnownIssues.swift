import Testing
@testable import Outcomes

struct Wrong: Error {}

// Swift Testing's known issues: a test whose known issue happens passes, and one whose known issue
// doesn't happen fails, unless the issue is intermittent.
@Suite struct KnownIssues {
  @Test func recorded() {
    #expect(twice(2) == 4)
    withKnownIssue("twice is known to be wrong here") { #expect(twice(2) == 5) }
  }
  @Test func thrown() {
    withKnownIssue("twice is known to throw here") { throw Wrong() }
  }
  @Test func notRecorded() {
    withKnownIssue("no longer wrong") { #expect(twice(2) == 4) }
  }
  @Test func intermittent() {
    withKnownIssue("wrong now and then", isIntermittent: true) { #expect(twice(2) == 4) }
  }
}
