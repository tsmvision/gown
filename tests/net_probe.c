/* Instrument the network adapter in the test binary only. */
#include <assert.h>
#include <stdint.h>
#include <stdio.h>

static uint64_t closed[3];
static int count;
extern const char *real_net_close(uint64_t encoded);
extern int gown_test(void);

/* The sender closes before notifying main. Main then releases its two
   remaining handles. No new descriptors open after the first close. */
const char *gown_net_close(uint64_t encoded) {
    if (encoded) {
        assert(count < 3);
        for (int i = 0; i < count; ++i) assert(closed[i] != encoded);
        closed[count++] = encoded;
    }
    const char *error = real_net_close(encoded);
    if (encoded) assert(!error);
    return error;
}
int main(void) {
    int result = gown_test();
    assert(count == 3);
    printf("closes=%d\n",count);
    return result;
}
