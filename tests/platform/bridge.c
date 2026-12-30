#include <assert.h>
#include <stdint.h>

int64_t gown_roundtrip(int64_t);
int64_t gown_copy(const int64_t *, int64_t *);
uint32_t gown_increment(const uint32_t *, uint32_t *);
uint32_t gown_local(uint32_t);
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

void host_copy(const int64_t *src, int64_t *dst) {
    *dst = *src;
}

void host_increment(const uint32_t *src, uint32_t *dst) {
    *dst = *src + UINT32_C(1);
}

_Bool gown_flag(_Bool, int64_t, uint32_t);
_Bool gown_nonzero(uint32_t);
static unsigned flag_calls;

_Bool host_select(_Bool enabled, _Bool negative, uint32_t tag) {
    ++flag_calls;
    return (enabled != negative) && tag != 1;
}

_Bool host_negative(int64_t value) {
    return value < 0;
}

int main(void) {
    const int64_t values[] = {INT64_MIN, -1, 0, INT64_MAX};
    const uint32_t tags[] = {0, 1, 2, UINT32_MAX};
    for (int enabled = 0; enabled < 2; ++enabled) {
        for (int i = 0; i < 4; ++i) {
            for (int j = 0; j < 4; ++j) {
                assert(gown_nonzero(tags[j]) == (tags[j] != 0));
                _Bool expected = (enabled != (values[i] < 0)) && tags[j] > 1;
                assert(gown_flag(enabled, values[i], tags[j]) == expected);
            }
        }
    }
    assert(flag_calls == 32);
    assert(gown_add(-2, 3) == 1);
    assert(gown_add(INT64_C(4294967296), 7) == INT64_C(4294967303));
    assert(gown_roundtrip(19) == 42);
    assert(observed == 42 && calls == 1);
    const int64_t wide = -INT64_C(4294967297);
    int64_t copy = 0;
    assert(gown_copy(&wide, &copy) == wide);
    assert(copy == wide + 1);

    // Select four-byte aligned elements with guard words on either side.
    _Alignas(8) uint32_t words[] = {11, UINT32_MAX, 22, 33, 44};
    assert(gown_increment(&words[1], &words[3]) == 0);
    assert(words[0] == 11 && words[1] == UINT32_MAX && words[2] == 22);
    assert(words[3] == 0 && words[4] == 44);
    assert(gown_local(41) == 42);
    return 0;
}
