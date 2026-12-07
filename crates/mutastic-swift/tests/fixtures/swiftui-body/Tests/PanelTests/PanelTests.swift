import Testing

@testable import Panel

@Test func aLongLabelIsShortened() {
  #expect(Labels.short("abcdefghij", to: 4) == "abcd…")
  #expect(Labels.short("abc", to: 4) == "abc")
}
