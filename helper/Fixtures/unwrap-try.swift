// mutastic/unwrap-try: `try` becomes `try!`, so an error path no test drives traps.
struct Parser {
  func number(_ text: String) throws -> Int {
    guard let value = Int(text) else { throw ParseError.notANumber }
    return value
  }

  func sum(_ texts: [String]) throws -> Int {
    let first = try number(texts[0])
    return try first + number(texts[1])
  }
}

enum ParseError: Error {
  case notANumber
}
