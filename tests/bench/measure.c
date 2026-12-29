#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

typedef int64_t kernel(int64_t, int64_t);
extern kernel gown_kernel, c_kernel, cpp_kernel, rust_kernel;

static int64_t nanos(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) exit(2);
    return INT64_C(1000000000) * t.tv_sec + t.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc != 4) return 2;
    int64_t n = strtoll(argv[1], NULL, 10);
    int64_t x = strtoll(argv[2], NULL, 10);
    kernel *variants[] = {gown_kernel, c_kernel, cpp_kernel, rust_kernel};
    for (const char *p = argv[3]; *p; ++p) {
        int k = *p - '0';
        if (k < 0 || k > 3) return 2;
        int64_t begin = nanos();
        int64_t result = variants[k](x, n);
        int64_t elapsed = nanos() - begin;
        printf("%d,%" PRId64 ",%" PRId64 "\n", k, result, elapsed);
    }
    return 0;
}
