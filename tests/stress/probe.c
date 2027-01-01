/* No instrumentation in shipped binaries. The probe counts Gown owners,
   completed channel rendezvous and process CPU on the three release hosts. */
#include "../scheduler/probe.c"
#include <stdatomic.h>

static atomic_int acquired, released, attempts;
static int active_stage, failing_stage, injected, sequence;
static FILE *trace;
static int phase_totals[3], previous;

// Adapt the counter baselines from go1.27.5 src/testing/benchmark.go.
// Every phase has returned to its caller and joined its workers here.
static void finish_stage(void) {
    int total = acquired;
    if (total != released || total < previous) abort();
    phase_totals[active_stage - 1] = total - previous;
    previous = total;
}

void probe_stage(int64_t stage) {
    if (stage != active_stage + 1 || stage > 3) abort();
    if (active_stage) finish_stage();
    active_stage = (int)stage;
}

void probe_event(int64_t slot, int64_t value) {
    if (active_stage != 1) abort();
    fprintf(trace, "%d %lld %lld\n", sequence++, (long long)slot, (long long)value);
}

static int inject(void) {
    ++attempts;
    if (active_stage != failing_stage || !failing_stage) return 0;
    injected = 1;
    return 1;
}

void *gown_alloc_zeroed(uint64_t n, uint64_t width) {
    if (inject()) return NULL;
    void *p = calloc(n, width);
    if (p) ++acquired;
    return p;
}

void *gown_resize(void *old, uint64_t n) {
    if (inject()) return NULL;
    int fresh = old == NULL;
    void *p = realloc(old, n);
    if (p && fresh) ++acquired;
    return p;
}

void gown_release(void *p) {
    if (!p) abort();
    ++released;
    free(p);
}

_Noreturn void expected_trap(void) {
    if (!injected || !active_stage || active_stage != failing_stage) abort();
    fprintf(stderr, "allocation failure stage %d\n", active_stage);
    fflush(stderr);
    _Exit(77);
}

static int64_t processor(void) {
#ifdef _WIN32
    FILETIME created, exited, kernel, user;
    if (!GetProcessTimes(GetCurrentProcess(), &created, &exited, &kernel, &user)) abort();
    uint64_t k = ((uint64_t)kernel.dwHighDateTime << 32) | kernel.dwLowDateTime;
    uint64_t u = ((uint64_t)user.dwHighDateTime << 32) | user.dwLowDateTime;
    return (int64_t)((k + u) / 10);
#else
    struct rusage usage;
    if (getrusage(RUSAGE_SELF, &usage)) abort();
    return (usage.ru_utime.tv_sec + usage.ru_stime.tv_sec) * INT64_C(1000000)
         + usage.ru_utime.tv_usec + usage.ru_stime.tv_usec;
#endif
}

extern int gown_test(void);

int main(void) {
    const char *failure = getenv("GOWN_FAIL_STAGE");
    failing_stage = failure ? atoi(failure) : 0;
    trace = fopen("events.txt", "wb");
    if (!trace) abort();
    int64_t before = processor();
    int result = gown_test();
    check_reclaimed();
    int64_t cpu = processor() - before;
    if (fclose(trace) || sequence != 4096 || failing_stage || active_stage != 3) abort();
    finish_stage();
    if (acquired <= 0) abort();
    snapshot();
    printf("%lld %d %d %d\n", (long long)cpu, (int)acquired, (int)released, (int)attempts);
    printf("%d %d %d\n", phase_totals[0], phase_totals[1], phase_totals[2]);
    return result;
}
