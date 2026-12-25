#if swift(>=6.0)
  public func old(items: Int) -> Int { items - 4 }
#else
  public func old(items: Int) -> Int { items * 4 }
#endif

#if DEBUG && !FAST && !FEATURE
  public func debug(items: Int) -> Int { items * 5 }
#else
  public func debug(items: Int) -> Int { items - 5 }
#endif
