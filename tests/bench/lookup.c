#include <stdint.h>
#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    int64_t a[128], total = 0;
    for (int64_t i = 0; i < 128; ++i)
        a[i] = i / 4 - 16;
    for (int64_t i = 0; i < n; ++i) {
        x = 3 * x + i;
        int64_t key = x % 19, lo = 0, hi = 128;
        while (lo < hi) {
            int64_t mid = lo + (hi - lo) / 2;
            if (a[mid] < key)
                lo = mid + 1;
            else
                hi = mid;
        }
        total = total * 3 + 2 * lo;
        if (lo < 128 && a[lo] == key)
            ++total;
    }
    return total;
}
