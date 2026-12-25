#if canImport(Old) && swift(>=6.0)
  import Old

  public func both(items: Int) -> Int { items + old(items: items) }
#else
  public func both(items: Int) -> Int { items - 1 }
#endif

#if FEATURE
  public func feature(items: Int) -> Int { items * 2 }
#else
  public func feature(items: Int) -> Int { items - 2 }
#endif

#if Weekend && !Holiday
  public func day(items: Int) -> Int { items * 3 }
#else
  public func day(items: Int) -> Int { items - 3 }
#endif
