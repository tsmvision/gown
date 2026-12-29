# Runtime and standard package design

## Current behavior

The [host backend](../compiler/gownc/src/llvm/mod.rs) uses the C functions `printf` and `puts` for `println`. It includes a [buffer implementation](../compiler/gownc/src/llvm/buffer.ll) for owned `[]int` and `[]byte` storage when required. File handles, a public allocator API, scheduling and the Gown standard library remain design work. The Rust compiler's internal `Vec` and `String` belong to the compiler process.

The following contracts support the [Go-style API design](go-api.md). Users should see ordinary package paths such as `import "bytes"` while build settings determine available dependencies.

## Runtime layers

| Layer | Features | Allowed dependencies | Evidence |
|---|---|---|---|
| `core` | Fixed-size values, arithmetic, references, arrays and allocation-free views | Target primitives | `NoAlloc` result and link map, location of `HeapInCore` rejection |
| `alloc` | Owned dynamic strings, slices and maps, explicit cloning | `core` and the selected allocator | Fault injection, paired allocation and release, live views during growth |
| `std` | Files, networking, clocks and host services | Platform APIs and `alloc` as needed | Error paths, partial success, close counts and offline tests |
| Optional concurrency | Threads, channels and asynchronous execution | Explicitly selected runtime resources | Task completion, cancellation, ownership transfer and escaping borrows |

The [case suite](../tests/contracts/go-api.json) currently names `core` and `std` profiles. `alloc` is also a design layer. Track requirements in signatures or package metadata and report the first unavailable operation at its call site.

## Owned buffers and allocators

- An owned buffer records an initialized length, capacity and data pointer. The host uses `calloc`, `realloc` and `free`. Integers occupy eight bytes and bytes occupy one. Sizes are checked before multiplication. The current strategy traps on invalid sizes or allocation failure. A future fallible allocator must define who owns the old storage after failed growth.
- `a = append(a, x)` transfers the old owner and returns a new owner. A view used afterward blocks the transfer regardless of spare capacity. `AppendWhileBorrowed` captures this condition.
- The proposed `b.Bytes()` produces a read view. Use `bytes.Clone(b.Bytes())` to keep data across `b.Reset()`. `Snapshot` checks that a clone retains the bytes `ok`.
- Pair every allocation with its allocator. Define the release unit and lifetime of arenas and pools. Never keep an arena borrow after release or silently promote it to the heap. Consider reference counting only for explicitly shared handles.

## Resources and errors

The [FirstLine design](go-api.md) illustrates a file operation.

1. A failed `os.Open` returns an error and an inactive handle. No close is attempted.
2. After acquisition, register `defer f.Close()` on the owned local. Only explicitly designated cleanup methods are eligible. The name `Close` alone has no special effect.
3. `bufio.NewScanner(&mut f)` borrows the file. After `Scan`, `Text` returns an owned string that can survive the function. The view from `Bytes` must reach its last use before the next scan.
4. On success and error returns, prepare results and end borrows. Destroy dependent objects first, run deferred calls in reverse order and release remaining active owners. Skip handles that were explicitly closed.
5. Check a fallible close directly if its result affects success. Ordinary `defer` evaluates arguments at registration. Initially reject unverifiable reservations inside loops and cyclic cleanup dependencies.

`ReadPartial` preserves both three bytes and `io.EOF`. `LoadUser` distinguishes malformed JSON from a missing file and returns strings that outlive the input. `UserName` reports single-row query errors at `Scan`.

## Reviewing public APIs

| Question | Example |
|---|---|
| Do names and calls feel familiar to a Go developer? | `slices.Sort(&mut ids)` and `db.QueryRowContext(ctx, q, id).Scan(&mut name)` |
| Who owns each argument and who may write? | `json.Unmarshal(data, &mut u)` reads `data` and changes `u`. |
| May callers retain the result? | Distinguish a `Bytes` view from an owned `Text` string. |
| What are the allocation, copy and failure costs? | Specify clone independence and whether a failed close may be retried. |
| What runtime is required? | Prohibit implicit heap fallback in `core`. |
| Can work outlive a request? | Reject lending a local response writer to detached work in `WriterEscape`. |

## Future concurrency

Distinguish types that can move between threads from types that can be shared. Specify ownership transfer for `go` and channels. A scoped borrow requires evidence that the task ends before the owner. Cancellation requests and actual task completion are separate events. Prevent reuse and release of asynchronous I/O or GPU buffers until completion is confirmed. Executor selection and memory ordering are open questions.
