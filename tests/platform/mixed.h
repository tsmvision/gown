#ifndef GOWN_TEST_MIXED_H
#define GOWN_TEST_MIXED_H

#include <stddef.h>
#include <stdint.h>

struct Packet {
    uint32_t tag;
    int64_t delta;
    uint32_t count;
};

struct Words {
    uint32_t first, second, third;
};

_Static_assert(offsetof(struct Packet, tag) == 0, "tag offset");
_Static_assert(offsetof(struct Packet, delta) == 8, "padding before delta");
_Static_assert(offsetof(struct Packet, count) == 16, "count offset");
_Static_assert(_Alignof(struct Packet) == 8, "mixed alignment");
_Static_assert(sizeof(struct Packet) == 24, "mixed stride includes tail padding");
_Static_assert(_Alignof(struct Words) == 4, "word alignment");
_Static_assert(sizeof(struct Words) == 12, "word stride");

#endif
