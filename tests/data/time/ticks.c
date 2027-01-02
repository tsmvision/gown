/* One test thread advances the monotonic clock. Wall time is not compared. */
#include <stdint.h>

static int64_t ticks;

void advance(int64_t n) { ticks += n; }
int64_t gown_test_now(void) { return ticks; }
