#include <stdint.h>
#include <stdlib.h>

#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    int64_t total = 0;
    for (int64_t i = 0; i < n; ++i) {
        int64_t *values = (int64_t *)calloc(128, sizeof(int64_t));
        if (!values)
            abort();
        x = 3 * x + i;
        int64_t index = x % 128;
        values[index < 0 ? -index : index] = x;
        total = 3 * total + values[i % 128];
        free(values);
    }
    return total;
}
