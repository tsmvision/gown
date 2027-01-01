# Go-style concurrency in Gown

This design covers [0.2.0–0.7.0](release-plan.md#concurrency). The compiler supports [scalar channel operations](language.md#scalar-channels) and [named workers](language.md#launching-a-worker). The [owned message example](../examples/channel-transfer.gown) moves a byte buffer to a worker and back. The [selection example](../examples/select.gown) exercises the 0.4.0 clauses. The syntax follows the [Go specification](https://go.dev/ref/spec#Channel_types). Gown adds transfer and cleanup checks at task boundaries.

## Progress during socket waits

A pending pooled TCP read suspends the task. A channel relay can run on the same worker before the peer writes, closes or triggers cancellation. In [the loopback example](../tests/scheduler/socket.gown), one byte produces `42`, EOF produces `0` and cancellation produces `-1`. The last two numbers are application results for distinct errors. Each reader closes its socket before the scheduler frees its stack. Pool threads remain available until process exit.

## Joining nested groups

Each [joined worker](../tests/pass/joined-capture.gown) owns its own wait group. The child releases the captured byte before completing the inner group. The parent waits, then completes the outer group. The caller observes completion after both transfers. Reading the old binding is still invalid. A join also preserves the [capture restrictions](diagnostics.md#indirect-worker-captures) on borrowed interfaces and bound methods.

## Selection under cancellation

Evaluate every send operand once, in source order, before testing readiness. A nil channel cannot win. Each losing temporary needs a release, including on the default path. A named owner moves on the selected send path only. Reading it after a join requires an owned value on every incoming path. [The select program](../tests/pass/select-evaluation.gown) checks the same effect with two and then one enabled channel. [Pool stress](testing.md#selection-under-load) exercises cancellation with a known number of parked tasks.

## Channel ownership checks

The [capacity-zero example](../examples/channel-transfer.gown) hands off one buffer to a worker. The [capacity-one example](../tests/pass/channel-buffered.gown) sends before a worker exists, so `len(jobs)` is exactly one. The worker changes byte `64` to `65` and returns the same storage. An empty receive after close yields a zero buffer and `false`. The [hosted allocation check](testing.md#channel-allocation-checks) verifies both paths after all task epilogues finish.

## First program

The [first end-to-end test](../examples/worker.gown) starts a producer on an unbuffered channel, prints `42` once and exits. An inline call to `worker` would block before the receiver starts. Repeat with capacities one and eight to check buffered delivery.

```go
package main

func worker(out chan<- int) {
	out <- 42
	close(out)
}

func main() {
	ch := make(chan int)
	go worker(ch)
	for value := range ch {
		println(value)
	}
}
```

For the first smaller test, use `ch := make(chan int, 1)`, send `42` and close the channel on one task. Read twice using `v, ok := <-ch` with fresh names on the second read. The expected pairs are `(42, true)` and `(0, false)`. Change the parameter of `worker` to `<-chan int` for a rejection at the send arrow, with a note at the parameter.

## Channel behavior

| Operation | Contract |
|---|---|
| `make(chan T)`, `make(chan T, n)` | Capacity zero requires a rendezvous. Positive capacity allows up to `n` queued messages in FIFO order. Reject a known negative or overflowing capacity. Check dynamic sizes before allocation. |
| `chan T`, `chan<- T`, `<-chan T` | A bidirectional handle can narrow to either direction. A send-only handle cannot receive. A receive-only handle cannot send or close. Passing a narrowed handle never restores permissions. |
| `go work(ch, x)` | Evaluate the callee and arguments once in the caller, then transfer the checked arguments to an independent task. Drop unused results on completion. An invalid launch must diagnose the source or runtime failure. Never silently run it inline. |
| `ch <- x`, `v := <-ch` | Preserve one sender's order. Block until delivery or buffer space is possible on send and until data or closure is observable on receive. Concurrent producers have no prescribed relative order. |
| `v, ok := <-ch`, `for v := range ch` | Drain queued messages after close. Each real message sets `ok` to true, including a sent zero. When drained, return the zero value and false. A range ends without visiting that synthetic zero. |
| `len(ch)`, `cap(ch)` | Return the current queued count and capacity. Both are zero for a nil channel. A snapshot cannot reserve space or guarantee readiness. |
| `close(ch)` | Mark the channel closed and wake waiters. Closing is distinct from releasing a handle. Reject a provable double close, close of nil or send after close. Guard the same failures at runtime when another task or alias determines the state. |
| `var ch chan int` | Start with a nil channel. Direct communication blocks indefinitely. A nil case cannot win a selection. Test blocked paths with a bounded harness. |

Recognize `<-` as one token. Preserve `x < -1` as a comparison with a negative number and flag migration from the unspaced spelling `x<-1` where necessary. Test line breaks, receive precedence, direction in signatures and truncation at an arrow.

Preserve the ordering in the [Go memory model](https://go.dev/ref/mem#channel). A send precedes completion of its matching receive. Close precedes the receive that observes a drained channel. A rendezvous also orders the receive before the matching send completes. For capacity `C`, receive `k` precedes completion of send `k+C`. Test these relationships without assuming a particular thread schedule.

## Ownership transfer

| Value | At a task or channel boundary | Required evidence |
|---|---|---|
| `int`, `uint32`, `bool` | Copy the value. | Both tasks can change their own copy. |
| Channel handle | Retain a shared reference to the channel state. Copying a handle preserves direction and shares the queue. | Losing one handle leaves the others valid. The last release reclaims remaining messages exactly once. |
| Owned string, buffer or transferable record | Move sole ownership to the task, pending send or queue, then to the eventual receiver. | No implicit clone. A discarded receive releases its payload. |
| Local reference, borrowed view, borrowed callback or request-scoped writer | Reject escape even through an alias, field or closure. | Mark the escaping argument and the original loan or owner. Preserve [WriterEscape](../tests/fail/writer-escape.gown). |

Start with an explicit set of transferable types. Reject records containing unsupported fields or unvalidated resource handles. Reference-count only shared runtime handles. Exclude channels from message payloads, including nested fields, to prevent queues from retaining each other in cycles. Tasks can still receive channel handles as arguments. Require a usable zero value for a message type before allowing closed-channel receives of that type.

```go
data := []byte{65}
jobs := make(chan []byte, 1)
jobs <- data
received := <-jobs
println(received[0])
```

This 0.3.0 example prints `65`. Replace the last line with `println(data[0])` to require the [moved-value diagnostic](diagnostics.md) `E204` at `data`, plus the send location. If a live view still refers to `data`, reject the move at the send. To keep an independent buffer, explicitly clone before sending.

## Selection

Follow Go's [selection order](https://go.dev/ref/spec#Select_statements). Evaluate receive channels, send channels and send expressions exactly once in source order on entry. Choose uniformly among ready communications using a pseudo-random choice. Use the sole `default` only when none can proceed. With no ready case and no default, park. Evaluate a receive assignment's destination only after that case wins.

```go
select {
case jobs <- data:
	println(1)
default:
	println(len(data))
}
```

For a plain owner such as `data`, reserve the source during selection and move it only on the successful send path. Release the reservation before entering the winning clause. The default branch still owns it. Reject a conflicting write during the reservation and a read after the join unless every continuing path has ownership. A call in a send expression runs even if it loses. If `build(data)` consumes `data`, that earlier move remains in effect. Release every unused temporary exactly once.

Test a closed send as a ready failure, an empty closed receive as a ready zero, and all-nil cases with and without a default. Force each eligible winner with a reproducible test scheduler. Assert one committed communication, no stale registrations and correct cleanup on `break` and `return`.

## Cancellation and task completion

The [cancellation example](../examples/cancel.gown) starts a producer with no receiver for its output. Its other case observes the parent through `child.Done()`. The [timer example](../tests/pass/deadlines.gown) covers a nil root signal, immediate expiry, an already canceled parent and a one-shot timer. The [language rules](language.md#cancellation-and-deadlines) distinguish a canceled task from a completed one.

Use [context](https://pkg.go.dev/context), [timers](https://pkg.go.dev/time#After) and [task groups](https://pkg.go.dev/sync#WaitGroup.Go) through ordinary package APIs. Keep `async` and `await` out of source syntax. A canceled context signals through `Done()`. A task must observe that signal, finish pending operations and run its deferred and automatic cleanup before a wait can establish completion.

```go
ctx, cancel := context.WithCancel(context.Background())
var group sync.WaitGroup
group.Go(func() {
	select {
	case value := <-jobs:
		consume(value)
	case <-ctx.Done():
		return
	}
})
cancel()
group.Wait()
```

The [working pool](../examples/wait-group.gown) checks completion before closing its result channel. The fragment above assumes an open `jobs` channel. If both cases are ready either may win. Cancellation cannot revoke an already committed send. A wait group tracks work started through the group. A bare `go` call offers no implicit join. As in [Go program execution](https://go.dev/ref/spec#Program_execution), returning from `main` ends the process. Use explicit completion when another task's effects or cleanup matter.

## Compiler and runtime boundaries

1. **Frontend and types** preserve arrow spans, channel direction, element type and one- or two-result receives. Use function signatures to decide argument modes. Keep ordinary errors and escaping borrows ahead of an unavailable-runtime error.
2. **MIR and memory** extend the [existing detached call](architecture.md#mir-representation) with explicit task arguments, channel operations and per-case ownership paths. Record each temporary's cleanup on success, loss and early exit. Use the same validation for every CLI action.
3. **LLVM and runtime** lower checked operations to an internal task and channel interface. Specify handle retention, queue storage, wait registration, allocation failures and wakeups. Keep channel state alive while operations are pending. Link this runtime only for programs that need it in `std`. Keep `core` and `alloc` independent of a scheduler.
4. **Platforms and QA** exercise the same programs on Windows, Ubuntu and macOS through [hosted checks](testing.md#desktop-acceptance). Run bounded stress tests, inject allocation and worker-start failures, count releases and record seeds. Compare the native-thread implementation with the [bounded scheduler](scheduler.md) using the same observable results. A static rejection must leave no IR or executable. A dynamic failure needs its own runtime test.
