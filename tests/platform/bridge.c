#include <assert.h>
#include <stdint.h>

int64_t gown_roundtrip(int64_t);
int64_t gown_add(int64_t, int64_t);
static int calls;
static int64_t observed;

int64_t host_double(int64_t x) {
    calls++;
    return x * 2;
}

void host_record(int64_t x) {
    observed = x;
}

int main(void) {
    assert(gown_add(-2, 3) == 1);
    assert(gown_add(INT64_C(4294967296), 7) == INT64_C(4294967303));
    assert(gown_roundtrip(19) == 42);
    assert(observed == 42 && calls == 1);
    return 0;
}
