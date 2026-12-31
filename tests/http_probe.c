/* Test process counters. Join outstanding worker cleanup before observing
   external heap totals. The scheduler keeps its underlying threads alive. */
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdatomic.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <sched.h>
#endif

static atomic_int live, launched, tasks, handles, closed;
void http_probe_spawn(void) { ++launched; ++tasks; }
void http_probe_finish(void) { --tasks; }
void http_probe_open(void) { ++handles; }
void http_probe_close(void) { ++closed; }

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    void *p = calloc(n, width);
    if (p) ++live;
    return p;
}
void *gown_resize(void *ptr, uint64_t n) {
    int fresh = ptr == NULL;
    void *p = realloc(ptr, n);
    if (fresh && p) ++live;
    return p;
}
void gown_release(void *p) {
    assert(p);
    --live;
    free(p);
}

extern int gown_test(void);
int main(void) {
    int status = gown_test();
    while (tasks) {
#ifdef _WIN32
        Sleep(1);
#else
        sched_yield();
#endif
    }
    printf("tasks=%d handles=%d closed=%d live=%d\n",
           (int)launched, (int)handles, (int)closed, (int)live);
    return status;
}
