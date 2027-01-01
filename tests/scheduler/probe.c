/* Hosted measurement only. The scheduler does not depend on this probe. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <tlhelp32.h>
#include <psapi.h>

int64_t tick(void) {
    LARGE_INTEGER t, hz;
    if (!QueryPerformanceFrequency(&hz) || !QueryPerformanceCounter(&t)) abort();
    return t.QuadPart / hz.QuadPart * 1000000000 +
           t.QuadPart % hz.QuadPart * 1000000000 / hz.QuadPart;
}

void snapshot(void) {
    HANDLE list = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    THREADENTRY32 info = {sizeof(info)};
    if (list == INVALID_HANDLE_VALUE || !Thread32First(list, &info)) abort();
    unsigned threads = 0;
    do {
        if (info.th32OwnerProcessID == GetCurrentProcessId()) threads++;
    } while (Thread32Next(list, &info));
    CloseHandle(list);
    PROCESS_MEMORY_COUNTERS counters;
    if (!GetProcessMemoryInfo(GetCurrentProcess(), &counters, sizeof(counters))) abort();
    printf("%u %llu\n", threads, (unsigned long long)counters.PeakWorkingSetSize);
}
#else
#include <sys/resource.h>
#include <time.h>
#ifdef __APPLE__
#include <mach/mach.h>
#else
#include <dirent.h>
#endif

int64_t tick(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) abort();
    return (int64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

void snapshot(void) {
    unsigned threads = 0;
#ifdef __APPLE__
    thread_act_array_t list;
    mach_msg_type_number_t count;
    if (task_threads(mach_task_self(), &list, &count) != KERN_SUCCESS) abort();
    threads = count;
    for (unsigned i = 0; i < count; i++) mach_port_deallocate(mach_task_self(), list[i]);
    vm_deallocate(mach_task_self(), (vm_address_t)list, count * sizeof(*list));
#else
    DIR *dir = opendir("/proc/self/task");
    if (!dir) abort();
    struct dirent *entry;
    while ((entry = readdir(dir))) if (entry->d_name[0] != '.') threads++;
    closedir(dir);
#endif
    struct rusage usage;
    if (getrusage(RUSAGE_SELF, &usage)) abort();
    unsigned long long bytes = usage.ru_maxrss;
#ifndef __APPLE__
    bytes *= 1024;
#endif
    printf("%u %llu\n", threads, bytes);
}
#endif

// The main caller waits for a foreign call to block before submitting a
// channel-only task. The main caller releases the call after that task runs.
#ifdef _WIN32
static volatile LONG phase;
static void set_phase(int n) { InterlockedExchange(&phase, n); }
static int get_phase(void) { return InterlockedCompareExchange(&phase, 0, 0); }
#else
#include <stdatomic.h>
static atomic_int phase;
static void set_phase(int n) { atomic_store(&phase, n); }
static int get_phase(void) { return atomic_load(&phase); }
#endif

static void await_phase(int n) {
    int64_t start = tick();
    while (get_phase() != n) {
        if (tick() - start > 10000000000LL) abort();
#ifdef _WIN32
        Sleep(1);
#else
        struct timespec delay = {0, 1000000};
        nanosleep(&delay, NULL);
#endif
    }
}

void block_here(void) { set_phase(1); await_phase(2); }
void wait_for_entry(void) { await_phase(1); }
void release_call(void) { set_phase(2); }

#ifdef GOWN_TASK_PROBE
extern int64_t gown_test_waiting(void);
extern int64_t gown_test_live(void);

static void wait_for_count(int64_t (*observe)(void), int64_t expected, const char *phase_name) {
    int64_t start = tick();
    int64_t count;
    while ((count = observe()) != expected) {
        if (tick() - start > 60000000000LL) {
            fprintf(stderr, "%s: expected %lld, observed %lld\n", phase_name,
                    (long long)expected, (long long)count);
            abort();
        }
#ifdef _WIN32
        Sleep(1);
#else
        struct timespec delay = {0, 1000000};
        nanosleep(&delay, NULL);
#endif
    }
}
#endif

#ifdef GOWN_STACK_PROBE
extern int64_t gown_test_socket_wait(void);
extern int64_t gown_test_drain_stacks(void);

void wait_for_socket(void) {
    wait_for_count(gown_test_socket_wait, 1, "no pooled socket wait");
}

int64_t drain_stacks(void) {
    wait_for_count(gown_test_live, 0, "live tasks after socket work");
    return gown_test_drain_stacks();
}
#endif

void check_parked(int64_t count) {
#ifdef GOWN_TASK_PROBE
    wait_for_count(gown_test_waiting, count, "parked tasks");
#else
    (void)count;
#endif
}

void check_reclaimed(void) {
#ifdef GOWN_TASK_PROBE
    wait_for_count(gown_test_live, 0, "unreleased tasks");
#endif
}
