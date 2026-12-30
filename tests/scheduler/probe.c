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
