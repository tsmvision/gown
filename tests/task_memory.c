/* Test-only POSIX host. Keep joinable threads until Gown main has returned
 * so the final counts include worker epilogues even under heavy contention. */
#include <assert.h>
#include <pthread.h>
#include <stdint.h>
#include <stdatomic.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_t workers[64];
static size_t count, acquired, released, attempts;
static void *watched;
static int check_payload, saw_payload;
static size_t fail_at;
static int fail_start;

/* Advance time only under test control. Hold the first waiter just after
 * registration, with the selection lock released, until main cancels it. */
static _Atomic int64_t ticks;
static _Atomic int phase;
int64_t test_clock(void) { return atomic_load(&ticks); }
void advance(int64_t n) { atomic_fetch_add(&ticks, n); }
void wait_registered(void) { while (atomic_load(&phase) != 1) sched_yield(); }
void resume_waiter(void) { atomic_store(&phase, 2); }
void test_park(void) {
    int expected = 0;
    if (atomic_compare_exchange_strong(&phase, &expected, 1)) {
        while (atomic_load(&phase) != 2) sched_yield();
    }
}

int test_create(pthread_t *id, void *unused, void *(*run)(void *), void *packet) {
    assert(!unused);
    if (fail_start) return 1;
    return pthread_create(id, NULL, run, packet);
}

int test_detach(pthread_t id) {
    pthread_mutex_lock(&lock);
    assert(count < sizeof workers / sizeof *workers);
    workers[count++] = id;
    pthread_mutex_unlock(&lock);
    return 0;
}

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    pthread_mutex_lock(&lock);
    void *p = ++attempts == fail_at ? NULL : calloc(n, width);
    if (check_payload && p && n == 1 && width == 1) {
        assert(!saw_payload);
        watched = p;
        saw_payload = 1;
    }
    if (p) acquired++;
    pthread_mutex_unlock(&lock);
    return p;
}

#ifdef GOWN_EXPECT_GROWTH
static size_t growth;
#endif

void *gown_resize(void *old, uint64_t size) {
#ifdef GOWN_EXPECT_GROWTH
    /* A grouped map allocates its first group using realloc(NULL, n).
     * Only subsequent growth counts as resizing a live allocation. */
    pthread_mutex_lock(&lock);
    int first = old == NULL;
    assert(size);
    void *p = realloc(old, size);
    if (p && first) acquired++;
    if (p && !first) growth++;
    pthread_mutex_unlock(&lock);
    return p;
#else
    (void)old;
    (void)size;
    abort(); /* These transfers must never grow or clone storage. */
#endif
}

void gown_release(void *p) {
    pthread_mutex_lock(&lock);
    assert(p && released < acquired);
    if (p == watched) watched = NULL;
    released++;
    free(p);
    pthread_mutex_unlock(&lock);
}

int64_t live_allocations(void) {
    pthread_mutex_lock(&lock);
    int64_t live = (int64_t)(acquired - released);
    pthread_mutex_unlock(&lock);
    return live;
}

static void report(void) {
    printf("workers=%zu acquired=%zu released=%zu\n", count, acquired, released);
}

_Noreturn void count_trap(void) {
    pthread_mutex_lock(&lock);
    report();
    exit(77);
}

int gown_test(void);
int main(int argc, char **argv) {
    assert(argc == 4);
    fail_at = strtoul(argv[1], NULL, 10);
    fail_start = atoi(argv[2]);
    check_payload = atoi(argv[3]);
    int result = gown_test();
#ifdef GOWN_TASK_PROBE
    // Detached pool threads persist. Wait for all stacks and task records,
    // including epilogues after an unbuffered send, before checking values.
    extern int64_t gown_test_live(void);
    while (gown_test_live()) sched_yield();
#endif
    for (size_t i = 0; ; i++) {
        pthread_mutex_lock(&lock);
        if (i == count) {
            pthread_mutex_unlock(&lock);
            break;
        }
        pthread_t id = workers[i];
        pthread_mutex_unlock(&lock);
        if (pthread_join(id, NULL)) abort();
    }
    report();
    assert(acquired == released);
#ifdef GOWN_EXPECT_GROWTH
    assert(growth == GOWN_EXPECT_GROWTH);
#endif
    assert(!check_payload || (saw_payload && !watched));
    return result;
}
