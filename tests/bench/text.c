#include <stdint.h>

static const char text[] = "λac/λaλac/猫/λac/λab/한글/λac/λac/λa猫/λac/λac/λab/é/λac/λaλac/🙂/λa";
static const char part[] = "λab";
enum { LENGTH = sizeof(text) - 1, SIZE = sizeof(part) - 1 };

static int64_t find(int64_t start) {
    for (int64_t pos = start; pos <= LENGTH - SIZE; ++pos) {
        int j = 0;
        while (j < SIZE && text[pos + j] == part[j])
            ++j;
        if (j == SIZE)
            return pos;
    }
    return -1;
}

#ifdef __cplusplus
extern "C" int64_t cpp_kernel(int64_t x, int64_t n)
#else
int64_t c_kernel(int64_t x, int64_t n)
#endif
{
    int64_t total = 0;
    for (int64_t i = 0; i < n; ++i) {
        x = 3 * x + i;
        int64_t start = x % (LENGTH + 1);
        total = 3 * total + find(start < 0 ? -start : start);
    }
    return total;
}
