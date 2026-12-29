#include <assert.h>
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

struct Packet *next_packet(struct Packet *);
struct Words *next_words(struct Words *);
int64_t gown_adjust(struct Packet *);
uint32_t gown_local_packet(uint32_t);
void gown_words(struct Words *, const struct Words *);

void host_adjust(struct Packet *p) {
    assert(p->tag == UINT32_MAX);
    assert(p->delta == -INT64_C(4294967296));
    assert(p->count == 0);
    p->count = 42;
    p->delta--;
}

int main(void) {
    struct Packet packets[] = {
        {1, -2, 3}, {UINT32_MAX, -INT64_C(4294967298), UINT32_MAX}, {4, -5, 6}
    };
    assert(next_packet(packets) == &packets[1]);
    assert(gown_adjust(&packets[1]) == -INT64_C(4294967297));
    assert(packets[1].tag == UINT32_MAX && packets[1].count == 42);
    assert(packets[0].tag == 1 && packets[0].delta == -2 && packets[0].count == 3);
    assert(packets[2].tag == 4 && packets[2].delta == -5 && packets[2].count == 6);
    assert(gown_local_packet(UINT32_MAX) == 42);

    _Alignas(8) struct Words words[] = {
        {11, 12, 13}, {0, 0, 0}, {21, 22, 23}, {31, UINT32_MAX, 33}
    };
    assert((uintptr_t)&words[1] % 8 == 4 && (uintptr_t)&words[3] % 8 == 4);
    assert(next_words(words) == &words[1]);
    gown_words(&words[1], &words[3]);
    assert(words[1].first == 31 && words[1].second == 0 && words[1].third == 33);
    assert(words[0].third == 13 && words[2].first == 21);
    assert(words[3].second == UINT32_MAX);
    return 0;
}
