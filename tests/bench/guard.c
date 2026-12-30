#include <stdint.h>
#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    int64_t hits[64] = {0}, total = 0;
    for (int64_t i = 0; i < n; ++i) {
        int64_t index = x % 97;
        total = 3 * total;
        if (index >= 0 && index < 64 && hits[index] < 4096) {
            ++hits[index];
            total += hits[index];
        }
        x = 3 * x + i;
    }
    return total;
}
