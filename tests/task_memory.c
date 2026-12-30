/* Test-only POSIX host. Keep joinable threads until Gown main has returned
 * so the final counts include worker epilogues even under heavy contention. */
#include <assert.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_t workers[64];
static size_t count, acquired, released, attempts;
static void *watched;
static int check_payload, saw_payload;
static size_t fail_at;
static int fail_start;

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

void *gown_resize(void *old, uint64_t size) {
    (void)old;
    (void)size;
    abort(); /* These transfers must never grow or clone storage. */
}

void gown_release(void *p) {
    pthread_mutex_lock(&lock);
    assert(p && released < acquired);
    if (p == watched) watched = NULL;
    released++;
    free(p);
    pthread_mutex_unlock(&lock);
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
    assert(!check_payload || (saw_payload && !watched));
    return result;
}
