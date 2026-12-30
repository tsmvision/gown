/* Test-only allocator probes. Each run owns one process and one counter pair. */
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <assert.h>

static int acquired, released, resized;
#if defined(GOWN_TEST_TRAP_BYTES) || defined(GOWN_TEST_TRAP_GROWTH)
static uint8_t *watched;
#endif
#ifdef GOWN_TEST_TRAP_GROWTH
static uint64_t capacity;
#endif

/* Supply slice bounds at runtime even when a caller has constant arguments. */
int64_t external_bound(int64_t n) { return n; }

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    if (getenv("GOWN_TEST_FAIL")) return NULL;
    void *p = calloc(n, width);
#ifdef GOWN_TEST_TRAP_BYTES
    assert(!watched && n == GOWN_TEST_TRAP_BYTES && width == 1);
    watched = p;
#endif
    if (p) acquired++;
    return p;
}

void *gown_resize(void *old, uint64_t size) {
#ifdef GOWN_TEST_TRAP_GROWTH
    /* A single byte buffer starts empty and expands only when full. */
    assert(old == watched && size == 2 * capacity + 1);
    if (!old && getenv("GOWN_TEST_FAIL")) return NULL;
#endif
    const char *at = getenv("GOWN_TEST_FAIL_RESIZE_AT");
    if (old && at && strtol(at, NULL, 10) == resized + 1) return NULL;
    int fresh = old == NULL;
    void *p = realloc(old, size);
    if (p) {
#ifdef GOWN_TEST_TRAP_GROWTH
        watched = p;
        capacity = size;
#endif
        if (fresh) acquired++;
        else resized++;
    }
    return p;
}

void gown_release(void *p) {
    assert(p && released < acquired);
#ifdef GOWN_TEST_TRAP_GROWTH
    assert(p == watched);
    watched = NULL;
#endif
    released++;
    free(p);
}

static void report(void) {
    printf("acquired=%d released=%d resized=%d\n", acquired, released, resized);
}

_Noreturn void count_trap(void) {
#ifdef GOWN_TEST_TRAP_BYTES
    assert(watched && acquired == 1 && !released && !resized);
    for (int i = 0; i < GOWN_TEST_TRAP_BYTES; i++) printf("%d\n", watched[i]);
#elif defined(GOWN_TEST_TRAP_GROWTH)
    assert(!released && acquired == (watched != NULL));
    for (uint64_t i = 0; i < capacity; ++i) printf("%d\n", watched[i]);
    free(watched);  /* Test cleanup after the trap, outside the Gown counters. */
#endif
    report();
    exit(77);
}

int gown_test(void);
int main(void) {
    int result = gown_test();
    report();
    assert(acquired == released);
    return result;
}
