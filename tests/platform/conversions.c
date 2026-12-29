#include <assert.h>
#include <stdint.h>
#include <stdlib.h>

uint32_t narrow_input(int64_t value);
int64_t widen_input(uint32_t value);

_Noreturn void conversion_failed(void) {
    exit(77);
}

int main(int argc, char **argv) {
    assert(argc == 2);
    int64_t input = strtoll(argv[1], NULL, 10);
    uint32_t word = narrow_input(input);
    assert(input >= 0 && input <= UINT32_MAX);
    assert(word == (uint32_t)input);
    assert(widen_input(word) == input);
    return 0;
}
