/* Count real C streams. Only the denied open uses a simulated host error. */
#include "open-errors.c"
#include <assert.h>

static FILE *input, *output;
static int attempts, opened, closed;

static void finished(void) {
    int expected = atoi(getenv("GOWN_EXPECT_OPEN"));
    assert(attempts == (expected ? expected : 1));
    assert(opened == expected && closed == expected && !input && !output);
}

FILE *roundtrip_open(const char *path, const char *mode) {
    if (!attempts++) assert(atexit(finished) == 0);
    if (!strcmp(getenv("GOWN_EXPECT_OPEN"), "0")) return probe_open("access", mode);
    FILE **slot = mode[0] == 'r' ? &input : &output;
    assert(!*slot);
    *slot = fopen(path, mode);
    assert(*slot);
    opened++;
    return *slot;
}

int roundtrip_close(FILE *f) {
    assert(f && (f == input || f == output));
    if (f == input) input = NULL;
    else output = NULL;
    closed++;
    return fclose(f);
}
