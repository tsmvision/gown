/* Each call owns one fresh packet. C only observes its bytes at release. */
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

extern uint32_t exchange_word(uint32_t value, int64_t offset, bool little);

static uint8_t *packet;
static uint32_t word, swapped;
static int64_t start;
static bool order;
static unsigned attempts, allocations, releases, calls;
static bool reject_allocation, expect_trap;

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    assert(!packet && n == 12 && width == 1 && allocations == releases);
    ++attempts;
    if (reject_allocation)
        return NULL;
    packet = calloc(12, 1);
    assert(packet);
    ++allocations;
    return packet;
}

void *gown_resize(void *old, uint64_t size) {
    (void)old;
    (void)size;
    abort();
}

void gown_release(void *p) {
    assert(!expect_trap && p && p == packet && allocations == releases + 1);
    assert(calls == allocations);
    for (int64_t i = 0; i < 12; ++i) {
        int64_t j = i - start;
        uint8_t expected = 0;
        if (0 <= j && j < 4)
            expected = (uint8_t)(word >> (8 * (order ? j : 3 - j)));
        assert(packet[i] == expected);
    }
    free(p);
    packet = NULL;
    ++releases;
}

uint32_t host_word(uint32_t value, int64_t offset, bool little) {
    assert(!expect_trap && packet && allocations == calls + 1);
    assert(value == swapped && offset == start && little == order);
    ++calls;
    return value ^ UINT32_C(0x807f55aa);
}

static void check_word(uint32_t input) {
    word = input;
    swapped = 0;
    for (int i = 0; i < 4; ++i) {
        swapped = (swapped << 8) | (input & 255);
        input >>= 8;
    }
    for (start = 0; start <= 8; ++start) {
        for (int flag = 0; flag <= 1; ++flag) {
            order = flag != 0;
            unsigned before = calls;
            uint32_t result = exchange_word(word, start, order);
            assert(result == (swapped ^ UINT32_C(0x807f55aa)));
            assert(calls == before + 1 && calls == releases && !packet);
        }
    }
}

/* Only the failure probe redirects llvm.trap to this function. */
_Noreturn void word_failed(void) {
    assert(expect_trap && attempts == 1 && !calls && !releases);
    if (reject_allocation) {
        assert(!packet && !allocations);
    } else {
        assert(packet && allocations == 1);
        for (unsigned i = 0; i < 12; ++i)
            assert(packet[i] == 0);
        free(packet);  /* The test harness owns cleanup after abort. */
    }
    _Exit(77);
}

int main(int argc, char **argv) {
    if (argc == 3) {
        expect_trap = true;
        reject_allocation = argv[1][0] == 'a';
        start = reject_allocation ? 0 : strtoll(argv[1], NULL, 10);
        order = argv[2][0] == '1';
        exchange_word(UINT32_C(0xabcdef01), start, order);
        return 1;
    }
    assert(argc == 1);
    const uint32_t edges[] = {0, 1, 0x7fffffff, 0x80000000, 0xffffffff,
                              0x01234567, 0xfedcba98, 0xff000001};
    for (unsigned i = 0; i < sizeof(edges) / sizeof(edges[0]); ++i)
        check_word(edges[i]);
    for (int shift = 0; shift < 32; shift += 8)
        for (uint32_t value = 0; value < 256; ++value)
            check_word(value << shift);
    assert(calls == 18576 && attempts == calls && allocations == releases);
    return 0;
}
