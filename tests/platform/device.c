#include <assert.h>
#include <stdint.h>

typedef uint32_t (*io_fn)(uint32_t);
uint32_t transfer(uint32_t, io_fn, io_fn, uint32_t *);

void record_irq(uint32_t event, uint32_t *handled, uint32_t *digest);

static void check_events(void) {
    uint32_t state[] = {11, UINT32_MAX, UINT32_MAX - 1, 99};
    uint32_t digest = state[2];
    for (uint32_t event = 1; event <= 9; ++event) {
        record_irq(event, &state[1], &state[2]);
        digest = digest * 33u + event;
        assert(state[0] == 11 && state[3] == 99);
        assert(state[1] == event - 1 && state[2] == digest);
    }
}

static const uint32_t samples[] = {41, UINT32_MAX};
static unsigned reads, writes, available, fail_on;
static uint32_t inactive;

static uint32_t read_word(uint32_t offset) {
    assert(reads == writes);
    if (offset == 0) return reads < available ? 1 : inactive;
    assert(offset == 4 && reads < available);
    return samples[reads++];
}

static uint32_t write_word(uint32_t value) {
    assert(writes + 1 == reads && value == samples[writes] + 1);
    return ++writes != fail_on;
}

static void check(uint32_t limit, unsigned size, uint32_t stop, unsigned fail,
                  uint32_t status, uint32_t committed, unsigned attempts) {
    reads = writes = 0;
    available = size;
    inactive = stop;
    fail_on = fail;
    uint32_t result[] = {11, 77, 99};
    assert(transfer(limit, read_word, write_word, &result[1]) == status);
    assert(reads == attempts && writes == attempts);
    assert(result[0] == 11 && result[1] == committed && result[2] == 99);
}

int main(void) {
    check_events();
    check(0, 2, 0, 0, 1, 0, 0);
    check(2, 0, 0, 0, 0, 0, 0);
    check(2, 0, 9, 0, 2, 0, 0);
    check(1, 2, 0, 0, 1, 1, 1);
    check(3, 2, 0, 0, 0, 2, 2);
    check(3, 2, 0, 2, 3, 1, 2);
    return 0;
}
