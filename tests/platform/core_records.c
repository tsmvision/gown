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
