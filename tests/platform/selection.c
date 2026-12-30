#include <assert.h>
#include <stdint.h>
#include <stdlib.h>

uint32_t dispatch_word(uint32_t (*log)[2], uint32_t key);
int64_t dispatch_index(int64_t (*values)[2], int64_t index);

static int64_t rows[][2] = {{11, 12}, {-1, UINT32_MAX}, {13, 14}};

static void check_rows(int first, int second) {
    assert(rows[0][0] == 11 && rows[0][1] == 12 && rows[2][0] == 13 && rows[2][1] == 14);
    assert(rows[1][0] == -1 + first && rows[1][1] == (int64_t)UINT32_MAX + second);
}

_Noreturn void dispatch_failed(void) {
    check_rows(0, 0);
    _Exit(77);
}

int main(int argc, char **argv) {
    if (argc == 2) {
        dispatch_index(&rows[1], strtoll(argv[1], NULL, 10));
        return 1;
    }
    const uint32_t cases[][3] = {
        {0, 71, 11}, {1, 7123, 33}, {INT32_MAX, 7123, 33},
        {UINT32_C(2147483648), 7123, 22}, {UINT32_MAX, 712, 11}
    };
    for (unsigned i = 0; i < sizeof cases / sizeof cases[0]; ++i) {
        uint32_t log[][2] = {{11, 12}, {0, 99}, {13, 14}};
        assert(dispatch_word(&log[1], cases[i][0]) == cases[i][2]);
        assert(log[1][0] == cases[i][1] && log[1][1] == cases[i][2]);
        assert(log[0][0] == 11 && log[0][1] == 12 && log[2][0] == 13 && log[2][1] == 14);
    }
    assert(dispatch_index(&rows[1], -1) == -1);
    assert(dispatch_index(&rows[1], INT64_C(4294967296)) == INT64_C(4294967296));
    check_rows(0, 0);
    assert(dispatch_index(&rows[1], 0) == 0);
    check_rows(1, 0);
    assert(dispatch_index(&rows[1], 1) == INT64_C(4294967296));
    check_rows(1, 1);
    return 0;
}
