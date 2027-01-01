/* Test-only allocator probes. Each run owns one process and one counter pair. */
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <assert.h>
#include <string.h>

static int acquired, released, resized;

#ifdef GOWN_TEST_VOLUME
static uint64_t requested;
#endif

#ifdef GOWN_TEST_RELOCATE
#include <stddef.h>

// Each logical allocation keeps its byte count. Allocate the successor
// while the old storage is still live, even for a one-element increase.
typedef union { max_align_t alignment; size_t bytes; } Header;

static void *relocate(void *old, size_t bytes) {
    assert(bytes && bytes <= SIZE_MAX - sizeof(Header));
    Header *next = calloc(1, sizeof(Header) + bytes);
    assert(next);
    next->bytes = bytes;
    if (old) {
        Header *previous = (Header *)old - 1;
        assert(bytes >= previous->bytes);
        memcpy(next + 1, old, previous->bytes);
        memset(old, 0xa5, previous->bytes);
        free(previous);
    }
    return next + 1;
}
#endif

/* Mirror the one-word Item and its buffer in owner-replace.gown.
   Inspect the bytes only in the injected failure process. */
struct old_item { int64_t id; uint8_t *data; int64_t len, cap; };
static void *original_slot;
static uint8_t *original_data;
static int replacement_failed;
#if defined(GOWN_TEST_TRAP_BYTES) || defined(GOWN_TEST_TRAP_GROWTH)
static uint8_t *watched;
#endif
#ifdef GOWN_TEST_TRAP_GROWTH
static uint64_t capacity;
static int growth_refused;
#endif

/* Supply slice bounds at runtime even when a caller has constant arguments. */
int64_t external_bound(int64_t n) { return n; }

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    if (getenv("GOWN_TEST_FAIL")) return NULL;
    if (getenv("GOWN_TEST_FAIL_REPLACE") && acquired == 2) {
        assert(n == 1 && width == 1);
        replacement_failed = 1;
        return NULL;
    }
#ifdef GOWN_TEST_RELOCATE
    assert(width && n <= SIZE_MAX / width);
    void *p = relocate(NULL, n * width);
#else
    void *p = calloc(n, width);
#endif
    if (getenv("GOWN_TEST_FAIL_REPLACE")) {
        if (!acquired) {
            assert(n == 1 && width == sizeof(struct old_item));
            original_slot = p;
        } else {
            assert(n == 1 && width == 1);
            original_data = p;
        }
    }
#ifdef GOWN_TEST_TRAP_BYTES
    assert(!watched && n == GOWN_TEST_TRAP_BYTES && width == 1);
    watched = p;
#endif
#ifdef GOWN_TEST_VOLUME
    if (p) requested += n * width;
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
    if (old && at && strtol(at, NULL, 10) == resized + 1) {
#ifdef GOWN_TEST_TRAP_GROWTH
        growth_refused = 1;
#endif
        return NULL;
    }
    int fresh = old == NULL;
#ifdef GOWN_TEST_RELOCATE
    void *p = relocate(old, size);
#else
    void *p = realloc(old, size);
#endif
    if (p) {
#ifdef GOWN_TEST_TRAP_GROWTH
        watched = p;
        capacity = size;
#endif
#ifdef GOWN_TEST_VOLUME
        requested += size;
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
    if (growth_refused) {
        /* Verify the old prefix before Gown releases the last owner. */
        for (uint64_t i = 0; i < capacity; ++i) printf("%d\n", watched[i]);
    }
    watched = NULL;
#endif
    released++;
#ifdef GOWN_TEST_RELOCATE
    free((Header *)p - 1);
#else
    free(p);
#endif
}

static void report(void) {
#ifdef GOWN_TEST_VOLUME
    printf("requested=%llu\n", (unsigned long long)requested);
#endif
    printf("acquired=%d released=%d resized=%d\n", acquired, released, resized);
}

_Noreturn void count_trap(void) {
    if (getenv("GOWN_TEST_FAIL_REPLACE")) {
        assert(replacement_failed && acquired == 2 && !released && !resized);
        struct old_item snapshot;
        memcpy(&snapshot, original_slot, sizeof snapshot);
        assert(snapshot.id == 1 && snapshot.len == 1 && snapshot.cap == 1);
        assert(snapshot.data == original_data && *original_data == 42);
        /* The test owns trap cleanup, outside the program's counters. */
        free(original_data);
        free(original_slot);
    }
#ifdef GOWN_TEST_TRAP_BYTES
    assert(watched && acquired == 1 && !released && !resized);
    for (int i = 0; i < GOWN_TEST_TRAP_BYTES; i++) printf("%d\n", watched[i]);
#elif defined(GOWN_TEST_TRAP_GROWTH)
    assert(!watched && acquired == released);
    assert(!acquired || growth_refused);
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
