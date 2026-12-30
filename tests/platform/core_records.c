#include "mixed.h"

int64_t alter_packet(struct Packet *, int64_t (*)(int64_t, uint32_t));
void copy_record(struct Words *, const struct Words *);

static int64_t adjust(int64_t delta, uint32_t count) {
    return delta - 1 + count;
}

int64_t probe_packet(struct Packet *p) {
    return alter_packet(p, adjust);
}

uint32_t probe_local(uint32_t tag) {
    struct Packet p;
    p.tag = tag;
    p.delta = -INT64_C(4294967298);
    p.count = UINT32_MAX;
    int64_t result = probe_packet(&p);
    if (p.tag != tag || p.delta != result)
        return 17;
    return p.count;
}

void probe_words(struct Words *dst, const struct Words *src) {
    copy_record(dst, src);
}

_Bool choose_flag(_Bool, uint32_t, int64_t);

uint32_t probe_flag(uint32_t enabled, uint32_t tag, int64_t delta) {
    return choose_flag(enabled != 0, tag, delta) ? UINT32_MAX : 0;
}

_Bool test_flag(_Bool (*)(uint32_t, int64_t), uint32_t, int64_t);

_Bool probe_test(uint32_t tag, int64_t delta) {
    return tag >= UINT32_C(2147483648) && delta < -INT64_C(4294967296);
}

uint32_t probe_predicate(uint32_t tag, int64_t delta) {
    return test_flag(probe_test, tag, delta) ? UINT32_MAX : 0;
}

uint32_t probe_compose(_Bool first, uint32_t tag, int64_t delta, _Bool second) {
    if (delta != -INT64_C(4294967297))
        return 0;
    return tag + first + 2u * second;
}

uint32_t probe_select(uint32_t (*f)(_Bool, uint32_t, int64_t, _Bool),
                      _Bool first, uint32_t tag, _Bool second) {
    return f(first, tag, -INT64_C(4294967297), second);
}

uint32_t probe_wide_compose(_Bool first, _Bool second, int64_t delta, _Bool third,
                            uint32_t tag, _Bool fourth, int64_t offset, uint32_t mark) {
    if (delta != -INT64_C(4294967297) || offset != INT64_C(8589934595) || mark != UINT32_MAX)
        return 0;
    return tag + first + 2u * second + 4u * third + 8u * fourth;
}

uint32_t probe_wide_select(uint32_t (*f)(_Bool, _Bool, int64_t, _Bool, uint32_t,
                                         _Bool, int64_t, uint32_t),
                           _Bool first, uint32_t tag, _Bool second) {
    return f(first, second, -INT64_C(4294967297), tag < UINT32_C(2147483648), tag,
             tag % 2 == 1, INT64_C(8589934595), UINT32_MAX);
}
