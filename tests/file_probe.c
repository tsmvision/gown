/* Observe files and allocations without modifying any production program. */
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int opened, closed, allocated, released, reads, failed_read;
static FILE *active;

FILE *probe_fopen(const char *path, const char *mode) {
    assert(!active);
    reads = 0;
    active = fopen(path, mode);
    if (active) opened++;
    return active;
}

int probe_fgetc(FILE *f) {
    assert(active == f);
    if (reads == 3 && strcmp(getenv("GOWN_TEST_FAULT"), "read") == 0) {
        failed_read = 1;
        return EOF;
    }
    reads++;
    return fgetc(f);
}

int probe_ferror(FILE *f) {
    assert(active == f);
    return failed_read || ferror(f);
}

int probe_fclose(FILE *f) {
    assert(active == f);
    active = NULL;
    closed++;
    int result = fclose(f);
    if (reads > 3 && strcmp(getenv("GOWN_TEST_FAULT"), "close") == 0)
        return EOF;
    return result;
}

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    allocated++;
    return calloc(n, width);
}

void *gown_resize(void *p, uint64_t bytes) {
    if (!p) allocated++;
    return realloc(p, bytes);
}

void gown_release(void *p) {
    assert(p && released < allocated);
    released++;
    free(p);
}

int gown_test(void);

int main(void) {
    int result = gown_test();
    assert(!active && opened == 2 && closed == 2);
    assert(allocated == 1 && released == 1);
    return result;
}
