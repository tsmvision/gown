#include <assert.h>
#include <stdint.h>
#include <stdlib.h>

int64_t quotient(int64_t, int64_t);
int64_t remainder64(int64_t, int64_t);
uint32_t quotient32(uint32_t, uint32_t);
uint32_t remainder32(uint32_t, uint32_t);

// The harness redirects the trap only in its copy of the generated IR.
_Noreturn void division_failed(void) {
    exit(77);
}

int main(int argc, char **argv) {
    if (argc == 2) {
        switch (argv[1][0]) {
        case 'a': quotient(INT64_MIN, 0); break;
        case 'b': remainder64(-11, 0); break;
        case 'c': quotient32(UINT32_MAX, 0); break;
        case 'd': remainder32(42, 0); break;
        }
        return 1;
    }

    const int64_t signed_values[] = {
        INT64_MIN, INT64_MIN + 1, -4294967297, -17, -2, -1, 0,
        1, 2, 5, 17, 4294967297, INT64_MAX
    };
    const uint32_t words[] = {0, 1, 2, 5, 17, INT32_MAX, UINT32_C(2147483648), UINT32_MAX};
    for (size_t i = 0; i < sizeof signed_values / sizeof *signed_values; ++i) {
        for (size_t j = 0; j < sizeof signed_values / sizeof *signed_values; ++j) {
            int64_t n = signed_values[i], d = signed_values[j];
            if (!d) continue;
            // C has no defined division or remainder for this pair.
            if (n == INT64_MIN && d == -1) {
                assert(quotient(n, d) == INT64_MIN);
                assert(remainder64(n, d) == 0);
            } else {
                assert(quotient(n, d) == n / d);
                assert(remainder64(n, d) == n % d);
            }
        }
    }
    for (size_t i = 0; i < sizeof words / sizeof *words; ++i) {
        for (size_t j = 1; j < sizeof words / sizeof *words; ++j) {
            assert(quotient32(words[i], words[j]) == words[i] / words[j]);
            assert(remainder32(words[i], words[j]) == words[i] % words[j]);
        }
    }
    return 0;
}
