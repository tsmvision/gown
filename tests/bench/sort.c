#include <stdint.h>
#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    int64_t a[32] = {0}, sum = 0;
    for (int64_t batch = 0; batch < n; ++batch) {
        for (int64_t i = 0; i < 32; ++i) {
            x = x * 3 + i;
            a[i] = x;
        }
        for (int64_t i = 1; i < 32; ++i) {
            int64_t key = a[i], j = i;
            while (j > 0 && a[j - 1] > key) {
                a[j] = a[j - 1];
                --j;
            }
            a[j] = key;
        }
        for (int64_t i = 0; i < 32; ++i) {
            sum += a[i] * (i + 1);
        }
    }
    return sum;
}
