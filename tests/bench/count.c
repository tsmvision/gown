/* Link only with separately instrumented, optimized kernels. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <inttypes.h>

typedef int64_t kernel(int64_t, int64_t);
extern kernel gown_kernel, c_kernel, cpp_kernel, rust_kernel;

static int64_t acquired, released;
void bench_acquire(void) {
#ifdef BUFFER_PAIR
    if (released || acquired == 2) abort();
#else
    if (acquired != released) abort();
#endif
    ++acquired;
}
void bench_release(void) {
#ifdef BUFFER_PAIR
    if (acquired != 2 || released == 2) abort();
#else
    if (acquired != released + 1) abort();
#endif
    ++released;
}
int main(int argc, char **argv) {
    if (argc != 3) return 2;
    int64_t n = strtoll(argv[1], NULL, 10);
    int64_t seed = strtoll(argv[2], NULL, 10);
    kernel *variants[] = {gown_kernel, c_kernel, cpp_kernel, rust_kernel};
    for (int k = 0; k < 4; ++k) {
        acquired = released = 0;
        int64_t result = variants[k](seed, n);
        printf("%d,%" PRId64 ",%" PRId64 ",%" PRId64 "\n", k, result, acquired, released);
    }
    return 0;
}
