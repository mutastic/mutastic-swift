/// The day of the week of a day counted from 1 January 1970, a Thursday: 0 for Monday.
public func dayOfWeek(_ epochDay: Int) -> Int {
  ((epochDay + 3) % 7 + 7) % 7
}

/// Whether a day counted from 1 January 1970 is a Saturday or a Sunday.
public func isWeekend(_ epochDay: Int) -> Bool {
  dayOfWeek(epochDay) >= 5
}
