#include <assert.h>
#include <stdint.h>

int64_t via_host(int64_t);
int64_t forwarded(int64_t, int64_t (*)(int64_t));
int64_t wide(uint32_t, int64_t (*)(uint32_t));
uint32_t narrow(int64_t, uint32_t (*)(int64_t));

static int calls;

int64_t host_inc(int64_t n) {
    return n + 1;
}

int64_t host_apply(int64_t n, int64_t (*callback)(int64_t)) {
    ++calls;
    return callback(n);
}

static int64_t negate(int64_t n) {
    return -n;
}

static int64_t zero_extend(uint32_t n) {
    return n;
}

static uint32_t truncate_word(int64_t n) {
    return (uint32_t)n;
}

int main(void) {
    assert(via_host(5) == 52 && calls == 4);
    assert(forwarded(-INT64_C(4294967297), negate) == INT64_C(4294967297));
    assert(calls == 5);
    assert(wide(UINT32_MAX, zero_extend) == INT64_C(4294967295));
    assert(narrow(INT64_C(4294967297), truncate_word) == 1);
    return 0;
}
