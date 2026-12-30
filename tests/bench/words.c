#include <stdint.h>
#include <stdlib.h>

#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    uint8_t *packet = (uint8_t *)calloc(512, 1);
    if (!packet)
        abort();
    int64_t total = 0;
    for (int64_t i = 0; i < n; ++i) {
        int64_t pos = x % 509;
        if (pos < 0) pos = -pos;
        uint32_t word = (uint32_t)x;
        uint8_t *dst = packet + pos;
        const uint8_t *src = packet + i % 509;
        uint32_t decoded;
        if (i % 2 == 0) {
            dst[0] = (uint8_t)word;
            dst[1] = (uint8_t)(word >> 8);
            dst[2] = (uint8_t)(word >> 16);
            dst[3] = (uint8_t)(word >> 24);
            decoded = ((uint32_t)src[0] << 24) | ((uint32_t)src[1] << 16) |
                      ((uint32_t)src[2] << 8) | src[3];
        } else {
            dst[0] = (uint8_t)(word >> 24);
            dst[1] = (uint8_t)(word >> 16);
            dst[2] = (uint8_t)(word >> 8);
            dst[3] = (uint8_t)word;
            decoded = ((uint32_t)src[3] << 24) | ((uint32_t)src[2] << 16) |
                      ((uint32_t)src[1] << 8) | src[0];
        }
        total = total * 3 + decoded;
        x = x * 3 + i;
    }
    for (int j = 0; j < 512; ++j)
        total = total * 3 + packet[j];
    free(packet);
    return total;
}
