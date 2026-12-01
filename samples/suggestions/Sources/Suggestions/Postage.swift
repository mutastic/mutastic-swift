/// What a parcel costs to send, by its weight in kilos.
public func postage(kilos: Int) -> Int {
  if kilos > 5 {
    return zone(kilos) * 4
  }
  return 4
}

func zone(_ kilos: Int) -> Int {
  kilos > 20 ? 3 : 2
}

/// The label printed on a parcel.
public func label(_ name: String) -> String {
  name.isEmpty ? "unnamed" : name
}
