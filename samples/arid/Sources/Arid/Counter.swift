#if canImport(Darwin)
  import Darwin
#else
  import Glibc
#endif

/// C results: a check that a C call succeeded, which no test can make fail.
public final class Counter: @unchecked Sendable {
  // Zeroed, so a mutant that skips the init runs the same every time.
  private let lock =
    UnsafeMutableRawPointer
    .allocate(byteCount: MemoryLayout<pthread_mutex_t>.size, alignment: 16)
    .initializeMemory(as: pthread_mutex_t.self, repeating: pthread_mutex_t(), count: 1)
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
