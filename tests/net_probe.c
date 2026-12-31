/* Observe only test binaries. The OS may reuse a descriptor immediately
   after close. Check membership of the live set at each lifetime boundary. */
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdatomic.h>

static atomic_flag guard = ATOMIC_FLAG_INIT;
static uint64_t active[3]; /* one listener and both ends of one exchange */
static int opened, closed;
extern const char *real_net_close(uint64_t encoded);
extern int gown_test(void);

static void lock_probe(void) {
    while (atomic_flag_test_and_set_explicit(&guard, memory_order_acquire)) {}
}

static void unlock_probe(void) {
    atomic_flag_clear_explicit(&guard, memory_order_release);
}

void probe_open(uint64_t encoded) {
    lock_probe();
    assert(encoded);
    int slot = -1;
    for (int i = 0; i < 3; ++i) {
        assert(active[i] != encoded);
        if (!active[i]) slot = i;
    }
    assert(slot >= 0);
    active[slot] = encoded;
    ++opened;
    unlock_probe();
}

const char *gown_net_close(uint64_t encoded) {
    if (!encoded) return real_net_close(encoded);
    lock_probe();
    int slot = -1;
    for (int i = 0; i < 3; ++i) {
        if (active[i] == encoded) slot = i;
    }
    assert(slot >= 0);
    const char *error = real_net_close(encoded);
    assert(!error);
    active[slot] = 0;
    ++closed;
    unlock_probe();
    return error;
}

int main(void) {
    int result = gown_test();
    lock_probe();
    assert(opened == closed);
    for (int i = 0; i < 3; ++i) assert(!active[i]);
    printf("opens=%d closes=%d\n",opened,closed);
    unlock_probe();
    return result;
}
