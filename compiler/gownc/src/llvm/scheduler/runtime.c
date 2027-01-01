// Gown host scheduler. The Go queue adaptation below uses the adjacent
// LICENSE and PATENTS. The stack and waiting protocols belong to Gown.
#ifndef _WIN32
#define _XOPEN_SOURCE 700
#ifdef __APPLE__
#define _DARWIN_C_SOURCE 1
#else
#define _GNU_SOURCE 1
#endif
#endif

#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

enum { stack_size = 256 * 1024, max_workers = 64, blocking_workers = 2 };

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
typedef void *Context;
typedef CONDITION_VARIABLE Signal;
static SRWLOCK mutex = SRWLOCK_INIT;
static void lock(void) { AcquireSRWLockExclusive(&mutex); }
static void unlock(void) { ReleaseSRWLockExclusive(&mutex); }
static void signal_one(Signal *s) { WakeConditionVariable(s); }
static uint64_t millis(void) { return GetTickCount64(); }
static void idle(Signal *s, int timed) {
    if (!SleepConditionVariableSRW(s, &mutex, timed ? 1 : INFINITE, 0) &&
        GetLastError() != ERROR_TIMEOUT) abort();
}
static void native_yield(void) { SwitchToThread(); }
#define ENTRY DWORD WINAPI
#else
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <sys/mman.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>
#ifdef __APPLE__
// Darwin exposes the pinned context API as deprecated.
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
#endif
typedef ucontext_t Context;
typedef pthread_cond_t Signal;
static pthread_mutex_t mutex = PTHREAD_MUTEX_INITIALIZER;
static void lock(void) { if (pthread_mutex_lock(&mutex)) abort(); }
static void unlock(void) { if (pthread_mutex_unlock(&mutex)) abort(); }
static void signal_one(Signal *s) { if (pthread_cond_signal(s)) abort(); }
static uint64_t millis(void) {
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now)) abort();
    return (uint64_t)now.tv_sec * 1000 + now.tv_nsec / 1000000;
}
static void idle(Signal *s, int timed) {
    if (!timed) {
        if (pthread_cond_wait(s, &mutex)) abort();
        return;
    }
#ifdef __APPLE__
    struct timespec delay = {0, 1000000};
    int rc = pthread_cond_timedwait_relative_np(s, &mutex, &delay);
#else
    struct timespec until;
    if (clock_gettime(CLOCK_MONOTONIC, &until)) abort();
    until.tv_nsec += 1000000;
    if (until.tv_nsec >= 1000000000) {
        until.tv_nsec -= 1000000000;
        until.tv_sec++;
    }
    int rc = pthread_cond_timedwait(s, &mutex, &until);
#endif
    if (rc != 0 && rc != ETIMEDOUT) abort();
}
static void native_yield(void) { sched_yield(); }
#define ENTRY void *
#endif

typedef struct Worker Worker;
typedef struct Task Task;
// The LLVM %choice descriptors live on the suspended task's stack.
// Inspect their channel fields only with the communication lock held.
typedef struct {
    void *channel, *slot;
    int64_t sending, received;
} Choice;

struct Task {
    void (*run)(void *);
    void *packet;
    Worker *worker;
    Context context;
#ifndef _WIN32
    void *mapping;
    size_t map_size;
#endif
    Task *schedlink;
    Task *next, **prev;
    const Choice *choices;
    int64_t count;
    uint64_t retry_at;
    int done;
};

// Copyright 2014 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Gown port of gQueue.pushBack and gQueue.pop from src/runtime/proc.go
// in Go 1.27.5. The scheduler lock protects each worker's intrusive FIFO.
typedef struct {
    Task *head, *tail;
    size_t size;
} RunQueue;

static void push_back(RunQueue *q, Task *task) {
    task->schedlink = NULL;
    if (q->tail != NULL) {
        q->tail->schedlink = task;
    } else {
        q->head = task;
    }
    q->tail = task;
    q->size++;
}

static Task *pop(RunQueue *q) {
    Task *task = q->head;
    if (task != NULL) {
        q->head = task->schedlink;
        if (q->head == NULL) {
            q->tail = NULL;
        }
        q->size--;
    }
    return task;
}


struct Worker {
    Context scheduler;
    Task *current;
    RunQueue ready;
    Signal work;
    Task *timers;
    int started;
};

static Worker ordinary[max_workers], blocking[blocking_workers];
static unsigned workers, next_worker, next_blocking;
static _Thread_local Worker *local;
static Task *parked;
#ifdef GOWN_TASK_PROBE
static int64_t live_tasks;
#ifdef GOWN_STACK_PROBE
static int64_t created, retired, socket_wait;
#endif
#endif

static void resume(Task *task) {
#ifdef _WIN32
    SwitchToFiber(task->context);
#else
    if (swapcontext(&local->scheduler, &task->context)) abort();
#endif
}

static void suspend(void) {
    if (!local) {
        native_yield();
        return;
    }
#ifdef _WIN32
    SwitchToFiber(local->scheduler);
#else
    if (swapcontext(&local->current->context, &local->scheduler)) abort();
#endif
}

#ifdef _WIN32
static VOID WINAPI enter(void *unused) {
    (void)unused;
#else
static void enter(void) {
#endif
    Task *task = local->current;
    task->run(task->packet);
    task->done = 1;
    suspend();
    abort(); // A finished stack cannot be resumed.
}

static void create_stack(Task *task) {
#ifdef _WIN32
    task->context = CreateFiberEx(16 * 1024, stack_size, FIBER_FLAG_FLOAT_SWITCH, enter, NULL);
    if (!task->context) abort();
#else
    long page = sysconf(_SC_PAGESIZE);
    if (page < 1) abort();
    task->map_size = stack_size + (size_t)page;
    task->mapping = mmap(NULL, task->map_size, PROT_NONE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (task->mapping == MAP_FAILED) abort();
    char *base = (char *)task->mapping + page;
    if (mprotect(base, stack_size, PROT_READ | PROT_WRITE)) abort();
    if (getcontext(&task->context)) abort();
    task->context.uc_stack.ss_sp = base;
    task->context.uc_stack.ss_size = stack_size;
    task->context.uc_stack.ss_flags = 0;
    task->context.uc_link = &local->scheduler;
    makecontext(&task->context, enter, 0);
#endif
}

static void destroy(Task *task) {
#ifdef _WIN32
    DeleteFiber(task->context);
#else
    if (munmap(task->mapping, task->map_size)) abort();
#endif
    free(task);
#ifdef GOWN_TASK_PROBE
    lock();
    live_tasks--;
#ifdef GOWN_STACK_PROBE
    retired++;
#endif
    unlock();
#endif
}

// A task can be on a single wait list or its pinned run queue. Publishing
// the wait while still holding the channel lock closes the early wake race.
static void ready(Task *task) {
    if (!task->prev) return;
    *task->prev = task->next;
    if (task->next) task->next->prev = task->prev;
    task->prev = NULL;
    task->choices = NULL;
    Worker *worker = task->worker;
    push_back(&worker->ready, task);
    signal_one(&worker->work);
}

static Task *prepare(const Choice *choices, int64_t count, int timed) {
    if (!local) return NULL;
    Worker *worker = local;
    Task *task = worker->current;
    Task **head = timed ? &worker->timers : &parked;
    lock();
    task->retry_at = timed ? millis() + 1 : 0;
    task->choices = choices;
    task->count = count;
    task->prev = head;
    task->next = *head;
    if (*head) (*head)->prev = &task->next;
    *head = task;
    unlock();
    return task;
}

void *gown_task_prepare(const Choice *choices, int64_t count) {
    if (!local) return NULL;
    int timed = 0;
    for (int64_t i = 0; i < count; i++) {
        if (!choices[i].channel) continue;
        // With the shared selection lock, word 1 holds optional time metadata.
        void *meta;
        memcpy(&meta, (char *)choices[i].channel + sizeof(void *), sizeof(meta));
        if (meta) timed = 1;
    }
    return prepare(choices, count, timed);
}

void gown_task_suspend(void) { suspend(); }

// A committed unbuffered transfer wakes exactly one peer. Its stack cannot
// disappear until it removes its registration under the channel lock.
void gown_task_ready(Task *task) {
    if (!task) return;
    lock();
    ready(task);
    unlock();
}

// Buffered readiness is a hint. Each woken task rechecks the predicate.
// A wait that also has a timer retries on its next clock tick.
void gown_task_notify(void *channel) {
    lock();
    for (Task *t = parked, *next; t; t = next) {
        next = t->next;
        for (int64_t i = 0; i < t->count; i++) {
            if (t->choices[i].channel == channel) {
                ready(t);
                break;
            }
        }
    }
    unlock();
}

int gown_task_pause(void) {
    prepare(NULL, 0, 1);
    suspend();
    return 0;
}

// A socket cannot park a native caller on the task scheduler.
int gown_task_try_pause(void) {
    if (!local) return 0;
#ifdef GOWN_STACK_PROBE
    lock();
    socket_wait = 1;
    unlock();
#endif
    gown_task_pause();
    return 1;
}

static ENTRY drive(void *arg) {
    Worker *worker = arg;
    local = worker;
#ifdef _WIN32
    worker->scheduler = ConvertThreadToFiberEx(NULL, FIBER_FLAG_FLOAT_SWITCH);
    if (!worker->scheduler) abort();
#endif
    lock();
    for (;;) {
        if (worker->timers) {
            uint64_t now = millis();
            for (Task *t = worker->timers, *next; t; t = next) {
                next = t->next;
                if (now >= t->retry_at) ready(t);
            }
        }
        Task *task = pop(&worker->ready);
        if (!task) {
            idle(&worker->work, worker->timers != NULL);
            continue;
        }
        unlock();
        if (!task->worker) {
            task->worker = worker;
            create_stack(task);
#ifdef GOWN_STACK_PROBE
            lock();
            created++;
            unlock();
#endif
        }
        worker->current = task;
        resume(task);
        worker->current = NULL;
        if (task->done) destroy(task);
        lock();
    }
}

// The caller holds the scheduler lock. Pool threads live until process exit.
static void start(Worker *worker) {
#ifdef _WIN32
    InitializeConditionVariable(&worker->work);
    HANDLE id = CreateThread(NULL, 0, drive, worker, 0, NULL);
    if (!id || !CloseHandle(id)) abort();
#else
    pthread_condattr_t attr;
    if (pthread_condattr_init(&attr)) abort();
#ifndef __APPLE__
    if (pthread_condattr_setclock(&attr, CLOCK_MONOTONIC)) abort();
#endif
    if (pthread_cond_init(&worker->work, &attr) || pthread_condattr_destroy(&attr)) abort();
    pthread_t id;
    if (pthread_create(&id, NULL, drive, worker) || pthread_detach(id)) abort();
#endif
    worker->started = 1;
}

static unsigned parse_worker_count(const char *env) {
    if (!env || !*env) return 2;
    char *end;
    long n = strtol(env, &end, 10);
    if (*end || n < 1 || n > max_workers) {
        fputs("GOWN_WORKERS must be between 1 and 64\n", stderr);
        abort();
    }
    return (unsigned)n;
}

static unsigned worker_count(void) {
#ifdef _MSC_VER
    char *env = NULL;
    if (_dupenv_s(&env, NULL, "GOWN_WORKERS")) abort();
    unsigned count = parse_worker_count(env);
    free(env);
    return count;
#else
    return parse_worker_count(getenv("GOWN_WORKERS"));
#endif
}

void gown_task_submit(void (*run)(void *), void *packet, int can_block) {
    Task *task = calloc(1, sizeof(*task));
    if (!task) abort();
    task->run = run;
    task->packet = packet;
    lock();
#ifdef GOWN_TASK_PROBE
    live_tasks++;
#endif
    if (!workers) workers = worker_count();
    Worker *worker = can_block ? &blocking[next_blocking++ % blocking_workers]
                               : &ordinary[next_worker++ % workers];
    if (!worker->started) start(worker);
    push_back(&worker->ready, task);
    signal_one(&worker->work);
    unlock();
}

#ifdef GOWN_TASK_PROBE
// Only the hosted harness inspects tasks. The caller is on main.
#ifdef GOWN_STACK_PROBE
int64_t gown_test_socket_wait(void) {
    lock();
    int64_t observed = socket_wait;
    unlock();
    return observed;
}

// The caller waits for zero live tasks before sampling each round.
int64_t gown_test_drain_stacks(void) {
    lock();
    int64_t total = !live_tasks && created == retired ? retired : -1;
    socket_wait = created = retired = 0;
    unlock();
    return total;
}
#endif
int64_t gown_test_live(void) {
    lock();
    int64_t result = live_tasks;
    unlock();
    return result;
}

int64_t gown_test_waiting(void) {
    int64_t count = 0;
    lock();
    for (Task *t = parked; t; t = t->next) count++;
    unlock();
    return count;
}
#endif
