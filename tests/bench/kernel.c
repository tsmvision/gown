#include <stdint.h>
#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    for (int64_t i = 0; i < n; ++i) {
        x = x * 3 + i;
    }
    return x;
}
