import Inside
import Rates
import Shared

public func fee(items: Int) -> Int { items * rate() + base() }

func base() -> Int { shared() + inside() }
