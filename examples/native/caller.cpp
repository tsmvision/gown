// The callback round trip follows the function pointer example in
// go1.27.5 src/cmd/cgo/doc.go. Gown supplies the typed C declarations.
#include "native.h"
#include "native.h"
#include <assert.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>

using Packet = gown_r0_Packet;
static_assert(sizeof(Packet) == 24 && alignof(Packet) == 8);
static_assert(offsetof(Packet, field_Tag) == 0 && sizeof(Packet::field_Tag) == 4);
static_assert(offsetof(Packet, field_Amount) == 8 && sizeof(Packet::field_Amount) == 8);
static_assert(offsetof(Packet, field_Count) == 16 && sizeof(Packet::field_Count) == 4);

static int calls, allocations, releases;

extern "C" void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    void *p = calloc(n, width);
    if (p) ++allocations;
    return p;
}

extern "C" void *gown_resize(void *p, uint64_t size) {
    bool fresh = p == nullptr;
    void *next = realloc(p, size);
    if (fresh && next) ++allocations;
    return next;
}

extern "C" void gown_release(void *p) {
    assert(p && releases < allocations);
    ++releases;
    free(p);
}

extern "C" int64_t host_adjust(Packet *p, int64_t (*apply)(int64_t)) {
    assert(p->field_Tag == 7 && p->field_Count == 3);
    ++calls;
    p->field_Tag = 9;
    ++p->field_Count;
    p->field_Amount = apply(p->field_Amount);
    return p->field_Amount;
}

extern "C" int64_t plus_one(int64_t value) {
    assert(value == -INT64_C(4294967297));
    return value + 1;
}

int main() {
    Packet rows[] = {{0, INT64_MIN, 0}, {7, -INT64_C(4294967297), 3}, {0, INT64_MAX, 0}};
    assert(gown_amount(&rows[0]) == INT64_MIN && gown_amount(&rows[2]) == INT64_MAX);
    assert(gown_update(&rows[1], plus_one) == -INT64_C(4294967296));
    assert(rows[1].field_Tag == 9 && rows[1].field_Count == 4);
    assert(rows[0].field_Amount == INT64_MIN && rows[2].field_Amount == INT64_MAX);
    assert(gown_roundtrip(INT64_C(4294967296)) == INT64_C(4294967297));
    assert(calls == 2 && allocations == 1 && releases == 1);
    const uint32_t input[3] = {UINT32_MAX, 41, 0};
    uint32_t output[3] = {};
    assert(gown_words(&input, &output));
    assert(output[0] == UINT32_MAX && output[1] == 42 && output[2] == 0);
    puts("C++17 size=24 signed=64 unsigned=32 callbacks=2 allocations=1 releases=1");
}
