#include <stdint.h>
#ifdef __cplusplus
extern "C" int64_t cpp_kernel(const int64_t (*values)[4096])
#else
int64_t c_kernel(const int64_t (*values)[4096])
#endif
{
    int64_t total = 0;
    for (int i = 0; i < 4096; ++i)
        total += (*values)[i];
    return total;
}
