// Counts the allocations one thread makes, from the C library's allocator: what a test that a hot
// path allocates nothing reads.

#ifndef COUNTING_H
#define COUNTING_H

/// Starts counting the allocations this thread makes, from 0.
void counting_start(void);

/// Stops counting, and gives how many allocations this thread made since `counting_start`, or -1
/// where the allocator can't be watched.
long counting_stop(void);

#endif
