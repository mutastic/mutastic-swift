import Days
import Foundation
import Testing

/// The Swift objects allocated on one thread while it does some work, counted through the Swift
/// runtime's hook for Instruments, as a project's test that a hot path allocates nothing counts
/// them. Strings, arrays and boxed closures are all such objects.
enum Allocations {
  typealias Allocate = @convention(c) (UnsafeRawPointer?, Int, Int) -> UnsafeMutableRawPointer?

  nonisolated(unsafe) static var original: Allocate?
  nonisolated(unsafe) static var watched: pthread_t?
  nonisolated(unsafe) static var counted = 0

  /// Whether the hook is in: the runtime calls it for every object once told to.
  static let hooked: Bool = {
    guard let process = dlopen(nil, RTLD_NOW),
      let hook = dlsym(process, "_swift_allocObject"),
      let swizzling = dlsym(
        process, "_swift_enableSwizzlingOfAllocationAndRefCountingFunctions_forInstrumentsOnly")
    else { return false }
    let slot = hook.assumingMemoryBound(to: Allocate?.self)
    original = slot.pointee
    slot.pointee = { metadata, size, alignment in
      if let watched, pthread_equal(watched, pthread_self()) != 0 {
        counted += 1
      }
      return original?(metadata, size, alignment)
    }
    swizzling.assumingMemoryBound(to: Bool.self).pointee = true
    return true
  }()

  /// How many objects `work` allocates on this thread.
  static func during(_ work: () -> Void) -> Int {
    counted = 0
    watched = pthread_self()
    work()
    watched = nil
    return counted
  }
}

/// One at a time, as the count is the process's.
@Suite(.serialized) struct HotPath {
  @Test func callsWithNewValuesAllocateNothing() throws {
    try #require(Allocations.hooked)
    // The first call made in the process makes the recording's flags, once.
    #expect(dayOfWeek(0) == 3)
    var weekends = 0
    let allocated = Allocations.during {
      for epochDay in 1...10_000 where isWeekend(epochDay) {
        weekends += 1
      }
    }
    #expect(allocated == 0)
    #expect(weekends == 2_858)
  }

  @Test func callsSeenBeforeAllocateNothing() throws {
    try #require(Allocations.hooked)
    #expect(dayOfWeek(20_440) == 3)
    var days = 0
    let allocated = Allocations.during {
      for _ in 1...1_000 {
        days += dayOfWeek(20_440)
      }
    }
    #expect(allocated == 0)
    #expect(days == 3_000)
  }

  @Test func weekendsAreSaturdaysAndSundays() {
    #expect(!isWeekend(1))
    #expect(isWeekend(2))
    #expect(isWeekend(3))
    #expect(!isWeekend(4))
    #expect(dayOfWeek(-1) == 2)
  }
}
