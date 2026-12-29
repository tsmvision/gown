#include <stdint.h>

#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    int64_t left[64] = {0}, right[64] = {0}, sum = 0;
    for (int64_t batch = 0; batch < n; ++batch) {
        for (int64_t i = 0; i < 64; ++i) {
            x = x * 3 + i;
            left[i] = x;
            x = x * 5 - i;
            right[i] = x;
        }
        for (int64_t row = 0; row < 8; ++row) {
            for (int64_t col = 0; col < 8; ++col) {
                int64_t cell = 0;
                for (int64_t k = 0; k < 8; ++k)
                    cell += left[row * 8 + k] * right[k * 8 + col];
                sum += cell * (row * 8 + col + 1);
            }
        }
    }
    return sum;
}
