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

uint32_t mixed_direct(int64_t, uint32_t, uint32_t (*)(int64_t, uint32_t));
int64_t mixed_forward(uint32_t, int64_t, int64_t (*)(uint32_t, int64_t));
int64_t mixed_literal(uint32_t, int64_t);

int64_t host_binary(uint32_t a, int64_t b, int64_t (*f)(uint32_t, int64_t)) {
    ++calls;
    return f(a, b);
}

static uint32_t step_word(int64_t a, uint32_t b) {
    ++calls;
    assert(a == -INT64_C(4294967297));
    return b + 1;
}

static int64_t combine(uint32_t a, int64_t b) {
    ++calls;
    return b - a;
}

int main(void) {
    assert(via_host(5) == 52 && calls == 4);
    assert(forwarded(-INT64_C(4294967297), negate) == INT64_C(4294967297));
    assert(calls == 5);
    assert(wide(UINT32_MAX, zero_extend) == INT64_C(4294967295));
    assert(narrow(INT64_C(4294967297), truncate_word) == 1);
    calls = 0;
    assert(mixed_direct(-INT64_C(4294967297), UINT32_MAX, step_word) == 0);
    assert(calls == 1);
    assert(mixed_forward(UINT32_MAX, -2, combine) == -INT64_C(4294967297));
    assert(calls == 3);
    assert(mixed_literal(UINT32_MAX, INT64_C(4294967297)) == INT64_C(4294967296));
    assert(mixed_literal(1, -3) == -3);
    assert(calls == 5);
    return 0;
}
