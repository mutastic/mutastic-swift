import Testing

@testable import App

@Test func theFeeIsByTheItemOverTheBase() { #expect(fee(items: 4) == 23) }
