/* Test-only allocation provider. Observe payload bytes at the last release
   after a rendezvous, a queued transfer or a losing select case. */
#include "probe.c"
#include <stdatomic.h>

static atomic_flag guard = ATOMIC_FLAG_INIT;
static int acquired, released, count;
static void *payload[16];
static unsigned char final_byte[16];

static void enter_probe(void) {
    while (atomic_flag_test_and_set(&guard)) {}
}

static void leave_probe(void) {
    atomic_flag_clear(&guard);
}

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    void *p = calloc(n, width);
    if (!p) abort();
    enter_probe();
    acquired++;
    if (n == 1 && width == 1) {
        if (count == 16) abort();
        payload[count++] = p;
    }
    leave_probe();
    return p;
}

void *gown_resize(void *old, uint64_t n) {
    (void)old;
    (void)n;
    abort();
}

void gown_release(void *p) {
    enter_probe();
    if (!p || ++released > acquired) abort();
    for (int i = 0; i < count; i++) {
        if (payload[i] == p) {
            final_byte[i] = *(unsigned char *)p;
            payload[i] = NULL;
            break;
        }
    }
    leave_probe();
    free(p);
}

extern int gown_test(void);

int main(void) {
    int status = gown_test();
    check_reclaimed();
    enter_probe();
    if (status || !count || acquired != released) abort();
    printf("owners %d/%d", acquired, released);
    for (int i = 0; i < count; i++) {
        if (payload[i]) abort();
        printf(" %u", (unsigned)final_byte[i]);
    }
    puts("");
    leave_probe();
    return status;
}
