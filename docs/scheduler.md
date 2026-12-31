# Lightweight task runtime

The [0.7.0 milestone](release-plan.md#070-lightweight-tasks) keeps the source rules for channels, cancellation, deferred calls and group completion. Only a program that launches a worker needs the scheduler. Measure against the [native-thread implementation](../compiler/gownc/src/llvm/threads-posix.ll) on the same host and workload.

## Source and integration

The [runtime](../compiler/gownc/src/llvm/scheduler/runtime.c) adapts `gQueue`, `pushBack` and `pop` from [Go 1.27.5 src/runtime/proc.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/proc.go#L7802). It uses Gown task pointers in place of Go runtime pointers, keeps the intrusive FIFO and protects the links with the scheduler lock. The [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS) accompany the port. Include these notices with tools and programs distributing the compiled runtime.

The CLI embeds the runtime source and writes it into the temporary build directory only for pooled task launches. `build` and `run` choose `--tasks pool` by default. `emit-llvm` keeps standalone IR using `--tasks native` by default. Explicit pooled IR needs the C source at link time when it references `gown_task_submit`. Add `-pthread` on Unix. The compiler library's `Options::pool_tasks` selects this ABI. Gown's packet and handle allocations use the normal allocator. Scheduler metadata and stacks use the host separately.

Set `GOWN_WORKERS` to an integer from 1 to 64. The default is two ordinary workers. Up to two additional workers handle targets that can reach foreign code, indirect calls, file or console I/O. A synchronous edge propagates that classification to its caller. Launching another task alone does not. The compiler checks a deferred call as well. Pools create threads on demand. A bad worker count or a failed stack or thread allocation stops execution. Worker threads live to process exit.

## Ownership and execution

A launch evaluates its arguments on the caller. It publishes the typed argument packet exactly once. The task owns the packet, its stack and the right to run its worker function. The worker first releases the packet, then calls the function with the transferred arguments. The task may yield inside a helper called by the worker. Keep the entire stack live, including worker locals, scratch slots, deferred call stacks and pending selections.

A worker thread runs one task at a time. A newly submitted task can go to any worker. Pin it to its first worker after creating its stack. The scheduler records the active task in thread-local state, restores that state on every resumption and clears it on the scheduler stack. No task inherits a pointer to a submitter's stack. Destroy a finished task from its worker's scheduler stack. Returning from `main` retains its current process-exit behavior.

## Transitions

| State | Transition | Invariant |
|---|---|---|
| Submitted | A worker creates the initial context. | The launch packet has one consumer. |
| Running | A communication can finish immediately, or the task registers a wait. | Never suspend while holding a runtime lock. |
| Waiting | A peer, close, cancellation or timer makes the task eligible to retry. | The stack and every channel handle in the selection are still live. |
| Runnable | The original worker removes the task from its ready queue. | At most one queue membership. An early wake remains observable. |
| Finished | The entry function returns and control switches to the scheduler stack. | Normal cleanup has run. No pending wait refers to this stack. |

Acquire the communication lock before the scheduler lock when both are required. A failed selection installs its waiter before releasing the communication lock. The scheduler must accept a wake between registration and suspension. Never hold the scheduler lock across a context switch, user code or a call into the channel runtime. Matching a peer commits one case. On resumption, remove the registration before reusing its scratch slots. A wake only permits rechecking the predicate. Multiple cases or repeated cancellation may signal the same task.

A timer uses monotonic time. Tasks with a context or timer case recheck it on a one-millisecond schedule. Host timer resolution and ready work can delay observation. An ordinary unbuffered handoff wakes its exact peer. Buffered operations and close wake registered tasks for that channel. Keep an idle pool asleep while no work is ready. A task waiting for a timer or group completion releases its worker until it can retry. A native caller outside a scheduled task can wait without a task context. A busy loop without a suspension point remains cooperative.

## Host boundaries

Use a fixed 256 KiB guarded stack per started task. Recursion must fit this budget. There is no automatic stack growth. On Linux and macOS, create the context on its assigned worker and supply a zero-argument entry function. Pass no pointer through a variadic integer argument. The scheduler context must outlive the task. See the [Linux context interface](https://man7.org/linux/man-pages/man3/makecontext.3.html) and [Apple context interface](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man3/makecontext.3.html).

On Windows, convert the worker into a scheduler fiber. Create a task fiber for each initial entry. Explicitly switch back to the scheduler before releasing the finished fiber. Reuse a fiber only from its assigned thread. See [Windows fibers](https://learn.microsoft.com/en-us/windows/win32/procthread/fibers).

Treat blocking file and foreign calls separately from cooperative waits. An opaque foreign call can hold a native thread indefinitely. A blocked call must leave execution capacity for independent work. Classify launch targets by the functions they can call, including cleanup, before submitting the packet. Assign potentially blocking tasks to a separate bounded set of native workers. Never move a suspended C frame to another thread. This protects independent channel tasks. It cannot guarantee progress when every blocking worker depends on another blocking call. Preserve the native runtime as an explicit comparison mode and for probes that replace thread creation and detachment.

## Acceptance

1. Run the 0.2.0–0.6.0 workload with one and several workers on all desktop hosts. Include the unbuffered handoff, selected send ownership, cancellation, early returns and grouped cleanup.
2. Block a task in a foreign call. An independent task must still signal it. Run this with a single ordinary worker and a bounded timeout.
3. Park 10,000 tasks on two ordinary workers. Confirm every task has registered before waking batches. Check a unique identity for every completion. Bound the test and report the first failing phase.
4. Measure a common smaller population in both scheduling modes. Record host, workload, task count, worker thread count, peak memory, wake latency and throughput. Keep measurements separate from pass criteria.
5. Inspect a sequential program for the absence of scheduler symbols and startup calls. Retain the native allocation and startup-failure probes. Report scheduler storage separately from Gown values.

## Native reference

The [load program](../tests/scheduler/load.gown) launches 64 tasks. Each reports readiness and waits for a token. The caller releases batches of eight and requires each task ID exactly once. The [probe](../tests/scheduler/probe.c) counts process threads and reads peak resident bytes after the readiness barrier. The first interval ends when the caller receives the first completion after sending eight tokens. The second ends after group cleanup. Both use monotonic time and exclude process startup. This barrier measures live tasks. The separate scheduler stress test must observe actual parked tasks before sending tokens.

Run the common population three times per mode on each host. The separate pooled stress run sets `Count` to 10,000. The [probe](../tests/scheduler/probe.c) waits for every registration before measuring the first batch. The scheduler records live tasks only in this instrumented build. Require the count to reach zero after every task stack is destroyed. The [foreign wait](../tests/scheduler/blocking.gown) uses a second handshake. The caller releases the waiting C function only after the independent task sends the expected value.

Preserve raw timings, thread counts, memory and completions per second in the hosted log. Shared runner loads and host clock resolution vary. Compare modes within a job. Never turn one timing difference into a general language performance claim.

### Release measurements

The following jobs used `b1340c8`. Each cell shows the native baseline followed by the pooled scheduler. Both programs ran in the same job on each host. Times and counters are independent medians of three 64-task runs. The first batch has eight sends. The peak includes the whole process up to the readiness barrier. The runner's previous peak can obscure small changes.

| Job | Process threads | Peak bytes | First completion (ns) | Through group cleanup (ns) | Completions/s |
|---|---|---|---|---|---|
| [Windows](https://github.com/tsmvision/gown/actions/runs/52862426693/job/163647085166) | 65 → 3 | 4,501,504 → 3,928,064 | 112,700 → 25,300 | 2,214,500 → 449,700 | 28,900 → 142,317 |
| [Ubuntu](https://github.com/tsmvision/gown/actions/runs/52862426693/job/163647084811) | 65 → 3 | 17,166,336 → 17,166,336 | 271,305 → 15,859 | 2,009,591 → 550,715 | 31,847 → 116,213 |
| [macOS](https://github.com/tsmvision/gown/actions/runs/52862426693/job/163647085189) | 65 → 3 | 2,244,608 → 18,104,320 | 97,000 → 31,000 | 798,000 → 301,000 | 80,201 → 212,625 |

Each job also ran a single trial with 10,000 tasks parked on two workers. These results describe this workload and runner only.

| Host | Process threads | Peak bytes | First completion (ns) | Through group cleanup (ns) | Completions/s |
|---|---|---|---|---|---|
| Windows | 3 | 60,809,216 | 352,800 | 1,318,249,300 | 7,586 |
| Ubuntu | 3 | 53,653,504 | 397,249 | 2,045,938,147 | 4,888 |
| macOS | 3 | 1,970,061,312 | 11,159,000 | 4,038,378,000 | 2,476 |

All three jobs confirmed 10,000 waiting tasks before the first batch, one completion per ID and zero live tasks at the end. The separate [single-worker test](../tests/scheduler/nested.gown) requires suspension inside a group wait and timer. Both Unix jobs passed the [early handoff](../tests/scheduler/early.gown) with four allocations and four releases at both O0 and O2.

## Upstream channel chain

[Go 1.27.5 test/chan/goroutines.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/test/chan/goroutines.go) at `f5502b774a978526436e7e00b1ddcdd37467d183` supplies the [unmodified fixture](../tests/scheduler/upstream/test/chan/goroutines.go). The fixture directory includes the upstream [license](../tests/scheduler/upstream/LICENSE) and [patent grant](../tests/scheduler/upstream/PATENTS) from that revision.

The [desktop driver](../tests/desktop.py) keeps the channel relay, launch loop and final sender intact. It generates a temporary Gown input under `target`. It supplies the count directly because the Go argument parser uses APIs outside the current Gown library, and prints the received token so the driver can check it. Use 64 relays for the native baseline. Use the original 10,000 for the bounded scheduler. A lost wakeup times out. An incorrect token fails the output assertion. This is an adapted Gown execution. It needs no Go installation.

## Socket readiness

A pending TCP operation relinquishes its pooled worker through `gown_task_try_pause`. When resumed it polls readiness without blocking. A native caller or a caller outside a task waits for at most two milliseconds per readiness check. Windows uses Winsock select and Unix hosts use poll. This permits the peer or a cancellation task to run on a single worker. The operation retains the original stack and borrowed buffer. Repeated polling trades CPU time for bounded cancellation checks and does not promise a particular wake-up latency.
