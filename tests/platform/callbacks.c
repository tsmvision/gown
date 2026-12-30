#include <assert.h>
#include <stdint.h>

int64_t classify(uint32_t, int64_t);
_Bool choose_flag(_Bool, uint32_t, int64_t);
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

void notify(uint32_t (*read)(void), void (*report)(int64_t, uint32_t), void (*done)(void));
void events_via_host(void (*done)(void));

static uint32_t read_word(void) {
    assert(calls == 0);
    ++calls;
    return UINT32_MAX;
}

static void report(int64_t code, uint32_t word) {
    assert(calls == 1 && code == -INT64_C(4294967297) && word == UINT32_MAX);
    ++calls;
}

void host_done(void) {
    ++calls;
}

void host_observe(uint32_t value) {
    assert(calls == 0 && value == UINT32_MAX);
    ++calls;
}

void host_run(uint32_t (*read)(void), void (*emit)(uint32_t), void (*done)(void)) {
    emit(read());
    assert(calls == 1);
    done();
    assert(calls == 2);
}

typedef int64_t (*combine_fn)(uint32_t, int64_t, uint32_t, int64_t);
int64_t packet_event(combine_fn, void (*)(int64_t, uint32_t, int64_t));
int64_t via_packet(void);

static int64_t packet_value(uint32_t a, int64_t b, uint32_t c, int64_t d) {
    assert(calls == 0 && a == UINT32_MAX && b == -INT64_C(4294967297));
    assert(c == 7 && d == INT64_C(8589934595));
    ++calls;
    return -INT64_C(4294967299);
}

static void packet_report(int64_t value, uint32_t tag, int64_t last) {
    assert(calls == 1 && value == -INT64_C(4294967299));
    assert(tag == UINT32_MAX && last == -INT64_C(8589934593));
    ++calls;
}

int64_t host_packet(combine_fn f) {
    ++calls;
    return f(UINT32_MAX, -INT64_C(4294967297), 7, INT64_C(8589934595));
}

typedef int64_t (*wide_fn)(uint32_t, int64_t, uint32_t, int64_t,
                           uint32_t, int64_t, uint32_t, int64_t);
int64_t wide_event(wide_fn);
int64_t via_wide(void);

static int64_t verify_wide(uint32_t a, int64_t b, uint32_t c, int64_t d,
                           uint32_t e, int64_t f, uint32_t g, int64_t h) {
    assert(calls == 0 && a == UINT32_MAX && b == -INT64_C(4294967297));
    assert(c == 7 && d == INT64_C(8589934595));
    assert(e == UINT32_C(2147483648) && f == -INT64_C(8589934593));
    assert(g == 11 && h == INT64_C(17179869191));
    ++calls;
    return -INT64_C(17179869193);
}

int64_t host_wide(wide_fn f) {
    assert(calls == 1);
    ++calls;
    return f(UINT32_MAX, -INT64_C(4294967297), 7, INT64_C(8589934595),
             UINT32_C(2147483648), -INT64_C(8589934593), 11, INT64_C(17179869191));
}

typedef _Bool (*predicate_fn)(uint32_t, int64_t);
_Bool test_flag(predicate_fn, uint32_t, int64_t);
_Bool forward_predicate(uint32_t, int64_t, predicate_fn);
_Bool literal_predicate(uint32_t, int64_t);
_Bool imported_predicate(uint32_t, int64_t);

static unsigned host_calls, predicate_calls;

_Bool host_predicate(uint32_t tag, int64_t delta, predicate_fn test) {
    ++host_calls;
    return test(tag, delta);
}

_Bool host_is_negative(uint32_t tag, int64_t delta) {
    ++predicate_calls;
    return tag != 0 && delta < 0;
}

typedef int64_t (*select_fn)(_Bool, uint32_t, _Bool, int64_t);
int64_t selected(select_fn, _Bool, uint32_t, _Bool, int64_t);
int64_t via_selected(_Bool, uint32_t, _Bool, int64_t);
int64_t via_literal(_Bool, uint32_t, _Bool, int64_t);

static unsigned selected_calls, selector_calls;

static int64_t selector(_Bool a, uint32_t tag, _Bool b, int64_t value) {
    ++selector_calls;
    return !a && b ? value : (int64_t)tag;
}

int64_t host_select(select_fn f, _Bool a, uint32_t tag, _Bool b, int64_t value) {
    ++selected_calls;
    return f(a, tag, b, value);
}

int main(void) {
    const uint32_t tags[] = {0, 1, UINT32_MAX};
    const int64_t deltas[] = {INT64_MIN, -INT64_C(4294967296), -1, 0, INT64_MAX};
    for (unsigned i = 0; i < 3; ++i) {
        for (unsigned j = 0; j < 5; ++j) {
            uint32_t tag = tags[i];
            int64_t delta = deltas[j];
            for (unsigned bits = 0; bits < 4; ++bits) {
                _Bool a = bits & 1;
                _Bool b = bits & 2;
                assert(selected(selector, a, tag, b, delta) == (!a && b ? delta : (int64_t)tag));
                assert(via_selected(a, tag, b, delta) == (a != b ? delta : (int64_t)tag));
                assert(via_literal(a, tag, b, delta) == (a && !b ? delta : (int64_t)tag));
            }
            _Bool expected = tag != 0 && delta < 0;
            assert(test_flag(host_is_negative, tag, delta) == expected);
            assert(forward_predicate(tag, delta, host_is_negative) == expected);
            assert(imported_predicate(tag, delta) == expected);
            assert(literal_predicate(tag, delta) == (tag == UINT32_MAX && delta < -INT64_C(4294967296)));
        }
    }
    assert(selected_calls == 120 && selector_calls == 60);
    assert(host_calls == 45 && predicate_calls == 45);
    assert(choose_flag(1, UINT32_MAX, INT64_MIN));
    assert(!choose_flag(0, UINT32_MAX, INT64_MIN));
    assert(!choose_flag(1, UINT32_MAX, -INT64_C(4294967296)));
    assert(!choose_flag(1, INT32_MAX, INT64_MIN));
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
    calls = 0;
    notify(read_word, report, host_done);
    assert(calls == 3);
    calls = 0;
    events_via_host(host_done);
    assert(calls == 3);
    calls = 0;
    assert(packet_event(packet_value, packet_report) == -INT64_C(4294967299));
    assert(calls == 2);
    assert(via_packet() == INT64_C(8589934663));
    assert(classify(UINT32_MAX, INT64_MIN) == INT64_MIN);
    assert(classify(INT32_MAX, INT64_MIN) == INT64_C(4294967297));
    assert(classify(UINT32_C(2147483648), -INT64_C(4294967297)) == -INT64_C(4294967297));
    assert(classify(UINT32_MAX, -INT64_C(4294967296)) == INT64_C(4294967297));
    assert(classify(UINT32_MAX, INT64_C(4294967299)) == INT64_C(4294967297));
    assert(calls == 3);
    calls = 0;
    assert(wide_event(verify_wide) == -INT64_C(17179869193));
    assert(via_wide() == INT64_C(126701535389));
    assert(calls == 2);
    return 0;
}
