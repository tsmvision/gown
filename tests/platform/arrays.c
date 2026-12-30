#include <assert.h>
#include <stdint.h>

uint32_t range_words(const uint32_t (*src)[3]);
int64_t range_signed(const int64_t (*src)[2]);
uint32_t copy_words(const uint32_t (*src)[3], uint32_t (*dst)[3]);
int64_t update_signed(int64_t (*values)[2], int64_t index, int64_t delta);
uint32_t send_arrays(int64_t input);
int64_t guarded_and(int64_t (*values)[2], int64_t index);
int64_t guarded_or(int64_t (*values)[2], int64_t index);

static void check_guards(int64_t (*guarded)(int64_t (*)[2], int64_t), int64_t skipped) {
    const int64_t indices[] = {INT64_MIN, -1, 0, 1, 2, INT64_C(4294967296), INT64_MAX};
    for (unsigned i = 0; i < sizeof indices / sizeof indices[0]; ++i) {
        int64_t rows[][2] = {{11, 12}, {-1, INT64_C(4294967295)}, {13, 14}};
        int64_t index = indices[i];
        int64_t want = index == 0 ? 0 : (index == 1 ? 1 : skipped);
        assert(guarded(&rows[1], index) == want);
        assert(rows[1][0] == -1 + (index == 0));
        assert(rows[1][1] == INT64_C(4294967295) + (index == 1));
        assert(rows[0][0] == 11 && rows[0][1] == 12 && rows[2][0] == 13 && rows[2][1] == 14);
    }
}

static int calls;
void host_arrays(const int64_t (*src)[2], uint32_t (*dst)[3]) {
    calls++;
    assert((*src)[0] == -INT64_C(4294967297) && (*src)[1] == -7);
    assert((*dst)[0] == 5 && (*dst)[1] == 6 && (*dst)[2] == 7);
    (*dst)[0] = UINT32_MAX;
    (*dst)[2] = 37;
}

int main(void) {
    check_guards(guarded_and, 0);
    check_guards(guarded_or, 1);
    _Alignas(8) const uint32_t input[][3] = {{1, 2, 3}, {21, UINT32_MAX, 23}};
    _Alignas(8) uint32_t output[][3] = {{4, 5, 6}, {0, 0, 0}, {7, 8, 9}};
    assert((uintptr_t)&input[1] % 8 == 4 && (uintptr_t)&output[1] % 8 == 4);
    assert(range_words(&input[1]) == 43);
    assert(range_words(&input[0]) == 6);
    assert(copy_words(&input[1], &output[1]) == 0);
    assert(output[1][0] == 21 && output[1][1] == 0 && output[1][2] == 23);
    assert(input[1][1] == UINT32_MAX && output[0][2] == 6 && output[2][0] == 7);
    int64_t signed_rows[][2] = {{11, 12}, {-9, INT64_C(4294967296)}, {13, 14}};
    assert(range_signed(&signed_rows[1]) == INT64_C(8589934583));
    assert(range_signed(&signed_rows[0]) == 35);
    assert(update_signed(&signed_rows[1], 1, -1) == INT64_C(4294967295));
    assert(signed_rows[1][0] == -9 && signed_rows[1][1] == INT64_C(4294967295));
    assert(signed_rows[0][1] == 12 && signed_rows[2][0] == 13);
    assert(send_arrays(-INT64_C(4294967297)) == 42 && calls == 1);
    return 0;
}
