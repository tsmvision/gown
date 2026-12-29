#include <assert.h>
#include <stddef.h>
#include <stdint.h>

struct Pair {
    int64_t first;
    int64_t second;
};

_Static_assert(sizeof(struct Pair) == 16, "expected two 64-bit fields");
_Static_assert(_Alignof(struct Pair) == 8, "expected eight-byte alignment");
_Static_assert(offsetof(struct Pair, first) == 0, "wrong first offset");
_Static_assert(offsetof(struct Pair, second) == 8, "wrong second offset");

int64_t gown_sum(const struct Pair *);
int64_t gown_update(struct Pair *);
int64_t gown_from_local(int64_t, int64_t);

int64_t host_sum(const struct Pair *pair) {
    return pair->first + pair->second;
}

void host_store(struct Pair *pair, int64_t value) {
    pair->second = value;
}

int main(void) {
    struct Pair pairs[] = {{13, 17}, {40, 1}, {19, 23}};
    assert(gown_sum(&pairs[1]) == 41);
    assert(gown_update(&pairs[1]) == 42);
    assert(pairs[1].first == 40 && pairs[1].second == 42);
    assert(pairs[0].first == 13 && pairs[0].second == 17);
    assert(pairs[2].first == 19 && pairs[2].second == 23);
    assert(gown_from_local(INT64_C(4294967296), -2) == INT64_C(4294967295));
    return 0;
}
