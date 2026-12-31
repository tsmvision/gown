#include "native.h"
#include <assert.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct gown_r0_Packet Packet;
_Static_assert(sizeof(Packet) == 24, "packet size");
_Static_assert(_Alignof(Packet) == 8, "packet alignment");
_Static_assert(offsetof(Packet, field_Tag) == 0, "tag offset");
_Static_assert(offsetof(Packet, field_Amount) == 8, "amount offset");
_Static_assert(offsetof(Packet, field_Count) == 16, "count offset");

static int allocations, releases;

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    void *p = calloc(n, width);
    if (p) ++allocations;
    return p;
}

void *gown_resize(void *p, uint64_t size) {
    int fresh = !p;
    void *next = realloc(p, size);
    if (fresh && next) ++allocations;
    return next;
}

void gown_release(void *p) {
    assert(p && allocations > releases);
    ++releases;
    free(p);
}

int64_t host_adjust(Packet *p, int64_t (*apply)(int64_t)) {
    assert(p->field_Tag == 7 && p->field_Count == 3);
    p->field_Tag = 9;
    p->field_Amount = apply(p->field_Amount);
    ++p->field_Count;
    return p->field_Amount;
}

static int64_t twice(int64_t n) { return n * 2; }

int main(void) {
    Packet rows[] = {{0, 10, 0}, {7, 21, 3}, {0, 20, 0}};
    assert(gown_amount(&rows[1]) == 21);
    assert(gown_update(&rows[1], twice) == 42);
    assert(rows[1].field_Amount == 42 && rows[1].field_Count == 4);
    assert(rows[0].field_Amount == 10 && rows[2].field_Amount == 20);
    assert(gown_roundtrip(INT64_C(4294967296)) == INT64_C(4294967297));
    assert(allocations == 1 && releases == 1);
    const uint32_t input[3] = {1, 41, UINT32_MAX};
    uint32_t output[3] = {0};
    assert(gown_words(&input, &output));
    assert(output[0] == 1 && output[1] == 42 && output[2] == UINT32_MAX);
    puts("offsets=0,8,16 size=24 amount=42 callbacks=2 allocations=1 releases=1");
    return 0;
}
