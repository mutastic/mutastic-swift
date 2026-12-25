import Testing
@testable import Kit
@Test func fees() { #expect(fee(days: 5) == 40); #expect(fee(days: 4) == 3) }
