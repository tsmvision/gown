#include "../platform/mixed.h"

#ifdef __cplusplus
extern "C" int64_t cpp_kernel(const struct Packet *p)
#else
int64_t c_kernel(const struct Packet *p)
#endif
{
    uint32_t mixed = p->tag * 3u + p->count;
    return p->delta + (int64_t)mixed;
}
