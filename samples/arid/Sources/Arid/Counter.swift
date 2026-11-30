#if canImport(Darwin)
  import Darwin
#else
  import Glibc
#endif

/// C results: a check that a C call succeeded, which no test can make fail.
public final class Counter: @unchecked Sendable {
  private let lock = UnsafeMutablePointer<pthread_mutex_t>.allocate(capacity: 1)
  private var count = 0

  public init() {
    guard pthread_mutex_init(lock, nil) == 0 else { fatalError("lock failed") }
  }

  public func next() -> Int {
    pthread_mutex_lock(lock)
    defer { pthread_mutex_unlock(lock) }
    count += 1
    return count
  }
}
