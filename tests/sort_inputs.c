/* Compare the public Gown sorts with qsort and count calls across the ABI. */
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void sort_inputs(int64_t, int64_t, int64_t (*)(int64_t),
                 int64_t (*)(int64_t, int64_t), void (*)(int64_t, int64_t));

enum { LIMIT = 4097 };
static int64_t input[LIMIT], expected[LIMIT], length, reported, comparisons;
static int shape, mode, acquired, released;
static int64_t writes;

void sort_write(void) { ++writes; }

static void require(int pass, const char *reason) {
    if (!pass) {
        fprintf(stderr, "n=%" PRId64 " shape=%d mode=%d item=%" PRId64 " %s\n",
                length, shape, mode, reported, reason);
        exit(1);
    }
}

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    require(n == (uint64_t)length && width == sizeof(int64_t), "unexpected size");
    require(++acquired == 1, "extra allocation");
    return calloc(n, width);
}

void *gown_resize(void *storage, uint64_t bytes) {
    (void)storage;
    (void)bytes;
    require(0, "unexpected resize");
    return NULL;
}

void gown_release(void *storage) {
    require(storage && ++released == acquired, "unexpected release");
    free(storage);
}

static int64_t read_item(int64_t index) {
    require(index >= 0 && index < length, "invalid input index");
    return input[index];
}

static void report(int64_t index, int64_t value) {
    require(index == reported && index < length, "invalid output index");
    require(value == expected[index], "wrong output value");
    ++reported;
}

static int reference(const void *left, const void *right) {
    int64_t a = *(const int64_t *)left, b = *(const int64_t *)right;
    int result = (a > b) - (a < b);
    return mode == 2 ? -result : result;
}

static int64_t compare(int64_t a, int64_t b) {
    ++comparisons;
    if (a == b) return 0;
    return (a < b) == (mode != 2) ? -17 : 29;
}

static void fill(void) {
    uint32_t state = 713;
    for (int64_t i = 0; i < length; ++i) {
        state = state * 1664525u + 1013904223u;
        switch (shape) {
            case 0: input[i] = i; break;
            case 1: input[i] = -i; break;
            case 2: input[i] = INT64_MIN; break;
            case 3: input[i] = state % 11; break;
            case 4: input[i] = i % 2 ? INT64_MAX : INT64_MIN; break;
            default: input[i] = (int64_t)state - INT64_C(2147483648); break;
        }
    }
}

int main(void) {
    const int sizes[] = {0, 1, 2, 15, 16, 17, 31, 32, 33, 257, 1024, LIMIT};
    int cases = 0;
    int64_t reverse = 0, heap_writes = 0, stable_writes = 0;
    for (size_t k = 0; k < sizeof sizes / sizeof sizes[0]; ++k) {
        length = sizes[k];
        int levels = 0;
        for (int64_t m = length; m; m /= 2) ++levels;
        for (shape = 0; shape < 6; ++shape) {
            fill();
            for (mode = 0; mode < 4; ++mode) {
                memcpy(expected, input, length * sizeof *expected);
                qsort(expected, length, sizeof *expected, reference);
                int ordered = !memcmp(input, expected, length * sizeof *expected);
                acquired = released = 0;
                comparisons = reported = writes = 0;
                sort_inputs(length, mode, read_item, compare, report);
                require(reported == length, "incomplete output");
                require(acquired == (length != 0) && released == acquired, "lifetime");
                require(comparisons <= 3 * length * levels, "comparison limit exceeded");
                if (!mode) require(!comparisons, "unexpected callback");
                if (mode && ordered)
                    require(comparisons == (length ? length - 1 : 0), "ordered path");
                if (MEASURE && mode != 3)
                    require(writes <= 3 * length * levels, "element write limit exceeded");
                if (MEASURE && ordered) require(!writes, "ordered input rewritten");
                if (MEASURE && !ordered) require(writes > 0, "missing write probes");
                if (length == LIMIT && shape == 1) {
                    if (mode == 1) {
                        reverse = comparisons;
                        heap_writes = writes;
                    }
                    if (mode == 3) stable_writes = writes;
                }
                ++cases;
            }
        }
    }
    if (MEASURE)
        printf("%d reversed elements, %" PRId64 " heap writes, %" PRId64 " stable writes\n",
               LIMIT, heap_writes, stable_writes);
    else
        printf("%d sorts matched qsort, %" PRId64 " comparisons on %d reversed elements\n",
               cases, reverse, LIMIT);
    return 0;
}
