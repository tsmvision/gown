# Gown implementation plan for go1.27.5

[Live progress](go-release-progress.md) · [Design and release policy](go-language-plan.md) · [Source manifest](../upstream/go1.27.5/source.json) · [Desktop checks](testing.md#desktop-acceptance)

## What this release delivers

Develop one Gown release using [Go 1.27.5](https://github.com/golang/go/tree/f5502b774a978526436e7e00b1ddcdd37467d183) as the source reference. Keep the existing Rust compiler, checked MIR, LLVM backend and supported Gown programs. The release aims to run an owned concurrent application and a low-level native component on Windows, Ubuntu and macOS. Each must include an example the compiler rejects before it creates IR or an executable.

There are **8 stages and 32 work items**. Work in numerical order. Each row has one reviewable result, a starting upstream file, a Gown entry point and two independent observations. Subdivide a row into smaller commits when needed. Reuse working behavior with evidence. An upstream path is a starting point for reading the implementation and related tests. It never establishes support by itself.

- Start from the [current record](go-release-progress.md#current-checkpoint). Compare the named upstream code and tests with Gown. Write down the smallest passing and failing examples, the ownership contract and any deliberate differences before changing behavior.
- Implement and test the row. Use GitHub Actions for host execution, integration and packaging. For a compile-time violation, require a source location, causal diagnostic and no new output. For runtime data errors, check the count, error and cleanup. For planning and tooling, verify both valid input and a deliberately invalid input.
- At each item, record the commit, tests, open evidence and next action. At the end of each group of four, publish the demonstration below and a short comparison to its entry state. Continue without waiting for approval. The owner may pause at any point. A pending check allows independent work and never grants completion credit.
- Scope is the behavior in the rows, the existing [Gown contract](compatibility.md) and documented safe boundaries. The historical list of Go releases and counts of API declarations have no weight. Record omitted Go APIs and experimental syntax explicitly. Broader package work can be scheduled after the supported surface is clear.

## Establish the go1 baseline

The [earlier inventory](go1-baseline.md) describes the starting point of a superseded investigation. Preserve the useful changes at [2d4b48d](https://github.com/tsmvision/gown/commit/2d4b48d77d5abc4c3d1e72e6242424c1cfb90b31) and the [original 1.0.0 release](release-plan.md#final-distribution). Compare the running Gown compiler directly with the pinned source. Remove historical restrictions that would hide supported language features.

## Review the complete change

The [Go 1.27 notes](https://go.dev/doc/go1.27) identify generic methods and field selectors in struct literals. Items 14 and 15 cover both. Review the [patch notes](https://go.dev/doc/devel/release#go1.27.0) and pinned tests for each reused subsystem. In particular, check the fixes to data decoding, MIME and HTTP at items 26 and 27. Use the [source checks](go-language-plan.md#source-verification) to reproduce the upstream reference.

## Stage 1. Baseline and first port

**Architecture and QA**

| Item | Deliverable | Go source | Gown entry point | Acceptance | Failure or boundary |
|---|---|---|---|---|---|
| 01 | Pin the stable Go source, publish the work list and archive the old queue | `VERSION` | `scripts/go_source.py` | Regenerate the source manifest and verify the branch, CLI version and manuals | Reject a mismatched source ID, missing task or stale release marker |
| 02 | Record a baseline for the existing compiler, tests and desktop installs | `src/cmd/go/internal/version/version.go` | `tests/desktop.py` | Rebuild a 1.0.0 consumer and compare output and a diagnostic on three hosts | Reject an incompatible library stamp and stale CI results |
| 03 | Port the current multi-stream EOF rule and validate all borrowed endpoints | `src/io/multi.go` | `library/io/copy.gown` | Read final bytes plus EOF once, then skip exhausted readers and preserve writer order | Reject a write through a secondary live loan and stop at the first short write |
| 04 | Classify the current compiler and package differences by observable behavior | `api/go1.27.txt` | `docs/compatibility.md` | List supported, adapted and deferred cases with source and test links | Flag a claimed capability with only an import or an unexecuted example |

**Review after item 04**

Compare a clean installation with the published consumer. Replay the final-byte reader case on all three desktops. Deliver a [scoped support matrix](compatibility.md#current-development-comparison) and a reproducible source pin. Follow [the demonstration procedure](compatibility.md#reproduce-the-first-stage).

## Stage 2. Memory safety

**Memory safety, types and QA**

| Item | Deliverable | Go source | Gown entry point | Acceptance | Failure or boundary |
|---|---|---|---|---|---|
| 05 | Trace initialization and moves through branches, loops and early returns | `src/cmd/compile/internal/escape/assign.go` | `compiler/gownc/src/borrowck/moves.rs` | Use a value after both arms initialize it and show the supplying path | Reject a path with a moved or missing value at its first read |
| 06 | Track live range and field borrows through nested views | `src/cmd/compile/internal/escape/expr.go` | `compiler/gownc/src/borrowck/view_bounds.rs` | Mutate independent fields and reuse a slice after the last view | Reject overlapping writers and an append that invalidates a live view |
| 07 | Preserve borrowed result origins through functions and interface calls | `src/cmd/compile/internal/escape/call.go` | `compiler/gownc/src/sema/views.rs` | Return a view tied to a named parameter through a helper | Reject local storage escape and an unresolved choice of owners |
| 08 | Check exactly-once cleanup across partial moves, errors and defer | `src/cmd/compile/internal/walk/stmt.go` | `compiler/gownc/src/sema/defer.rs` | Count releases on return, early error and reverse-order deferred cleanup | Reject a double close and a deferred use after cleanup |

**Review after item 08**

Demonstrate that a valid view compiles after its final competing use. Show the move, conflict and last use for an invalid program. Compare acquisition and release counts at both optimization levels. Follow the [memory safety demonstration](testing.md#memory-safety-demonstration).

## Stage 3. Low-level programming

**Platforms, LLVM and memory safety**

| Item | Deliverable | Go source | Gown entry point | Acceptance | Failure or boundary |
|---|---|---|---|---|---|
| 09 | Define an explicit unsafe boundary in Gown and preserve the safe default | `src/unsafe/unsafe.go` | `compiler/gownc/src/frontend/mod.rs` | Parse and lower a scoped raw-pointer operation with a documented obligation | Reject raw dereference outside its scope, including in a nested function |
| 10 | Implement checked raw-address conversion and pointer offsets | `src/cmd/compile/internal/walk/convert.go` | `compiler/gownc/src/sema/abi.rs` | Round-trip aligned borrowed storage across a host C shim inside the boundary | Reject a proven null, misaligned or out-of-range access and escaping references |
| 11 | Expose size, alignment and field offset information for native layouts | `src/cmd/compile/internal/types/size.go` | `compiler/gownc/src/llvm/mod.rs` | Compare nested C layouts to host sizeof, alignof and offsetof probes | Reject incompatible layout or unrepresentable alignment at the declaration |
| 12 | Make allocation, resizing and release explicit across allocator boundaries | `src/runtime/malloc.go` | `compiler/gownc/src/llvm/buffer.ll` | Run the same buffer workload with a counting host allocator and a failing allocator | Reject mismatched ownership and allocation in core, verify the failure cleanup path |

**Review after item 12**

Build a native buffer example with an explicit safety boundary. Compare field offsets with C and verify allocator failure cleanup. Publish the exact caller obligations for any unchecked operation. Follow the [native memory demonstration](testing.md#native-memory-demonstration).

## Stage 4. Modern Go syntax and types

**Frontend and types**

| Item | Deliverable | Go source | Gown entry point | Acceptance | Failure or boundary |
|---|---|---|---|---|---|
| 13 | Align scanning, operator precedence and semicolon insertion with the pinned parser | `src/cmd/compile/internal/syntax/scanner.go` | `compiler/gownc/src/frontend/lexer.rs` | Replay tagged token and line-ending cases alongside Gown borrow syntax | Report the first malformed literal or unexpected newline with its source span |
| 14 | Resolve nested field keys in struct literals and preserve move order | `src/internal/types/testdata/spec/structLits.go` | `compiler/gownc/src/sema/mod.rs` | Construct a nested record with a valid field selector and one owner transfer | Reject repeated fields, conflicting parent and child paths or a hidden field |
| 15 | Support method-specific type parameters and inference for concrete receivers | `src/internal/types/testdata/spec/methods.go` | `compiler/gownc/src/sema/mod.rs` | Call an explicitly instantiated and an inferred method on a borrowed receiver | Reject invalid constraints, an unresolved type and generic interface methods |
| 16 | Preserve ownership in method values, callbacks and interface conversions | `src/cmd/compile/internal/types2/call.go` | `compiler/gownc/src/sema/interfaces.rs` | Call a bound method once, then project a larger interface to a smaller one | Reject a retained receiver borrow after mutation or a changed method mode |

**Review after item 16**

Compile one method with its own type parameter and a nested field initializer. Check diagnostic spans for misuse. Keep both ownership annotations and Go-style calls in the examples.

## Stage 5. Concurrency

**Runtime and memory safety**

| Item | Deliverable | Go source | Gown entry point | Acceptance | Failure or boundary |
|---|---|---|---|---|---|
| 17 | Validate moves and cleanup across synchronous and buffered channel sends | `src/runtime/chan.go` | `compiler/gownc/src/sema/channels.rs` | Transfer a buffer with capacities zero and one and free it once after receive | Reject sender reuse, a borrowed payload that escapes and wrong channel direction |
| 18 | Validate select evaluation, cancellation and losing send cases | `src/runtime/select.go` | `compiler/gownc/src/sema/select.rs` | Observe single evaluation per case and cleanup of every losing payload | Reject reuse after a possible move and detect a missed wakeup in a bounded stress test |
| 19 | Track closure captures across workers and nested launches | `src/cmd/compile/internal/escape/escape.go` | `compiler/gownc/src/sema/tasks.rs` | Move an owned capture through two launches and join the worker | Reject any retained stack borrow, including an indirect capture through an interface |
| 20 | Exercise scheduler fairness, blocking I/O and shutdown | `src/runtime/proc.go` | `compiler/gownc/src/llvm/scheduler/runtime.c` | Complete a channel and socket workload with one worker and several workers | Detect stalls with a timeout and verify all tasks release their stacks on failure |

**Review after item 20**

Demonstrate owned channel messages, cancellation, select and worker shutdown. Show rejection of an escaping reference. Run stress and memory checks with one and multiple workers.

## Stage 6. Core library and I/O

**Runtime, platforms and QA**

| Item | Deliverable | Go source | Gown entry point | Acceptance | Failure or boundary |
|---|---|---|---|---|---|
| 21 | Align byte strings, rune iteration and Unicode tables with current Go | `src/unicode/tables.go` | `library/unicode/letter.gown` | Compare the pinned Unicode version and boundary corpus across text and byte views | Reject invalid text construction while preserving arbitrary input bytes |
| 22 | Check slice growth, map updates and generic collection ownership | `src/runtime/slice.go` | `compiler/gownc/src/sema/owners.rs` | Grow and move a container of owners and compare allocation counts | Reject a stale element view after relocation and a second move from the same slot |
| 23 | Port current whole-stream reads and the bounded copy contract | `src/io/io.go` | `library/io/copy.gown` | Exercise ReadAll, CopyN and ReadFull with final data plus EOF and a reader error | Reject aliasing and invalid counts, preserve partial output and the correct cause |
| 24 | Review file, path and time behavior across native hosts | `src/os/file.go` | `library/os/file.gown` | Round-trip a binary file and compare path and deadline fixtures on each host | Report permission, truncated input and expired deadline failures without leaks |

**Review after item 24**

Process a binary input through a borrowed view, collection and file. Compare byte counts and errors on Windows, Ubuntu and macOS. Record intentional text and ownership differences.

## Stage 7. Applications and tools

**Runtime, architecture and QA**

| Item | Deliverable | Go source | Gown entry point | Acceptance | Failure or boundary |
|---|---|---|---|---|---|
| 25 | Compare formatting, integer conversion and typed error handling | `src/internal/strconv/atoi.go` | `library/strconv/parse.gown` | Round-trip extreme integers and verify typed error causes through wrapping | Report overflow and invalid input without silently narrowing a value |
| 26 | Port pinned JSON and MIME boundary fixes in the supported interfaces | `src/encoding/json/decode.go` | `library/encoding/json/json.gown` | Decode nested values and multipart fields with the pinned regression corpus | Reject malformed data, preserve owned inputs and roll back partial results |
| 27 | Check network ownership, HTTP requests and cleanup under cancellation | `src/net/http/server.go` | `compiler/gownc/src/sema/http.rs` | Run a loopback request, stream a response and close every host resource | Reject a request borrow captured after return and exercise an aborted connection |
| 28 | Make package resolution, build diagnostics and tests reproducible | `src/cmd/go/internal/load/pkg.go` | `cmd/gown/src/project/repository.rs` | Build and test the same pinned multi-package program from a clean installation | Reject a cycle or missing pin with the first source location and no partial output |

**Review after item 28**

Build and test a local multi-package application, parse data and serve it over loopback. Check the invalid inputs, cancellation and failed build outputs on each host.

## Stage 8. Native integration and release

**Architecture, platforms and QA**

| Item | Deliverable | Go source | Gown entry point | Acceptance | Failure or boundary |
|---|---|---|---|---|---|
| 29 | Verify the C boundary and a C++ caller using C linkage on each desktop | `src/cmd/cgo/doc.go` | `tests/platform/bridge.c` | Build a native caller and exercise integer widths, struct layout and a callback at both optimization levels | Reject an unsupported ABI or a pointer that outlives its lender |
| 30 | Measure memory, correctness and execution on representative workloads | `src/testing/benchmark.go` | `tests/memory.py` | Record environment, repeated samples, output parity, peak memory and release counts | Investigate leaks, sanitizer findings or incorrect output before accepting a timing |
| 31 | Freeze the supported surface, migration notes and distribution candidate | `doc/go_spec.html` | `docs/compatibility.md` | Check both manuals, migration examples, native installs, consumer fixtures and exact publication tag guards | Reject broken offline links, untested claims, stale artifacts or mismatched versions |
| 32 | Qualify one release commit, fast-forward main and verify the annotated tag | `src/cmd/dist/build.go` | `scripts/release.py` | Verify the three desktop and install jobs, archive qualification, remote main, tag and branch cleanup | Block stale or failed evidence, conflicting tags and deletion of any newer tip |

**Review after item 32**

Show a C and C++ caller, counters and benchmark inputs. Install the same revision on clean hosts, compare its manifests, then follow the verified publication procedure.

## Verify and advance

Use [the checkpoint rules](roadmap.md#hourly-report) for progress. The last item requires all earlier evidence, a matching final SHA and verified publication. Keep [archived comparisons](go-release-index.md) available for provenance. When newer Go releases arrive, evaluate their changes against the current pin and the supported Gown behavior. Keep one stable target throughout each verification cycle.
