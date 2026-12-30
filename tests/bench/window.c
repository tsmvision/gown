#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    int64_t *src = (int64_t *)calloc(512, sizeof(int64_t));
    int64_t *dst = (int64_t *)calloc(512, sizeof(int64_t));
    if (!src || !dst)
        abort();
    for (int64_t j = 0; j < 512; j += 2)
        src[j] = x + j;
    int64_t total = 0;
    for (int64_t i = 0; i < n; ++i) {
        int64_t left = x % 257;
        if (left < 0) left = -left;
        int64_t width = (x / 257) % 257;
        if (width < 0) width = -width;
        int64_t right = i % 257;
        if (width)
            memcpy(dst + right, src + left, (size_t)width * sizeof(int64_t));
        total = total * 3 + dst[right + 127] + width;
        x = x * 3 + i;
    }
    for (int j = 0; j < 512; ++j)
        total = 3 * total + dst[j];
    free(dst);
    free(src);
    return total;
}
