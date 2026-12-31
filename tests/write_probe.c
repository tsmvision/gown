/* Inject failures after a real write. Every successful handle closes once. */
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int closed, writes;
static const char *fault;

size_t probe_fwrite(const void *p, size_t size, size_t n, FILE *f) {
    assert(f && size == 1 && n == 4);
    writes++;
    if (!strcmp(fault, "short") || !strcmp(fault, "both")) n = 2;
    return fwrite(p, size, n, f);
}

int probe_ferror(FILE *f) {
    return !strcmp(fault, "both") || ferror(f);
}

int probe_fclose(FILE *f) {
    assert(f);
    closed++;
    int rc = fclose(f);
    return !strcmp(fault, "close") || !strcmp(fault, "both") ? EOF : rc;
}

int gown_test(void);
int main(void) {
    fault = getenv("GOWN_TEST_FAULT");
    assert(fault);
    int result = gown_test();
    assert(closed == 3 && writes == 3);
    return result;
}
