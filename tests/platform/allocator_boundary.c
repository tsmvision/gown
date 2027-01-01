#include "allocator_boundary.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Every successful resize moves to fresh storage. A failed one keeps
   the original live and untouched until the program releases it. */
static unsigned fail_at, attempts, acquired, resized, released;
static uint8_t *live;
static size_t capacity;

static void prefix(const uint8_t *p, size_t n) {
    assert(p == live && p != NULL);
    for (size_t i = 0; i < n; ++i) assert(p[i] == 41 + i);
}

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    assert(!live && n == 1 && width == 1 && !attempts);
    if (++attempts == fail_at) return NULL;
    live = calloc(1, 1);
    assert(live);
    capacity = 1;
    ++acquired;
    return live;
}

void *gown_resize(void *old, uint64_t size) {
    prefix(old, capacity);
    assert(size == 2 * capacity + 1);
    if (++attempts == fail_at) return NULL;
    uint8_t *fresh = malloc((size_t)size);
    assert(fresh);
    memcpy(fresh, old, capacity);
    free(old);
    live = fresh;
    capacity = (size_t)size;
    ++resized;
    return fresh;
}

void gown_release(void *p) {
    prefix(p, fail_at ? capacity : 4);
    assert(!released && acquired == 1);
    ++released;
    free(p);
    live = NULL;
}

static void report(void) {
    assert(!live && acquired == released);
    printf("acquired=%u resized=%u released=%u\n", acquired, resized, released);
}

_Noreturn void allocator_trap(void) {
    assert(fail_at && attempts == fail_at);
    report();
    exit(77);
}

int main(int argc, char **argv) {
    assert(argc == 2);
    fail_at = (unsigned)strtoul(argv[1], NULL, 10);
    int64_t result = gown_buffer(41);
    assert(!fail_at && result == 170 && attempts == 3);
    report();
    return 0;
}
