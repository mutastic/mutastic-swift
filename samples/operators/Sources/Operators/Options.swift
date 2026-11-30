/// A customer, who may have given a nickname and an address.
public struct Customer {
  public var nickname: String?
  public var address: Address?

  public init(nickname: String? = nil, address: Address? = nil) {
    self.nickname = nickname
    self.address = address
  }
}

/// Where a customer lives.
public struct Address {
  public var city: String

  public init(city: String) {
    self.city = city
  }
}

/// The name to show: the nickname, or "friend".
public func displayName(_ customer: Customer) -> String {
  customer.nickname ?? "friend"
}

/// The customer's city, when there's an address.
public func city(_ customer: Customer?) -> String {
  let city = customer?.address?.city
  return city ?? "unknown"
}
