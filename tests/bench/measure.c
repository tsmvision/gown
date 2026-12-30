#if defined(__APPLE__)
#define _DARWIN_C_SOURCE
#else
#define _POSIX_C_SOURCE 200809L
#endif
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <time.h>

#ifdef ARRAY_SUM
typedef int64_t kernel(const int64_t (*)[4096]);
#elif defined(RECORD)
#include "../platform/mixed.h"
typedef int64_t kernel(const struct Packet *);
#else
typedef int64_t kernel(int64_t, int64_t);
#endif
extern kernel gown_kernel, c_kernel, cpp_kernel, rust_kernel;

static int64_t nanos(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) exit(2);
    return INT64_C(1000000000) * t.tv_sec + t.tv_nsec;
}

int main(int argc, char **argv) {
    int report_peak = argc == 5 && strcmp(argv[4], "--peak-rss") == 0;
    if (argc != 4 && !report_peak) return 2;
    if (report_peak && strlen(argv[3]) != 1) return 2;
    int64_t n = strtoll(argv[1], NULL, 10);
    int64_t x = strtoll(argv[2], NULL, 10);
#ifdef ARRAY_SUM
    // Generate the common input once, outside the timer. Compile with -fwrapv.
    int64_t values[4096];
    for (int i = 0; i < 4096; ++i) {
        x = 3 * x + i;
        values[i] = x;
    }
#elif defined(RECORD)
    struct Packet packets[256];
    for (int i = 0; i < 256; ++i) {
        x = 3 * x + i;
        packets[i].tag = (uint32_t)x;
        packets[i].delta = x;
        packets[i].count = (uint32_t)((uint64_t)x >> 32);
    }
#endif
    kernel *variants[] = {gown_kernel, c_kernel, cpp_kernel, rust_kernel};
    for (const char *p = argv[3]; *p; ++p) {
        int k = *p - '0';
        if (k < 0 || k > 3) return 2;
        int64_t begin = nanos();
#ifdef ARRAY_SUM
        int64_t result = 0;
        for (int64_t i = 0; i < n; ++i)
            result += variants[k](&values);
#elif defined(RECORD)
        int64_t result = 0;
        for (int64_t i = 0; i < n; ++i)
            result = 3 * result + variants[k](&packets[i % 256]);
#else
        int64_t result = variants[k](x, n);
#endif
        int64_t sample = nanos() - begin;
        if (report_peak) {
            struct rusage usage;
            if (getrusage(RUSAGE_SELF, &usage) != 0) return 2;
#if defined(__APPLE__)
            sample = usage.ru_maxrss;
#elif defined(__linux__)
            sample = (int64_t)usage.ru_maxrss * 1024;
#else
            return 2;
#endif
            if (sample <= 0) return 2;
        }
        printf("%d,%" PRId64 ",%" PRId64 "\n", k, result, sample);
    }
    return 0;
}
