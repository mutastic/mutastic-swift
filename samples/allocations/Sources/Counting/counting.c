// Counts the allocations one thread makes. With glibc, this test binary's own `malloc`, `calloc`
// and `realloc` come before the C library's, as an allocator linked into a program does, and
// pass each call on to it; on Apple's platforms, the allocator's logger, which Instruments sets,
// sees each one. The thread is told apart by `pthread_self`, which allocates nothing.

#include "counting.h"

#include <pthread.h>
#include <stddef.h>
#include <stdint.h>

static pthread_t watched;
static volatile int watching;
static volatile long counted;

static void seen(void) {
  if (watching && pthread_equal(pthread_self(), watched)) {
    counted++;
  }
}

static void watch(void) {
  counted = 0;
  watched = pthread_self();
  watching = 1;
}

#if defined(__APPLE__)

extern void (*malloc_logger)(uint32_t, uintptr_t, uintptr_t, uintptr_t, uintptr_t, uint32_t);

/// The allocator's log of a call: `type` has `MALLOC_LOG_TYPE_ALLOCATE`, 2, for one that
/// allocates, `realloc` included.
static void logged(uint32_t type, uintptr_t zone, uintptr_t size, uintptr_t other,
                   uintptr_t result, uint32_t skipped) {
  (void)zone, (void)size, (void)other, (void)result, (void)skipped;
  if (type & 2) {
    seen();
  }
}

void counting_start(void) {
  malloc_logger = logged;
  watch();
}

long counting_stop(void) {
  watching = 0;
  malloc_logger = NULL;
  return counted;
}

#elif defined(__GLIBC__)

extern void *__libc_malloc(size_t size);
extern void *__libc_calloc(size_t count, size_t size);
extern void *__libc_realloc(void *pointer, size_t size);

void *malloc(size_t size) {
  seen();
  return __libc_malloc(size);
}

void *calloc(size_t count, size_t size) {
  seen();
  return __libc_calloc(count, size);
}

void *realloc(void *pointer, size_t size) {
  seen();
  return __libc_realloc(pointer, size);
}

void counting_start(void) { watch(); }

long counting_stop(void) {
  watching = 0;
  return counted;
}

#else

void counting_start(void) {}

long counting_stop(void) { return -1; }

#endif
