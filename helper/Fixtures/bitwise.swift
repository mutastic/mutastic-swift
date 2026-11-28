// mutastic/bitwise: `&`, `|` and `^` become each other, both sides in parentheses.
func flags(read: UInt8, write: UInt8) -> UInt8 {
  read | write & 0x0f
}
