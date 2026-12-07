- **A test run that ends by itself leaves none of its processes behind.** A run past its limit was
  killed with what it started, but one that ended on its own, its tests passed or failed, left any
  process a test or an exit test started still running. Once the test process ends, what's left of
  its group is killed too, for a Swift package and an Xcode project alike.
