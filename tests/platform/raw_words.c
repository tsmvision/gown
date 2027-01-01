#include "raw_words.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>

static uint32_t words[3] = {40, 7, 9};
static unsigned calls;

void host_add(const uint32_t *src, uint32_t *dst) {
    assert(src == &words[0] && dst == &words[1]);
    assert((uintptr_t)dst % _Alignof(uint32_t) == 0);
    *dst = *src + 2;
    ++calls;
}

int main(void) {
    uint32_t value = gown_words(&words);
    assert(calls == 1 && value == 42);
    assert(words[0] == 40 && words[1] == 42 && words[2] == 42);
    puts("checked offsets 0 4 8");
    return 0;
}
