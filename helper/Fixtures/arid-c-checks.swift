// Arid: a check of a C call's result, which no test can make fail. Its condition and the check
// itself are made and marked; a check of Swift's own values, or of a method, is not.
import Glibc

final class Lock {
  let mutex = UnsafeMutablePointer<pthread_mutex_t>.allocate(capacity: 1)
  var count = 0

  init() {
    var attr = pthread_mutexattr_t()
    let err = pthread_mutexattr_init(&attr)
    precondition(err == 0, "pthread_mutexattr_init failed with \(err)")
    var status = pthread_mutex_init(mutex, &attr)
    status = pthread_mutex_init(mutex, &attr)
    precondition(status == 0, "pthread_mutex_init failed")
    assert(pthread_mutexattr_destroy(&attr) == 0)
    guard close(-1) != -1 else { fatalError("close failed") }
  }

  func unlocked() {
    // Not arid: Swift's own values, a method's result, and a C call compared with a variable.
    precondition(count == 0, "still locked")
    let size = sizeOf(count)
    precondition(size == 0)
    precondition(mutex.pointee.isEmpty() == false)
    let limit = 3
    precondition(pthread_mutex_lock(mutex) == limit)
    guard count > 0 else { return }
    count -= 1
  }

  func sizeOf(_ value: Int) -> Int { value }
}
