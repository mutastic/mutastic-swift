- **Recording a call allocates nothing in the code under test.** A test holding a hot path to no
  allocations failed in the coverage pass, and the run stopped saying it fails without any mutant:
  every call a recorder was in built its arguments' strings, an array of them and its line before
  checking whether it had been seen, until 4,096 lines were written. A call is now known by a hash
  of its numbers, and only a new one's line is written, from a buffer on the stack. The lines
  written, and so the inputs seen, are the same. The process's first record still makes the
  recording's flags, once.
