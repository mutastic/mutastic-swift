import Counting
import Days
import Testing

/// The allocations a thread makes while it does some work, counted in front of the C library's
/// allocator, as a project's test that a hot path allocates nothing counts them.
enum Allocations {
  static func during(_ work: () -> Void) -> Int {
    counting_start()
    work()
    return counting_stop()
  }
}

/// One at a time, as the count is the process's.
@Suite(.serialized) struct HotPath {
  /// The count sees an allocation, so none counted means none made.
  @Test func anArrayIsCounted() {
    var kept: [Int] = []
    let allocated = Allocations.during {
      kept = Array(repeating: 7, count: 64)
    }
    #expect(allocated > 0)
    #expect(kept.count == 64)
  }

  @Test func callsWithNewValuesAllocateNothing() {
    // The first call made in the process makes the recording's flags, once.
    #expect(dayOfWeek(0) == 3)
    var weekends = 0
    let allocated = Allocations.during {
      // A `while` loop: on macOS a debug build's `for` over a range allocates as it steps.
      var epochDay = 1
      while epochDay <= 10_000 {
        if isWeekend(epochDay) {
          weekends += 1
        }
        epochDay += 1
      }
    }
    #expect(allocated == 0)
    #expect(weekends == 2_858)
  }

  @Test func callsSeenBeforeAllocateNothing() {
    #expect(dayOfWeek(20_440) == 3)
    var days = 0
    let allocated = Allocations.during {
      var call = 0
      while call < 1_000 {
        days += dayOfWeek(20_440)
        call += 1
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
