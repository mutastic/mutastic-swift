- **A caught mutant says where its failure came from, and what caught it.** `failureOrigin` on
  `mutant-finished` and in mutation.json is `assertion` when a check failed (`#expect`, `#require`,
  `Issue.record`, `XCTAssert…`, `XCTFail`) and `unknown` for a thrown error, whose thrower neither
  library names. A catch by a thrown error now says so: `caughtWith` and `statusReason` read
  `error: Refused()`, not `assertion`, and it isn't counted among the catches by an assertion. The
  run's log says each failed test's issues as `✘ <test>: <issue>`.
