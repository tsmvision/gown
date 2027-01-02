# Development roadmap and proof-of-concept criteria

Use the [work list](go-implementation-plan.md) and [current checkpoint](go-release-progress.md) to develop Gown from the latest stable Go source. The [language specification](language.md) describes implemented behavior. The seven phases and the [original release plan](release-plan.md) below preserve evidence through 1.0.0.

## Current release

The active follow-up is the [standard library port](standard-library.md) and the [Go-style CLI contract](cli.md). Continue in dependency order from the [progress log](go-release-progress.md). Keep the published release evidence below intact.

After that work is fully complete and installed, proceed directly to the [twenty runnable example projects](example-projects.md). The owner requested this order. Preserve the existing examples, adapt Go examples and test the REST endpoints and the other projects from a clean installation.

The [published go1.27.5 release](https://github.com/tsmvision/gown/releases/tag/go1.27.5) completed all 32 items. [Homebrew](install.md#homebrew-on-apple-silicon) revisions 1 and 2 used that Apple silicon archive. Revision 3 builds the updated compiler and standard library from a pinned source archive. For each formula change, check the source revision and digest and run the [Homebrew installation test](https://github.com/tsmvision/homebrew-gown/actions/workflows/homebrew.yml) before merging.

Use the [current CLI rules](cli.md) for compiler and Homebrew builds. The top-level version flags now follow Go's usage error convention. The [verified revision 3 launcher](https://github.com/tsmvision/homebrew-gown/tree/go1.27.5_3) forwards the arguments to the compiler, including top-level version flags. Retain revision 2's LLVM dependency, automatic Clang and SDK selection, and explicit overrides. Test each stream and exit code and run a native build with a broken `clang` first on `PATH`.

Develop Gown from the pinned [go1.27.5 source](go-language-plan.md#source-verification). Retain working Rust and LLVM code. Adapt Go implementations and tests to Rust-style ownership and borrowing and C/C++-style control over memory, layout and native interfaces. Run [GitHub Actions](testing.md#desktop-acceptance) on Windows, Ubuntu and macOS. Count a host only after the shared suite passes on that revision. Hardware, board and interrupt work stays outside this release.

### Completed desktop baseline

The original 0.1.0 desktop goal is complete. Gown built and ran native programs on **Windows, Linux and macOS** at [`63952e0`](https://github.com/tsmvision/gown/commit/63952e00a87d00c7229b39e6b6563029027973ad). See the [test record](testing.md#verified-desktop-revision). The [desktop suite](../tests/desktop.py) uses the same compiler tests, native examples and expected failures on each host. Its [workflow](../.github/workflows/desktop.yml) runs on pushes to `release/**` and `main`. Record each host result and the tested revision. A workflow definition, a cross-compiled object or a result from another host does not establish a pass.

Use phases 1 through 6 for the existing language and compiler baseline. Phase 7 covers native desktop execution. This version is complete when the baseline passes `make verify` and all three hosts pass the desktop checks on the same revision. Additional workloads, benchmark targets, embedded experiments, physical boards and interrupt measurements are future work. Earlier reports below preserve their original scope.

## Path to 1.0.0

| Planned versions | Deliverable |
|---|---|
| [0.2.0–0.7.0](release-plan.md#concurrency) | [Go-style channels and tasks](concurrency.md), owned messages, `select`, cancellation, completion and lightweight scheduling |
| [0.8.0–0.13.0](release-plan.md#types-and-collections) | Numeric types, owned collections, dynamic keys, generic types and user-defined interfaces |
| [0.14.0–0.17.0](release-plan.md#projects-and-data) | Local modules, formatting, package tests, writable files, JSON and typed errors |
| [0.18.0–0.20.0](release-plan.md#networking-and-native-integration) | TCP, a loopback HTTP service and a documented desktop C interface |
| [0.21.0–0.23.0](release-plan.md#developer-and-release-tools) | Diagnostic tools, workload testing and installable archives |
| [1.0.0 prereleases and stable](release-plan.md#stabilization) | Compatibility, migration, candidate verification and publication criteria |

Track each target with its own [release evidence](release-plan.md#release-evidence). The 0.1.0 completion figure applies only to the seven phases below. Advance each version only after its own tests pass.

## After 1.0.0

[Published Gown 1.0.0](release-plan.md#final-distribution) completed 26 of 26 milestones. The owner replaced the historical release sequence on 2026-12-31. Preserve its [comparisons](go-release-index.md) and [prior work](go1-port-log.md). Work directly from the [stable source](go-language-plan.md). A Go version identifies the input. A Gown release needs its own evidence.

## How to continue

Check the [release result](go-release-progress.md#release-result) first. For unfinished work, resume [the active branch](../CONTRIBUTING.md#release-branches) at the [first open item](go-release-progress.md#current-checkpoint). Check local work, remote heads and pending jobs before editing. Use the [32-item plan](go-implementation-plan.md) in numerical order. For every change, record the source, smallest accepted and rejected cases, behavior, diagnostic, remaining limits and exact revision. Review explicit paths, check the staged diff, commit, push and confirm the remote revision. Recheck the corrected SHA after a failure.

Record a demonstration after every four items. Continue directly through reviews, successful jobs and commits. Work on independent items while a prerequisite is pending. On `stop` or `pause`, save the [handoff](go-release-progress.md#resume-in-order) and suspend work. On `resume`, reconcile local and hosted results and continue. Only publish after all work passes the [release checks](go-language-plan.md#release-checks), then verify remote main, the tag and branch cleanup.

### Hourly report

Report in Korean on the hour in `America/New_York` during active development. Use current evidence even during editing, builds, pushes or hosted checks. Check the last delivered hour and next deadline at startup, on resume, around long commands and before publishing. Bound waits by the next deadline. Report a missed active hour immediately. A preview leaves the deadline unchanged. Send a single report even when progress is unchanged, then continue working.

The layout below illustrates a report. Replace the sample figures with verified data.

```text
YYYY-MM-DD HH:00 New York · go1.27.5 · stage 1/8 · item 01/32
Current  ██████░░░░  60%    Item and next observable result
Finish   HH:MM–HH:MM        Local date if needed, confidence and dependency
Overall  ░░░░░░░░░░   0%    0/32 accepted · prior plan 26/26
Release  Estimate pending   Comparable completion data needed
Branch and SHA · Windows · Ubuntu · macOS · installation · archives
Last fully verified revision and any remaining blockers
```

Each of the original 32 work items earns 20 points per verified step. Record the source and reproducer, implement the change, verify tests and documentation, publish the revision with at least one passing desktop job, then confirm the complete acceptance criteria on one SHA. That final step requires all three desktops, three clean installations and archive qualification. Item 32 also requires verified publication and branch cleanup. Reopen a step if later evidence invalidates it. Show the current work separately from any earlier item awaiting checks.

Calculate overall completion from accepted items divided by 32, rounded to the nearest percent. Use ten cells per bar. Reserve 100 percent for complete acceptance. The archived index, elapsed time, commit count and old release totals carry no credit.

Base the current task estimate on remaining work, observed job durations and queue delays. Name the result being estimated and update expired windows. Forecast the release separately using measured results for comparable work. Explain any uncertainty or missing observations. Never extrapolate from file counts or progress bars.

After sending a report, record its UTC hour, delivery time, next deadline, target, stage, item, both percentages, estimates, evidence and current action in `target/gown-progress.json`. The UTC hour distinguishes repeated local hours. The active session and hourly reminder share this record. Keep the latest checkpoint in the [tracked log](go-release-progress.md). A paused period incurs no missed reports. Resume reporting at the next active hour.

#### Standard library follow-up

The current goal is to port the Go standard library to Gown. Use [the library plan](standard-library.md#implementation-order) as the active denominator. At minute zero of every New York hour, send a graphical report in this chat before continuing the next action. This applies even during a build, a push or a workflow run. Give an update even if the results have not changed. Store the actual delivery time after sending it. The active session and its reminder use the same UTC hour key to avoid duplicate reports.

Start with the total public packages, available paths and remaining paths. Give the active package, its [work order](stdlib-order.json) position and its [compiler-checked API references](standard-library.md#package-order-and-measurements) over the pinned public names. Include a bar, percentage to one decimal place, counts by group and the outstanding total. Use a pending label for missing measurements. Keep API behavior and host checks separate.

Use ten cells per bar and include the numerical values. For each active workstream give the release identifier and ordinal, step number and total, current task, percentage from 0 through 100, and the estimated local completion window with basis and confidence. Label estimates. A 100% step requires its acceptance evidence. Show the completed original release separately. Distinguish the development catalog, the last fully verified revision and the default installed build. Import counts measure paths only. Individual functions, methods and behavior need their own evidence. Keep Windows, Ubuntu, macOS, standalone installations, archive qualification and Homebrew results tied to the exact commits.

```text
New York time · Gown version · release number / total
Package order        71/180  time
Package API names   109/145  ███████▌░░  75.2%  36 open
By group             58/84 functions and methods, 46/46 constants and variables
                      5/8 types, 0/7 public fields
Original release     32/32   ██████████ 100%  accepted
Active library step  10 of 14 · clocks, synchronization, contexts, atomics and testing
Within step 10 only          ██░░░░░░░░  20%  estimated
Development paths    81/180  ████▌░░░░░  45%
Verified paths       76/180  ████░░░░░░  42%  all seven jobs
Installed paths      45/180  ██▌░░░░░░░  25%
Full API coverage    Pending symbol and behavior audit
Task and ETA       Current change, time range, evidence and uncertainty
Checks             Active branch and SHA, per-host results and last verified SHA
```

This is an illustrative layout. Replace the values with current evidence. After sending each hourly report, append a concise English entry to the [hourly log](go-release-progress.md#standard-library-hourly-log). Record the local hour, actual delivery, next deadline, progress bars, ETA, evidence and pending work. Include the log with the next checkpoint. Keep previews separate. A pause suspends reports. On resume read the saved checkpoint, continue immediately and report on the next active hour.

## Seven phases

The [role definitions](../AGENTS.md) assign numbers 1 through 8 to architecture, frontend, types, memory safety, LLVM, QA, platforms and runtime. Each phase pairs the lead with three specialists when parallel work is requested. Keep independent verification separate from implementation where needed.

| Phase | Roles | Current evidence | Completion criteria |
|---|---|---|---|
| 1. Language and memory model | 1, 2, 3, 4 | [Paths, movement, joins, cleanup and examples](ownership-contracts.md) documented | Compare future implementations with both accepted and rejected examples. |
| 2. Basic compiler | 1, 2, 3, 5 | [Structs and methods](../examples/fields.gown), [arrays and loops](../examples/arrays.gown), [zero values and branches](../tests/pass/branches.gown) run at O0 and O2 | Complete for integer fields and fixed integer arrays. |
| 3. Ownership and borrowing | 1, 3, 4, 6 | [Move and view checks](../compiler/gownc/tests/buffers.rs), field loans, last uses across control flow and [release counts](../tests/memory.py) | Reject moved uses, invalidated views and escaping locals. Verify cleanup per exit. [Borrowed results](../compiler/gownc/tests/views.rs) support one surviving input. Read-only files support deferred closes and [record ownership](../examples/file-record.gown). [User-defined cleanup](../examples/cleanup.gown) runs before field release. [Fallible cleanup](../examples/fallible-cleanup.gown) returns its error on a direct call. |
| 4. LLVM and host interfaces | 1, 5, 7, 8 | [C calls](../tests/platform/bridge.gown), [record layouts](../tests/platform/layout.gown) and [callbacks](../tests/platform/callbacks.gown) | Emit verified IR, link with host Clang and execute native programs. New foreign layouts and cross-target experiments are optional. |
| 5. Standard packages | 1, 3, 4, 8 | [Bundled packages](../examples/packages.gown), [file reads](../examples/read-file.gown) and [API cases](../tests/api.py) | Pass the 25 original API cases and support local packages, owned buffers and file reads on the release hosts. |
| 6. Performance and robustness | 1, 4, 5, 6 | [Compiler mutations](../compiler/gownc/tests/mutations.rs), [memory tests](../tests/memory.py) and [benchmarks](testing.md) | Keep acceptance, rejection and cleanup tests passing. Retain the benchmark results as measurements. |
| 7. Desktop execution | 1, 5, 6, 7 | [Windows, Linux and macOS jobs](../.github/workflows/desktop.yml) with a [shared runner](../tests/desktop.py) | Build and run the compiler and its programs, preserve existing output files and reject invalid code on each OS. |

[Field borrowing tests](../compiler/gownc/tests/aggregates.rs) distinguish separate fields, repeated access to one field and whole-struct access. The [API runner](../tests/api.py) also checks the original `TwoFields` and `TwoMutable` sources with simultaneous assignment.

## Implementation progress

[Shared results](../examples/views.gown) now cover `ViewLastUse`, `ViewAfterReset`, `LocalEscape` and `Snapshot`. `NoAlloc` uses `uint32` in the `core` profile. The [diagnostic regressions](../compiler/gownc/tests/diagnostics.rs) require source errors to stop compilation before LLVM emission. Invalidated borrows, moved owners and escaping views identify related locations.

[MapValue](../examples/maps.gown) completes P0 for the original cases. [Runtime keys](../examples/names.gown) extend that work to string and scalar keys, stored owners, iteration and removal with ownership transfer.

P1 includes [integer decoding](../src/encoding/json/json.gown), multiple return values and error propagation. `ImmutableOutput` rejects a shared output and `ReadOnlyStillOwned` preserves the input. [Owned string paths and `os.ReadFile`](../examples/read-file.gown) support host file input, including missing-file matching. The [file probe](../tests/files.py) verifies read and close failures.

[LoadUser](../examples/load-user.gown) now reads tagged integer and owned string fields. Its unmodified function handles valid, malformed and missing files. The [object tests](../tests/json_objects.py) check Unicode, rollback and cleanup on every input.

[FirstLine](../examples/first-line.gown), `DropBranch` and `ReadPartial` complete the P1 execution cases. The [handle probe](../tests/handle_probe.c) checks close counts and order. `DeferredMove` and `NextScan` fail at the original anchors before IR emission.

[Register](../examples/http.gown) starts P2 with offline route matching and request-scoped callbacks. [Multiple routes](../tests/pass/http-routes.gown) cover method and path mismatches, header replacement, status codes and owned response bodies.

[UserName](../examples/sql.gown) runs against a test driver with a single row and a missing ID. [Row tests](../tests/pass/sql-rows.gown) check transfers, failed scans, discarded results and cleanup.

[WriterEscape](../tests/fail/writer-escape.gown) completes P2. The lifetime check rejects the detached call at `go` and identifies the borrowed writer. [Task diagnostics](../compiler/gownc/tests/tasks.rs) distinguish escaping arguments from calls that need a future runtime.

The [C bridge](platform-abi.md) accepts integer borrows in both directions. The host probe checks four-byte alignment and the Thumb image checks pointer writes with adjacent guard words. [Overlapping pointers](../tests/fail/abi-alias.gown) fail before linking. The [layout probe](../tests/platform/layout.c) checks two signed fields shared through `@repr(C)`. The [generated callback](../tests/platform/callback.gown) passes the original handwritten IR harness and runs in the Thumb emulator.

In phase 5, [generic borrows](../examples/generic-borrows.gown) preserve permissions for `any`, `comparable` and `cmp.Ordered`. [Index tests](../tests/pass/generic-indices.gown) verify that inference evaluates each argument once. The [import tests](../compiler/gownc/tests/imports.rs) compare IR with and without aliases across all fifteen packages. [Slice operations](../tests/pass/slices.gown) add search, comparison, ordering checks and in-place reversal. Exact versions resolve offline. Version ranges and remote modules remain open.

In phase 6, [the coverage runner](../tests/fuzz/run.py) compares validation and emission on generated source. [The sorting benchmark](../tests/bench/sort-reference.json) adds a second workload. In phase 7, the [device model](../tests/platform/device.py) checks six transfer paths against the exact sequence of reads and writes.

Phase 3 covers [file-owning records](../tests/file-records.gown) across moves, replacement, failed acquisition, discard and early return. A live field borrow prevents replacement. [Automatic cleanup](../tests/pass/drop-paths.gown) uses `@drop(Method)` on a struct and a shared receiver with no result. [Rejection tests](../compiler/gownc/tests/cleanup.rs) cover wrong signatures, invalid explicit calls, conflicting borrows and invalid transfers.

Phase 4 now covers [mixed-width C records](../tests/platform/mixed.gown). The [host harness](../tests/platform/mixed.c) checks 24-byte and 12-byte strides, field offsets, alignment, unsigned wraparound and neighboring records at O0 and O2. A [live field loan](../tests/fail/abi-field-loan.gown) excludes a mutable call on the whole record.

[Two-argument callbacks](../examples/binary-callbacks.gown) preserve argument order, signed and unsigned widths, and forwarding. [The C harness](../tests/platform/callbacks.c) checks calls in both directions, and [rejection tests](../compiler/gownc/tests/callbacks.rs) cover signature mismatches and escapes.

Phase 5 [explicit type sets](../examples/type-sets.gown) preserve inferred and explicit calls with value, shared or exclusive arguments. [Specialization tests](../compiler/gownc/tests/packages.rs) verify the emitted instance set and reject duplicate aliases, excluded types and invalid operations in unused instances.

The [local package example](../examples/local/main.gown) uses explicit sources and a shared dependency. [CLI tests](../tests/local_packages.py) check the generated code, callback symbols and diagnostics against the defining file. [Resolver tests](../compiler/gownc/tests/local_packages.rs) cover aliases, cycles, profiles and borrow conflicts across calls.

[Imported generic calls](../examples/local/generic.gown) preserve aliases, constraints and permissions through direct and transitive imports. The tests check both explicit and inferred arguments, single evaluation of indices, overlapping borrows and bad specializations inside dependencies.

[Local struct types](../examples/local/records.gown) preserve identity, field visibility, methods and automatic cleanup across package boundaries. [The C harness](../tests/platform/layout.c) tests both a direct and an imported `@repr(C)` type. Allocation probes check both transferred labels and the CLI checks invalid reuse before code generation.

The [bytes package](../src/bytes/bytes.gown) supports equality, unsigned comparison, prefix and suffix matching, search and containment. The [byte sequence tests](../tests/byte_sequences.py) compare 4,096 input pairs at both optimization levels. The [borrow regression](../tests/fail/bytes-reset.gown) rejects a reset before the final search.

Phase 6 [coverage testing](../tests/fuzz/run.py) now mutates entry files and dependencies independently. The [driver](../tests/fuzz/driver.rs) compares complete diagnostics, validates primary and related locations against the selected source and checks both imported and single-file programs. Saved cases preserve the original source bytes and ordered path mappings for replay.

The phase 6 [matrix benchmark](../tests/bench/matrix.gown) checks 5,000 products against an independent reference. [Raw observations](../tests/bench/matrix-reference.json) and [measurement notes](testing.md#cross-language-benchmarks) cover one arm64 host. A second host still needs an independent run.

Phase 7 [synthetic interrupt delivery](platform-abi.md#synthetic-interrupt-delivery) executes the linked Gown handler after 23 peripheral transactions per optimization level. The harness checks the interrupted transfer against its baseline and validates the suspended state. No physical board or vendor adapter is configured in this project. Board execution and timing remain open.

The compiler accepts [file constants](../examples/constants.gown) in functions, array lengths and indices. The [constant tests](../compiler/gownc/tests/constants.rs) cover local imports, long dependency chains, invalid addresses, cycles, overflow and bounds errors.

[Constant groups](../examples/constant-groups.gown) support `iota`, omitted initializers and discarded entries. Overflow in a [repeated expression](../tests/fail/const-repeat.gown) marks the failing entry and the original initializer.

[Named results](../examples/named-results.gown) support zero values, grouped names, explicit returns and bare returns. [Result tests](../compiler/gownc/tests/results.rs) verify owner transfers, hidden names, reinitialization and deferred close reservations.

[Integer conversions](../examples/conversions.gown) reject out-of-range constants and provably invalid locals before emitting IR. [Core profile tests](../tests/platform/conversions.c) cover narrowing and widening at both host optimization levels. The same code compiles for Cortex-M4.

[Unsigned JSON decoding](../examples/json-uint32.gown) supports scalar destinations and mixed records. [Integer tests](../tests/json_integers.py) check the range, signs and syntax at both widths. [Object tests](../tests/json_objects.py) require balanced allocations and unchanged fields on every error.

Phase 3 [static value checks](../compiler/gownc/tests/diagnostics.rs) reject invalid indices and conversions through fixed array elements and integer fields. [An array offset](../tests/fail/array-index.gown) and [a moved record](../tests/fail/record-value.gown) reproduce both diagnostics. Unknown writes and disagreeing branch results retain runtime guards.

Phase 3 [fallible cleanup paths](../tests/pass/close-paths.gown) cover replacement, discard, transfer, reinitialization and early returns. Explicit cleanup consumes an owner even when the method fails. [File records](../tests/close-records.gown) preserve the method error and release both files after a second failure in field cleanup.

[Deferred record cleanup](../examples/deferred-cleanup.gown) runs in reverse registration order alongside file closes. The [handle test](../tests/close-records.gown) observes the active file count from each deferred method. The [reservation tests](../compiler/gownc/tests/cleanup.rs) allow field access and reject whole-owner replacement, movement and repeated cleanup.

Phase 4 [fixed array borrows](platform-abi.md#fixed-array-pointers) preserve integer width, static length and access mode across C calls. Tests exercise whole-array copies at four-byte alignment and reject overlapping access. Both optimization levels produce Cortex-M4 objects.

The phase 4 [callback example](../examples/callback-events.gown) supports no-argument and result-free functions. A [host probe](../tests/platform/callbacks.c) checks exact event order and mixed argument widths in both directions. The compiler rejects invalid forwarding, captures, use of the entry point and detached invocations.

Phase 5 [imported callbacks](../examples/local/callbacks.gown) resolve a public function once across two import aliases. [Package tests](../compiler/gownc/tests/local_packages.rs) check symbol identity, colliding short names, private functions and mismatched signatures. CLI failures point to the callback argument in the calling file.

Phase 5 [generic callback selection](../examples/generic-callbacks.gown) checks the complete expected signature against the permitted instances. [Imported cases](../compiler/gownc/tests/local_packages.rs) preserve permissions and source locations through aliases and dependencies.

The [saved length regression](../tests/fail/saved-length.gown) now fails at the index with a note at the original length read. [Boundary tests](../compiler/gownc/tests/diagnostics.rs) cover aliases, capacity, branches, loops and invalidation on growth. Different string fields retain independent bounds.

Phase 6 [generated bounds tests](../tests/bounds.py) use independently computed expectations for signed and unsigned arrays, byte buffers, views and clones. At each optimization level, 348 functions produce 696 checked results. All 260 invalid programs must fail at the expected line and column without emitting IR. Run `make bounds` directly or as part of `make verify`.

Phase 7 [array emulation](platform-abi.md#emulated-array-access) exercises the actual linked Gown exports with four successful updates and four invalid indices at each optimization level. The test checks guard values, register preservation and the trap instruction. It does not test a physical fault handler.

The phase 7 [conversion probe](platform-abi.md#emulated-integer-conversions) verifies five round trips and four narrowing traps per optimization level in the linked Cortex-M4 image. It checks the high result word even when the incoming register contains a nonzero value.

The phase 7 [event probe](platform-abi.md#emulated-event-callbacks) observes four read, report and completion sequences at each optimization level. The emulator checks the exact entry order, stack alignment, mixed-width arguments, memory guards and saved registers.

Phase 7 [freestanding C calls](platform-abi.md#freestanding-c-records) cover both mixed-width and word-only record layouts. The C caller, Gown export and C callback run together in the linked image. The compiler continues to reject direct C imports under `core`.

Phase 5 [offline discovery](../examples/local/discovery.gown) accepts `--package-root DIR` with all four CLI actions. Explicit mappings take precedence. [Loader tests](../compiler/gownc/tests/local_packages.rs) verify that shared dependencies load once and that errors in discovered files preserve the correct source index.

Phase 6 [package discovery fuzzing](../tests/fuzz/driver.rs) compares the in-memory loader with explicit mappings, including graphs that visit packages in a different order. The runner starts with six valid and seven invalid graphs in addition to single-file inputs. A 4,096-mutation run with seed 2741 accepted 959 and rejected 3,137 inputs without a mismatch.

Integer [division and remainder](../examples/division.gown) support checked constant expressions and both integer widths. The [zero-divisor tests](../compiler/gownc/tests/division.rs) reject known failures before emission. The host harness checks 212 input pairs per optimization level. The midpoint calculation in binary search can now use ordinary integer division.

Phase 5 [binary search](../examples/binary-search.gown) accepts shared sorted integer buffers and views. A [linear reference](../tests/binary_search.py) checks the first matching or insertion index and the presence flag in 1,536 cases at each optimization level. [An early write](../tests/fail/search-loan.gown) fails before emission.

[Partial result discards](../examples/discard-results.gown) accept `_` for individual results of calls and map lookups. Retained names are fresh. The [ownership tests](../compiler/gownc/tests/results.rs) reject reusing moved arguments. The [handle probe](../tests/discard-files.gown) verifies immediate cleanup before the next statement.

[Multiple-result conditional initializers](../examples/if-results.gown) scope a single call or map lookup to the condition and its branches. The [file probe](../tests/if-files.gown) checks early returns, loop exits, failed acquisition and immediate discards. [Scope errors](../tests/fail/if-result-scope.gown) stop code generation.

Phase 6 [result cleanup generation](../tests/result_cleanup.py) runs in `make memory` and `make verify`. All eight subsets of three owned results follow early and normal exits. The test checks 48 ordered releases at each optimization level and 24 compile-time failures for moves and escaping views.

Phase 5 [`strconv.Atoi`](../src/strconv/strconv.gown) reads a shared string and returns a signed integer and an error. [Independent expectations](../tests/atoi.py) cover 196 inputs at each optimization level. A [moved string](../tests/fail/atoi-moved.gown) fails before code generation.

Phase 5 [shared string search](../examples/string-search.gown) provides five operations with UTF-8 byte offsets and no retained reference. [The runner](../tests/string_search.py) verifies 2,500 input pairs at O0 and O2. A [live search loan](../tests/fail/string-search-loan.gown) blocks replacement.

Phase 5 [exact local versions](../examples/local/versioned.gown) select one source per path across direct and transitive imports. The [CLI tests](../tests/local_packages.py) compare emitted IR with explicit mappings and reject conflicting pins and missing versions. The source tree supplies the files.

Phase 6 [sorted lookup](../tests/bench/lookup.gown) checks 250,000 first positions and membership results against an independent checksum. The [measurements](testing.md#sorted-lookup) fall within the absolute 10% target for Rust and outside it for C and C++ on one host.

Phase 6 [fixed-array sums](../tests/bench/sum.gown) traverse the same 32 KiB input through four separately compiled kernels. The [measurements](testing.md#fixed-array-sum) meet the absolute 10% target for C and C++ on this host. The difference from Rust exceeds the target.

Phase 6 [UTF-8 search](../tests/bench/text.gown) checks all 91 start positions and then measures 100,000 searches with no allocation. All three [time differences](testing.md#utf-8-search) were within 10% on one host.

Phase 6 [buffer allocation](../tests/bench/allocate.gown) checks 100,000 acquisitions and releases per implementation in a separate run. All three [timing comparisons](testing.md#buffer-allocation-and-release) were within 10% on one host.

Phase 6 [borrowed records](../tests/bench/record.gown) combine three mixed-width fields in one million C ABI calls per sample. All three [median differences](testing.md#borrowed-c-records) were below 0.2% on one host.

Phase 6 [peak resident memory](testing.md#peak-resident-memory) records five fresh processes per implementation and workload. The [180 observations](../tests/bench/rss-reference.json) cover one macOS arm64 host. Independent-host timing, Linux memory measurements and physical board checks remain open.

Phase 6 [generated package graphs](../tests/local_packages.py) check 24 exact version selections at O0 and O2. They compare discovery with explicit mappings and reject 15 invalid configurations across all four CLI actions.

Phase 4 [mixed-width callbacks](../examples/multi-callbacks.gown) support up to eight integers. The [signature tests](../compiler/gownc/tests/callbacks.rs) check ordered argument widths, result types and invalid forwarding. The [host C harness](../tests/platform/callbacks.c) exercises both directions at O0 and O2.

Phase 7 [stack arguments](platform-abi.md#stack-arguments-in-callbacks) cover mixed-width callbacks with three and four inputs. Both linked Thumb images preserve the signed result and the caller's state in all five cases.

Phase 5 [comparator operations](../examples/comparator.gown) extend sorting, order checks and binary search to typed synchronous callbacks. The [runner](../tests/binary_search.py) checks 128 sort round trips and 4,608 searches per optimization level. Bundled callback symbols retain their defining package.

Phase 5 [`strings.Clone`](../examples/string-clone.gown) returns independent UTF-8 storage. The [runner](../tests/string_search.py) checks 50 inputs after moves and replacement. Allocation probes check both success and a forced failure.

Phase 3 [clone bounds](../tests/pass/clone-bounds.gown) preserve known lengths across copies and in-place permutations. A [two-byte string access](../tests/fail/clone-bounds.gown) outside that length fails with `E104` before code generation. Unknown lengths retain runtime checks.

Phase 6 [generated clone cases](../tests/bounds.py) add 110 valid functions and 62 invalid programs. Integer and byte copies keep their contents across independent growth and replacement. String checks use the UTF-8 byte length.

Phase 3 [dynamic clone bounds](../tests/fail/clone-end.gown) reject a saved end used on an equal-length copy and identify the read site. [Regression tests](../compiler/gownc/tests/diagnostics.rs) cover full views, chains of copies, mutable calls and control-flow joins. Generated programs also exercise both owners after independent growth.

Phase 5 [reverse byte search](../examples/bytes.gown) supports owners, full views and empty patterns. [Binary probes](../tests/byte_sequences.py) cover all 4,096 input pairs at both optimization levels. The example also checks fresh views after a reset.

Phase 5 [predicates](../examples/predicates.gown) accept a Boolean result on Gown callbacks. [Tests](../compiler/gownc/tests/callbacks.rs) cover forwarding, generic selection, mixed input widths and rejection of mismatched results. Mapped packages preserve the result type under import aliases.

Phase 5 [predicate searches](../examples/predicate-search.gown) stop at the first match or skip the callback entirely on empty input. The [runner](../tests/binary_search.py) checks 256 pairs of positions and membership results per optimization level. [Borrow diagnostics](../tests/fail/predicate-loan.gown) identify the write and both ends of the live view.

Phase 5 [pairwise comparisons](../examples/compare-func.gown) accept two shared inputs and preserve the first nonzero comparator result. The [independent checks](../tests/binary_search.py) compare four operations on 16,384 ordered pairs at O0 and O2. Writes to either input through a live loan fail before code generation.

Phase 6 [predicate generation](../tests/predicates.py) executes all 511 integer signatures through eight inputs. Direct and forwarded callbacks produce 2,044 checked results per optimization level. [Compiler tests](../compiler/gownc/tests/callbacks.rs) check 4,097 mismatches, with 189 also checked through both CLI commands.

Phase 7 [internal predicates](platform-abi.md#internal-predicates) run behind an integer-only entry point. Five host cases and 20 emulated Cortex-M4 cases check both outcomes at O0 and O2. Physical board execution remains open.

Phase 3 [dynamic allocation sizes](../tests/fail/make-end.gown) preserve a saved length or capacity through `make`. The checker distinguishes equal lengths from a larger capacity and retains runtime checks after independent growth. The [generator](../tests/bounds.py) covers both integer and byte buffers.

Phase 3 [capacity bounds](../tests/fail/capacity-index.gown) reject guaranteed failures even after a join loses the exact length. Generated byte and integer cases also exercise zero capacity, growth and valid last-element reads.

[Short-circuit expressions](../examples/short-circuit.gown) support `&&` and `||` in conditions, values and constants. [Compiler checks](../compiler/gownc/tests/logic.rs) preserve bounds, loans and move diagnostics through expression joins. [Cleanup probes](../tests/pass/short-cleanup.gown) exercise skipped and executed calls.

Phase 6 [Boolean truth tables](../tests/logic.py) cover 768 exact call traces at both optimization levels. Another 192 conditional moves fail before code generation. The runner compares both the use site and the earlier transfer.

Phase 7 [conditional array access](platform-abi.md#emulated-array-access) checks [both logical operators](../tests/platform/arrays.gown) through host C and emulated Thumb calls. Four updates and ten skipped accesses preserve the expected row and guards per target and optimization level. The unguarded invalid accesses still trap.

Phase 6 [guarded writes](testing.md#guarded-writes) exercise 193 possible starting indices and one million attempted updates. All four implementations agreed with the independent checksum. Median differences from C, C++ and Rust were within 2% on one macOS arm64 host.

Phase 5 [string counting](../src/strings/strings.gown) handles non-overlapping matches and empty patterns at Unicode code point boundaries. The [runner](../tests/string_search.py) compares 2,500 input pairs at O0 and O2. The [example](../examples/string-search.gown) retains its two allocations and two releases.

Phase 5 [byte counting](../src/bytes/bytes.gown) accepts owners and full views. The [binary runner](../tests/byte_sequences.py) checks 4,096 pairs and 65,536 UTF-8 prefixes at each optimization level. Malformed sequences advance one byte. Resetting a borrowed buffer before its last count fails with `E201`.

Phase 3 [caller-supplied lengths](../tests/fail/make-size.gown) now reject an index equal to the unchanged size argument. The [diagnostic tests](../compiler/gownc/tests/diagnostics.rs) cover copies, references, mutable calls, clones, moves and control flow. The error identifies both the access and the allocation.

Phase 3 [caller-supplied capacities](../tests/fail/make-capacity.gown) reject access at a dynamic capacity argument without assuming the buffer is full. [Generated cases](../tests/bounds.py) verify that appending to a full buffer permits access at its previous capacity.

Phase 3 [capacities from another buffer](../tests/fail/capacity-source.gown) track the original length or capacity through full views and saved values. [Tests](../tests/bounds.py) check independent growth, replacement and valid use of spare space on both integer and byte buffers.

Phase 4 [eight-input callbacks](../tests/platform/multi.gown) preserve mixed widths through forwarding and host C calls in both directions. [Compiler tests](../compiler/gownc/tests/callbacks.rs) cover 504 width combinations from three through eight inputs. Forwarding errors identify the differing input. Both Cortex-M4 objects compile.

Phase 7 [eight-input callbacks](platform-abi.md#stack-arguments-in-callbacks) preserve all six stack arguments and both register inputs in each linked image. A [Thumb immediate probe](platform-abi.md#thumb-decoder-checks) reproduces and checks a rotation error in the test emulator. Board execution remains open.

Phase 3 [offset indices](../tests/fail/offset-end.gown) reject nonnegative additions to live length and capacity bounds. [Tests](../compiler/gownc/tests/diagnostics.rs) cover signed wrapping and allocation sizes that genuinely extend the valid range.

Phase 5 [string comparison](../examples/string-search.gown) returns a three-way ordering over unsigned UTF-8 bytes. The [independent runner](../tests/string_search.py) covers all 2,500 pairs at O0 and O2. The [allocation check](../tests/memory.py) still reports two acquisitions and two releases.

Phase 3 [scalar offsets](../tests/fail/offset-size.gown) reject indices above an unchanged integer length or capacity. The [bounds generator](../tests/bounds.py) also tests two appends and larger allocations where the same expression becomes valid.

Phase 3 [saved allocation sizes](../tests/fail/saved-allocation.gown) survive changes to the original buffer. [Tests](../compiler/gownc/tests/diagnostics.rs) cover moves, replacement, mutable calls, copies, offsets and control-flow joins while preserving valid fresh reads and independent growth.

Phase 5 [generic locals](../examples/generic-locals.gown) support zero initialization and explicit initializers in nested blocks. [Tests](../compiler/gownc/tests/packages.rs) check shadowing, live loans, imported bodies and errors in unused instances.

Phase 5 [scalar generic results](../examples/generic-results.gown) preserve named and unnamed result lists, including [exported pairs](../examples/local/generic.gown). [Tests](../compiler/gownc/tests/packages.rs) check type positions, discards, callback mismatches, arity and live loans.

Phase 5 [mixed generic inputs](../examples/generic-inputs.gown) select an instance from the first input that uses the type parameter. The [import tests](../tests/local_packages.py) check mixed-width callbacks, and [loan tests](../tests/fail/generic-input-alias.gown) cover conflicts between fixed and inferred borrows.

Phase 6 [generated generic calls](../tests/generics.py) compare 2,916 outputs across 486 calls at O0 and O2. All four CLI actions agree on 90 rejected calls and emit no code.

Phase 7 [generic helpers behind C exports](platform-abi.md#generic-helpers-behind-c-exports) preserve the two scalar C signatures. The host and linked Thumb images pass 75 updates and skips each at O0 and O2. Physical board execution remains open.

Phase 3 [allocation order](../tests/fail/make-order.gown) rejects impossible length and capacity pairs sourced from an integer or a buffer. The [bounds generator](../tests/bounds.py) checks 36 such failures alongside valid equal and spare capacities.

Phase 3 [offset limits](../tests/fail/make-offset.gown) enforce a known capacity and the element limit for nonnegative source bounds. [Tests](../compiler/gownc/tests/diagnostics.rs) accept empty inputs at the limit, signed parameters and changed values.

Phase 5 [stable comparator sorting](../examples/stable-sort.gown) preserves the order of tied values with constant working space. [Tests](../tests/binary_search.py) compare 128 stable sequences at O0 and O2, including the signed extremes.

Phase 6 [integer sorting](../src/slices/slices.gown) bounds ordinary sorts to O(n log n) work. The [runner](../tests/sort_inputs.py) checks 288 cases against `qsort`. On 4,097 reversed elements, heap sort uses 52,738 element writes at O0 and O2. Stable binary insertion preserves ties with 8,394,752 writes on that input.

Phase 3 [reduced lengths](../tests/fail/reduced-size.gown) and [capacities](../tests/fail/reduced-capacity.gown) carry signed offsets. The [bounds generator](../tests/bounds.py) checks the first invalid index, the previous valid element and large offsets that wrap to a valid access.

Phase 3 [widened sizes](../tests/fail/wide-size.gown) and [narrowed ends](../tests/fail/narrow-end.gown) retain their identity after successful conversions. [Tests](../tests/bounds.py) also execute unsigned arithmetic that wraps to a valid index.

Phase 3 [unrelated bounds](../tests/fail/offset-array.gown) reject offsets at or above an independent target’s length or capacity. The [test generator](../tests/bounds.py) covers arrays, buffers, strings and full views at O0 and O2.

Phase 4 [native callback coverage](../tests/platform/callback_widths.py) includes all 511 input width lists and four result forms. All 5,110 calls per optimization level pass in the host C harness, and 90 incompatible forwarders fail before emission.

Phase 7 [mixed callback layouts](platform-abi.md#stack-arguments-in-callbacks) add 15 calls per linked image with five, six and seven inputs. The emulator checks live arguments at entry, guard bytes and saved registers at return. Physical interrupt and board tests remain open.

Phase 5 [explicit type forwarding](../examples/generic-forward.gown) supports local and [imported calls](../examples/local/generic.gown). The [tests](../compiler/gownc/tests/packages.rs) cover unsigned literal context, indexed borrows, literal scopes and unused invalid callers.

Phase 5 [`cmp.Compare` and `cmp.Less`](../src/cmp/cmp.gown) support both integer widths and all three profiles. The [runner](../tests/generics.py) checks 89 pairs directly and through callbacks. Imported constraint failures use the caller’s alias.

Phase 5 [integer extrema](../examples/extrema.gown) use shared owners and views. [Tests](../tests/binary_search.py) cover 508 results, including first ties. Known empty inputs fail at compile time and four dynamic cases reach the checked trap at both optimization levels.

Phase 5 [map snapshots](../examples/map-clone.gown) preserve key identity and return independent owners. [Compiler tests](../compiler/gownc/tests/maps.rs) cover aliases, profiles and invalid access. The [external allocator probe](../tests/memory.py) checks releases and a failing clone.

Phase 5 [map equality](../examples/map-equal.gown) accepts shared aliases and distinguishes a missing key from a stored zero. The [dictionary model](../tests/maps.py) checks all 15,625 ordered pairs of 125 inputs, including both signed limits.

Phase 5 [map merging](../examples/map-copy.gown) checks disjoint borrows before emission. The [runner](../tests/maps.py) verifies 15,625 merges. The [allocator probe](../tests/memory.py) tests failure during destination growth.

Phase 5 [map predicates](../examples/map-predicate.gown) use the existing callback checks. The [runner](../tests/maps.py) verifies 31,250 results per optimization level. The trace checks argument order, early return and skipped callbacks.

Phase 3 [map facts](memory-model.md#static-bounds-and-dimensions) feed the existing index, size, byte and divisor checks. [Regressions](../compiler/gownc/tests/maps.rs) cover moved and cloned maps, overwrites, deleted keys, branches, loops and unknown writers.

Phase 3 [map merges](../compiler/gownc/tests/maps.rs) preserve known keys and apply overwrites. An independent model checks 243 rejected accesses and 243 legal neighbors. A [negative allocation](../tests/fail/map-copy-size.gown) fails with `E105`.

Phase 3 [partially known maps](../tests/pass/map-partial.gown) retain individual entries after joins and track writes and deletions through borrowed parameters. [Tests](../compiler/gownc/tests/maps.rs) verify conservative handling of unknown keys, lengths and merge inputs.

Phase 3 [dynamic map counts](../tests/fail/map-end.gown) identify invalid indices through aliases, saved sizes and independent clones. [Working examples](../tests/pass/map-end.gown) cover changed counts and growth.

Phase 3 [minimum map lengths](../tests/pass/map-min.gown) count distinct keys guaranteed to be present. The checker rejects [impossible indices](../tests/fail/map-min-index.gown) and [oversized allocations](../tests/fail/map-min-length.gown) before emission.

Phase 3 [counts at joins](../tests/pass/map-join.gown) preserve lower bounds and exact counts independently of key identity. The [compiler tests](../compiler/gownc/tests/maps.rs) cover all 64 pairs of three-key sets and updates after branches and loops.

Phase 4 [host record coverage](../tests/platform/record_layouts.py) checks 126 layouts and 642 field offsets, including calls through C and Gown locals. Eighteen invalid programs fail before emission.

Phase 7 [linked record layouts](platform-abi.md#freestanding-c-records) cover 252 calls through C and 1,284 field updates per optimization level on emulated Cortex-M4. The [negative suite](../tests/platform/layout_cases.py) includes 24 target diagnostics. Physical execution remains open.

Phase 5 [buffer copy](language.md#copying-buffer-elements) accepts matching integer and byte buffers, including borrowed views. [Tests](../compiler/gownc/tests/copy.rs) cover disjoint access, profiles, result bounds and unchanged capacities. The allocation probe observes only the original four buffers.

Phase 3 [dynamic copy counts](../tests/fail/copy-end.gown) track the shorter input through clones, allocation sizes, views and spare capacity. [Generated checks](../tests/bounds.py) add 48 rejections and 60 native results at each optimization level.

Phase 5 [string to byte copying](../examples/copy-string.gown) supports literals, string owners, fields, references and returned strings. [Compiler tests](../compiler/gownc/tests/copy.rs) check UTF-8 byte counts, bounds, permissions and ownership. Both native builds release all four allocations.

Phase 6 [copy comparisons](../tests/buffer_copy.py) cover 4,788 transfers and 547,422 outputs at each optimization level, plus 24 pre-emission diagnostics for incompatible or overlapping inputs and missing permissions.

Phase 2 and 3 [range loops](language.md#range-loops) accept named buffers, full views and borrowed call results. [The native example](../examples/range.gown) checks index copies, bytes and empty inputs. [Cleanup checks](../tests/pass/range-cleanup.gown) cover nested loops and all exit paths.

Phase 2, 4 and 7 [fixed array loops](../examples/range-arrays.gown) preserve signed and unsigned elements, including zero-length arrays in Gown. Host C and linked Cortex-M4 tests verify both widths, alignment and unmodified inputs through borrowed array pointers.

Phase 3 [borrowed result storage](../tests/pass/view-results.gown) keeps each descriptor in the caller, preserving the original loan and bounds. Twenty thousand forwarding calls share a single allocation.

Phase 3 [shared subranges](language.md#shared-subranges) support half-open bounds, omitted endpoints, reborrowing, returned views, copies and range loops. [Checks](../compiler/gownc/tests/subranges.rs) cover both widths, invalid endpoints, aliasing and lifetime errors. Eight additional runtime cases trap at each optimization level.

Phase 3 [symbolic slice lengths](../tests/fail/slice-offset.gown) account for offsets from the same scalar or buffer bound. The [generator](../tests/bounds.py) adds 48 invalid accesses and 80 valid results per build.

Phase 3 [returned bounds](../compiler/gownc/src/borrowck/view_bounds.rs) preserve common lengths and remaining capacities through direct calls and imports. [Native tests](../tests/pass/returned-bounds.gown) select two different subranges and forward nested tails under one allocation.

Phase 6 [nested view checks](../tests/subranges.py) cover 6,006 endpoint combinations, 50,160 outputs and 9,108 releases per optimization level, plus 104 located diagnostics.

Phase 3 [writable subranges](language.md#writable-subranges) permit named and inline exclusive borrows, including nested reborrows. [Compiler tests](../compiler/gownc/tests/mutable_slices.rs) reject shared origins, interference, replacement, growth and invalid indices before emission.

Phase 6 [writable view checks](../tests/subranges.py) compare the same 6,006 combinations after nested mutation and restoration. Both builds agree with Python on 186,296 output values and 9,108 releases. Validation and emission agree on 248 diagnostic locations.

Phase 5 [buffer clones](../tests/pass/clone-subranges.gown) call the checked transfer for their element width in an independent package scope. Two original allocations and two nonempty copies account for all four releases.

Phase 5 [transitive subranges](../examples/local/regions.gown) run through both directory lookup and explicit mappings. [The CLI suite](../tests/local_packages.py) checks the two element widths, original owners, three releases and seven invalid programs spanning the entry and both dependencies.

Phase 3 [returned suffixes](../compiler/gownc/src/borrowck/view_bounds.rs) track constant offsets from either end, including nested results. [The double trim](../tests/fail/returned-tail.gown) fails at the first invalid index relative to an unknown original length.

Phase 3 [minimum input checks](../tests/fail/returned-minimum.gown) retain the requirements of intermediate views. Tests cover shorter results, dynamic lower endpoints, common requirements across distinct exits, nested reductions and recursion.

Phase 6 [generated return chains](../tests/subranges.py) cover 196 returned views. The expanded suite compares 186,826 values, 9,304 releases and 540 located diagnostics. A Python range retains the original starting position even for an empty result.

Phase 3 [shared prefix bounds](../tests/fail/prefix-argument.gown) now use the unchanged scalar argument in direct and imported calls. [The compiler tests](../compiler/gownc/tests/subranges.rs) exercise both element widths, reassignment, exclusive access and differing return paths.

Phase 3 [scalar interval checks](../compiler/gownc/tests/interval_arguments.rs) now reject invalid bounds at the actual arguments and preserve both result dimensions. [Package forwarding](../examples/local/regions.gown) reorders arguments across two imports. A test-only C provider supplies unknown bounds for independent runtime trap checks.

Phase 6 [scalar endpoint enumeration](../compiler/gownc/tests/interval_arguments.rs) checks 840 invalid calls and 340 first-invalid indices. The [native sweep](../tests/subranges.py) adds 340 valid calls to the slice tests, now covering 187,866 outputs and 9,324 releases per optimization level.

Phase 6 [subrange copying](testing.md#subrange-copies) compares 250,000 variable-length transfers with Python. Gown, C, C++ and Rust each use two allocations and two releases. The three median differences were below 1% in absolute value on this host. [Peak memory observations](../tests/bench/rss-reference.json) now cover ten workloads.

Phase 3 [counted intervals](../compiler/gownc/src/borrowck/interval.rs) follow a start and signed size through direct addition or a single assignment. The [diagnostic](../tests/fail/window-size.gown) marks both values. A zero size at the end remains valid.

Phase 2 [switch statements](language.md#switch-statements) evaluate scalar tags once and stop at the first matching alternative. [Control flow tests](../compiler/gownc/tests/switch.rs) cover expressionless switches, nested exits, clause scopes and duplicate values. The [cleanup program](../tests/pass/switch-cleanup.gown) exercises 12 owners across four exit paths.

Phase 6 [switch dispatch](../tests/switch.py) compares 1,280 generated call traces, 64 combinations of nested exits and 36 located diagnostics. All 64 hit patterns run at each tag type and default position.

Phase 7 [core switches](platform-abi.md#switch-dispatch) now check nine results and four bounds traps on the host and in Thumb emulation at O0 and O2. The optimized unsigned boundary exposed a [CMP immediate decoder issue](platform-abi.md#thumb-decoder-checks). The harness checks all 3,072 rotated operands and four flags independently.

Phase 3 [borrowed string results](../examples/text-views.gown) support a single surviving source, including a field of a borrowed record, a literal argument or a forwarded call. [Lifetime tests](../compiler/gownc/tests/text_views.rs) cover both orders of two imported packages. The probe counts five owners and no allocations for the views.

Phase 3 [UTF-8 subranges](../examples/text-slices.gown) check ordered endpoints and code point boundaries. [The compiler suite](../compiler/gownc/tests/text_slices.rs) compares direct and returned intervals. Six dynamic traps and [bounded C paths](../tests/pass/text-path.gown) cover runtime behavior.

Phase 5 [`strings.TrimSpace`](../examples/trim-space.gown) uses a shared UTF-8 subrange. [The independent runner](../tests/trim.py) originally checked 1,330 inputs and 25 white space characters with no allocations. The [active Go tables](go-reuse.md#white-space-in-go1275) exclude U+180E and keep 25 space characters. Known input bytes supply static result bounds and code point positions.

Phase 5 [`bytes.TrimSpace`](../examples/trim-bytes.gown) preserves malformed UTF-8 in a read-only view. [The trimming suite](../tests/trim.py) originally compared 66,880 byte lengths, capacities and contents at each optimization level with one allocation and one release.

Phase 3 [known byte literals](../compiler/gownc/tests/byte_literals.rs) retain trimmed lengths, capacities and contents through shared subranges, moves and independent clones. [Mutable updates](../tests/pass/trim-bytes-update.gown) discard stale values. LLVM uses one checked allocation and one copy for a nonempty literal of in-range bytes.

Phase 3 [scalar byte reads](../compiler/gownc/tests/byte_literals.rs) check indices, byte stores and arithmetic through text and buffer views. [The native program](../tests/pass/byte-values.gown) distinguishes a saved integer from subsequent reads of changed storage.

Phase 5 [single-byte searches](../examples/index-byte.gown) work on strings, buffers and views. The two search suites compare 29,184 input and needle pairs in both directions at O0 and O2. Eight dynamic checks cover out-of-range needles and empty input.

Phase 3 [single-byte search results](../compiler/gownc/tests/index_byte.rs) preserve relative offsets through nested views, trimming and cloning. The suite checks 1,024 results, including misses. A known [invalid UTF-8 boundary](../tests/fail/search-split.gown) fails at the slice endpoint.

Phase 3 [pattern searches](../compiler/gownc/src/borrowck/search.rs) check first and last offsets against 65,025 pairs, including overlapping matches. Using a [miss from a shorter view](../tests/fail/pattern-miss.gown) or the [final empty match](../tests/fail/pattern-end.gown) as a byte index now fails before emission.

Phase 3 [counts and comparisons](../compiler/gownc/tests/sequence_results.rs) supply exact integers for known inputs. Compiler tests check 65,025 pairs and all 65,536 two-byte inputs for the empty-pattern rule. The CLI rejects [invalid indexing](../tests/fail/pattern-count.gown) and [division by zero](../tests/fail/pattern-order.gown) before code generation.

Phase 3 [search dimensions](../compiler/gownc/tests/sequence_results.rs) use empty patterns, known lengths, capacities and relative sizes to detect invalid accesses. A [saved match](../tests/fail/pattern-length.gown) preserves the end of its view through element writes. Replacing the owner invalidates the relationship.

Phase 6 [sequence result checks](../tests/sequence_results.py) compare 5,600 known results with Python and dynamic calls at O0 and O2. The suite checks 56 rejected programs and 56 accepted variants, including overlapping views and incomplete UTF-8 sequences.

Phase 3 [identity checks](../compiler/gownc/tests/sequence_results.rs) recognize a repeated descriptor or record field, including a shared alias and a named subrange. Different fields, equal-length slices and modified clones keep independent values. [Subtracting one](../tests/fail/search-self.gown) from an initial match fails before emission.

Phase 3 [full slices](../compiler/gownc/tests/sequence_results.rs) retain identity through repeated whole-range borrows, including a saved end and a forwarded call. The [nested example](../tests/fail/search-full.gown) fails before emission. Independent allocations of the same length remain distinct.

Phase 3 [nested ranges](../tests/fail/search-nested.gown) retain known offsets relative to a common source. This also works for children of a shared view with a dynamic start. [Tests](../compiler/gownc/tests/sequence_results.rs) distinguish shifted intervals, variable starts, unequal lengths and changed clones.

Phase 6 [nested comparisons](../tests/sequence_results.py) cover all 252 nonempty child ranges across the chosen binary and UTF-8 inputs. Both entry points reject division by the comparison result. Moving the comparison window in either direction gives 420 valid native results per optimization level.

Phase 3 [sequence diagnostics](diagnostics.md#locations-and-priority) identify the call that supplied an invalid index or a zero divisor. Both entry points retain the correct file for imports, and conflicting call sites lose only the note.

Phase 3 [computed diagnostics](../tests/fail/search-self.gown) distinguish the originating value from an offset used as an index, byte, size or divisor. Notes on the [string literal](../tests/fail/search-split.gown) and the search call can appear together. Tests cover ambiguous expressions and control-flow joins.

Phase 3 [zero-filled bytes](../compiler/gownc/tests/byte_literals.rs) retain zero values through dynamic ranges, trimming, moves and clones. A maximum-size request uses a single compiler fact. [Updating the original](../tests/fail/zero-byte.gown) leaves the clone unchanged.

Phase 3 [zero-filled searches](../compiler/gownc/src/borrowck/search.rs) evaluate byte offsets, pattern offsets, counts and ordering signs in either operand order. A [known miss](../tests/fail/zero-search.gown) at an unknown length fails before emission. The maximum legal allocation needs no simulated backing store.

Phase 3 [symbolic zero counts](../tests/fail/zero-count-end.gown) and last positions retain their relationship to the end of a dynamic buffer. [Equal-length zero fills](../compiler/gownc/tests/sequence_results.rs) compare equal even across independent allocations. Growth, changed sizes and nonzero writes have separate acceptance cases.

Phase 3 [integer zero initialization](../compiler/gownc/tests/zero_int.rs) now covers scalar references, unknown sizes, nested views, clones, moves and reordering. [Writes through a mutable reference and a sliced argument](../tests/pass/zero-int.gown) invalidate the contents while preserving the length and capacity.

Phase 3 [copy analysis](../compiler/gownc/src/borrowck/limits/sequences.rs) tracks complete transfers of known contents, including zero-filled integer buffers. An [incomplete UTF-8 code point](../tests/fail/copy-byte-value.gown) remains a valid byte prefix. Empty transfers leave previous facts intact. A shorter writable view cannot replace the contents of an entire owner.

Phase 6 [copy checks](../tests/buffer_copy.py) now include 182 known divisors and 546 additional native results per optimization level. The generator checks each written prefix against an independent encoding and verifies that a later write can change the observed divisor.

Phase 4 [Boolean values](../tests/platform/bridge.gown) cross the C interface as `_Bool`. The host harness checks 32 round trips. The [Thumb harness](../tests/platform/core_calls.py) verifies 40 combinations directly and 40 through C per optimization level. [Pointer arguments](../tests/fail/abi-bool-borrow.gown) fail before emission.

Phase 4 [synchronous C predicates](platform-abi.md#synchronous-callbacks) preserve Boolean results through noncapturing literals, imports and forwarded pointers. [Host coverage](../tests/platform/callback_widths.py) checks true and false for all 511 input width lists. Each linked Thumb image checks 40 calls into a C predicate, including calls originating in C.

Phase 5 [explicit callback arguments](../examples/explicit-callbacks.gown) select a checked generic instance by name and scalar type. [Mapped imports](../compiler/gownc/tests/local_packages.rs) preserve aliases and forwarded type parameters. A [mismatched choice](../tests/fail/explicit-callback.gown) fails with the receiving signature and constraint site.

Phase 5 [fixed callbacks on generic functions](../examples/generic-predicate.gown) preserve inference from a later scalar input. [Package tests](../compiler/gownc/tests/local_packages.rs) check inferred and explicit instances, forwarding and mutable argument requirements.

Phase 5 [callback specialization](../examples/generic-transform.gown) resolves parameterized inputs and results after selecting a scalar instance. A [mismatched Boolean input](../tests/fail/generic-callback-input.gown) points to the argument and forwarded declaration. Inferred and explicit calls agree across both mapped package orders.

Phase 6 [generic callback traces](../tests/generics.py) verify all 120 argument orders for two widths and two forms of inference. Each optimization level checks 2,880 additional outputs. All four CLI paths reject 48 additional programs without a backend.

Phase 3 [uniform range checks](../compiler/gownc/tests/range.rs) preserve element values through a changing cursor. A [known zero divisor](../tests/fail/range-zero.gown), invalid byte or invalid index fails at its use. Empty ranges and modified loop variables have separate acceptance cases.

Phase 3 [integer slice facts](../compiler/gownc/tests/zero_int.rs) now follow literals, individual writes, nested references, full copies and clones. [Using a changed element as an invalid index](../tests/fail/int-slice-value.gown) fails with `E104`. Sparse entries keep the analysis independent of the size of a zero fill.

Phase 3 [integer append checks](../compiler/gownc/tests/zero_int.rs) preserve known elements during growth. [Appending at a clone boundary](../tests/fail/append-value.gown) replaces any value at the corresponding position in the source snapshot.

Phase 3 [integer searches and extrema](../compiler/gownc/tests/int_sequences.rs) use sparse ranges and signed values. [An invalid saved search position](../tests/fail/int-search.gown) now identifies the originating call even after a write. An empty `IndexFunc` input needs no predicate evaluation.

Phase 3 [integer comparisons](../compiler/gownc/tests/int_sequences.rs) now use signed ordering and prefix lengths. A [comparison of equal nested views](../tests/fail/int-compare.gown) reports the originating call and the zero divisor even when the outer view has a dynamic offset.

Phase 6 [integer sequence coverage](../tests/sequence_results.py) pairs 48 static rejections with accepted controls. At O0 and O2, native code matches 1,920 independent positions, signed extrema and comparison results for every subrange of six short inputs.

Phase 3 [binary search checks](../compiler/gownc/tests/int_sequences.rs) now verify the insertion position for ordered views and sparse zero fills. An [invalid index after a miss](../tests/fail/binary-end.gown) reports the call and computed position before code generation.

Phase 6 [insertion checks](../tests/sequence_results.py) confirm 1,575 positions and presence flags per optimization level. The runner pairs 15 static arithmetic failures and 15 invalid indices with accepted controls, including a read after growing a cloned view.

Phase 3 [integer slice joins](../compiler/gownc/tests/zero_int.rs) preserve agreed values across branches and loops. An [unchanged zero divisor](../tests/fail/slice-join.gown) is rejected even when another element changes. The analysis limits sparse growth for repeated shifts.

Phase 3 [exclusive scalar calls](../compiler/gownc/tests/zero_int.rs) invalidate a single integer at a known position. The [saved reference check](../tests/fail/element-call.gown) preserves the captured index across a branch and diagnoses division by an untouched zero.

Phase 3 [partial integer copies](../compiler/gownc/tests/copy.rs) preserve unaffected elements and update each enclosing view. A [copied zero divisor](../tests/fail/copy-int-prefix.gown) fails at the read through the owner. Sparse transfers stay bounded even near the largest permitted size.

Phase 6 [integer window tests](../tests/buffer_copy.py) check 225 pairs of subranges against Python lists, including later source changes. Both compiler paths reject a zero divisor for every pair and native builds agree on all 1,575 additional outputs.

Phase 4 [Boolean callback arguments](../examples/boolean-callbacks.gown) share one calling convention across direct and indirect invocations, including specialized functions. The [host probe](../tests/platform/callbacks.c) checks 180 mixed calls at each optimization level.

Phase 7 [mixed Thumb callbacks](../tests/platform/core_calls.py) check 32 calls per optimization level between C and Gown. The emulator inspects both flags on entry, one in a register and one on the stack. It checks the full signed argument, result, alignment and preserved state.

Phase 6 [mixed predicate tests](../tests/predicates.py) cover all 502 nonempty flag placements, including eight Boolean inputs. Direct and forwarded results agree at O0 and O2. Both compiler paths reject 144 individual flag and integer substitutions at the expected locations.

Phase 5 [callback diagnostics](../compiler/gownc/src/sema/services.rs) identify the first incompatible input mode, type, count or result. The [mapped package tests](../compiler/gownc/tests/local_packages.rs) keep notes in the caller's file. Generic diagnostics distinguish each eligible instance.

Phase 5 [callback inference](../examples/callback-inference.gown) intersects the permitted types across dependent callbacks when no direct scalar input selects an instance. [Ambiguity](../tests/fail/callback-ambiguous.gown) and [incompatible choices](../tests/fail/callback-conflict.gown) fail before code generation. Explicit selection and both package orders have matching results.

Phase 6 [callback constraint combinations](../tests/generics.py) compare all 343 triples of nonempty scalar sets. All 192 permitted choices agree with full explicit selection. The four CLI paths reject 196 ambiguous or conflicting calls at their expected locations.

Phase 3 [reversal analysis](../compiler/gownc/src/borrowck/limits/sequences.rs) reflects sparse values and unknown overrides inside a known interval. A [reversed nested view](../tests/fail/reverse-zero.gown) reveals a zero divisor in its owner before LLVM emission.

Phase 6 [reversal checks](../tests/sequence_results.py) compare 280 nested intervals and 3,136 results per optimization level with an independent list. Each program fails at the position of the zero after reversal. A neighboring divisor passes in every case.

Phase 3 [sorted integer contents](../compiler/gownc/src/borrowck/limits/sequences.rs) order the known entries around a sparse default run. [Unknown values and custom comparators](../compiler/gownc/tests/zero_int.rs) invalidate the affected interval. A zero divisor in a [nested sort](../tests/fail/sort-zero.gown) fails before LLVM emission.

Phase 6 [nested sort checks](../tests/sequence_results.py) test 280 intervals with duplicate keys and signed limits. Both optimization levels agree on 3,136 elements. Every zero divisor is rejected at the position computed independently from the sorted input.

Phase 3 [indexed byte stores](../compiler/gownc/tests/byte_literals.rs) track individual writes over an implicit zero fill through nested views, branches and clones. An [untouched zero](../tests/fail/byte-neighbor.gown) fails as a divisor while its written neighbor remains valid.

Phase 3 [byte appends](../compiler/gownc/tests/byte_literals.rs) preserve sparse initialized elements across growth and overwrite each new position, including the [end of a cloned window](../tests/fail/byte-append.gown). The CLI reports known invalid values before invoking the backend.

Phase 6 [byte snapshots](../tests/byte_sequences.py) check 270 combinations of indexed writes, clone intervals and appends against Python byte arrays. Both compiler paths reject the predicted zero divisors, while 1,890 native results match at each optimization level.

Phase 3 [literal byte writes](../compiler/gownc/tests/byte_literals.rs) refresh each enclosing view without changing earlier clones. [Search after a nested write](../tests/fail/byte-edit-search.gown) locates the edited byte. Trimming checks use the new UTF-8 boundaries.

Phase 3 [appends to literal prefixes](../compiler/gownc/tests/byte_literals.rs) remove the hidden suffix before adding the new byte. Search positions and Unicode trimming reflect the new sequence. An [invalid byte](../tests/fail/byte-append-range.gown) fails during compilation.

Phase 6 [edited byte tests](../tests/sequence_results.py) compare first and last matches, trimmed lengths and counts of empty patterns against an independent model. All 108 edited and extended byte combinations match at O0 and O2, with identical compile-time failure locations.

Phase 3 [partial literal copies](../compiler/gownc/tests/byte_literals.rs) update each enclosing byte window and preserve its unaffected neighbors. A [nested copy](../tests/fail/byte-copy-search.gown) changes the search position in the owner. Invalid arithmetic fails before LLVM emission.

Phase 6 [byte window checks](../tests/buffer_copy.py) cover 225 source and destination interval pairs. The modified bytes, original clone, search positions and trimmed lengths agree with a Python model. Native builds match all 3,600 additional results at each optimization level.

Phase 3 [sparse byte transfers](../compiler/gownc/tests/byte_literals.rs) retain untouched elements after a known-length copy and mask overwritten values. The [adjacent zero](../tests/fail/byte-copy-neighbor.gown) is diagnosed in all four CLI paths. Large zero runs stay implicit.

Phase 6 [sparse window checks](../tests/buffer_copy.py) compare 225 transfers against an independent byte array model. Both compiler paths agree on the failure location and accept the nearby control. The two native optimization levels each match all 4,275 results, including the source after mutation and the destination's earlier snapshot.

Phase 3 [single-byte searches after sparse writes](../compiler/gownc/tests/byte_literals.rs) skip implicit runs regardless of length. Earlier unknown bytes block a proof in the selected direction. An [out-of-view match](../tests/fail/byte-sparse-search.gown) leaves a negative index and a related note at the search.

Phase 6 [sparse search comparisons](../tests/sequence_results.py) cover all intervals of 16 four-byte buffers with matching guards. Clones and edited sources match the byte array model on 2,880 results at each optimization level. Both compiler paths reject all 240 zero divisors at the expected position.

Phase 4 [host callback checks](../tests/platform/callback_widths.py) cover every nonempty set of Boolean positions through eight inputs. The two polarities, five result cases and both directions produce 10,040 additional calls at each optimization level. All 234 mismatched signatures fail at the expected locations.

Phase 7 [eight-input flag callbacks](platform-abi.md#synchronous-callbacks) pass all 16 combinations in both directions in the linked Cortex-M4 emulator at O0 and O2. Sixteen [assembly checks](platform-abi.md#thumb-decoder-checks) cover a reproduced bit-field insertion error in Armulator. Physical board execution remains unverified.

Phase 3 [sparse trimming](../compiler/gownc/tests/byte_literals.rs) retains bounds and capacity after trimming known whitespace on both sides of a view. A [one-byte result](../tests/fail/byte-sparse-trim.gown) rejects index 1 before emission. A long implicit run takes only the two edge reads to stop the scans.

Phase 6 [sparse trimming checks](../tests/trim.py) originally compared 828 nested windows against independently trimmed byte arrays. Both compiler paths agree on 30 zero divisors and accept the controls. Each native build matches 2,796 values with one allocation and one release per input.

Phase 3 [one-byte pattern diagnostics](../compiler/gownc/tests/sequence_results.rs) track offsets and counts on sparsely edited buffers. The [saved count](../tests/fail/byte-pattern-count.gown) causes a zero divisor before emission. Unknown positions outside the view cannot affect the result.

Phase 6 [one-byte pattern comparisons](../tests/sequence_results.py) exercise nested pattern intervals, snapshots and modified owners. All 7,200 byte and pattern results agree at each optimization level and the 240 static batches have matching rejection locations.

Phase 5 [32-bit byte order reads](../examples/byte-order.gown) use a shared input and return an independent unsigned word. Both orders support package aliases and subranges. The [short input](../tests/fail/binary-short.gown) fails before emission on all four CLI paths.

Phase 6 [byte order comparisons](../tests/byte_order.py) match both orders across 2,320 nested views at O0 and O2. Four short views skip decoding, eight unguarded reads trap and eight known short views fail with matching source locations.

Phase 3 [decoded words](../compiler/gownc/tests/byte_order.rs) retain the first four known bytes in the selected order. The [saved word](../tests/fail/binary-value.gown) explains a zero divisor after the packet changes. Unknown data inside a word retains runtime checks. Phase 6 [reference comparisons](../tests/byte_order.py) cover 84 matching rejection locations and 168 native results.

Phase 5 [32-bit writers](../examples/write-word.gown) require an exclusive destination and update four bytes through nested views. Both orders pass [2,560 writes](../tests/byte_order.py) at each optimization level. Eight dynamic length failures preserve all eight bytes of their packets.

Phase 6 [byte order measurements](testing.md#word-encoding-and-decoding) compare 250,000 mixed reads and writes on a single packet in Gown, C, C++ and Rust. Each implementation has a verified checksum and one allocation and release. Results cover one host.

Phase 3 [unknown literal stores](../compiler/gownc/tests/byte_literals.rs) retain unaffected values through nested views, independent clones and appends. The [word neighbor](../tests/fail/binary-neighbor.gown) fails before emission because a write to offsets 1 through 4 leaves offset 5 equal to 88.

Phase 6 [literal word checks](../tests/byte_order.py) compare the owner and two independent snapshots for 28 overlapping writes. The two compiler actions agree on each zero divisor. Each native build returns 2,072 expected values across 56 controls and releases 168 allocations.

Phase 3 [mixed byte copies](../compiler/gownc/tests/byte_literals.rs) retain known values around a dynamic byte in a literal or sparse buffer. Phase 6 [checks](../tests/buffer_copy.py) compare 108 static locations and 7,128 native results across both storage forms.

Phase 3 [literal joins](../compiler/gownc/tests/byte_literals.rs) retain agreed bytes at relative view offsets across literal and sparse storage. Phase 6 [branch checks](../tests/byte_order.py) cover all 64 disagreement patterns across six bytes. Every native build checks 1,536 results and 384 releases.

Phase 6 [mixed joins](../tests/byte_order.py) verify the four agreed positions and two potentially different bytes in 36 pairs of windows. Each native build checks 108 paths, 936 results and 324 releases.

Phase 3 [directional searches](../tests/fail/byte-known-suffix.gown) prove a match before the first unknown position in search order. Phase 6 [byte and pattern checks](../tests/sequence_results.py) verify 47 static locations and 2,976 results on independent clones.

Phase 3 [byte comparisons](../tests/fail/byte-prefix-order.gown) use the earliest known difference before any unresolved byte. Phase 6 [comparisons in both directions](../tests/sequence_results.py) verify 48 static locations and 360 native results, including mixed storage.

Phase 3 [multi-byte searches](../tests/fail/byte-pattern-suffix.gown) handle overlapping matches wholly inside a known prefix or suffix. The [search checks](../tests/sequence_results.py) cover 64 established multi-byte positions and 4,960 scalar and pattern results at both optimization levels.

Phase 4 [C word exchanges](../tests/platform/word-bridge.gown) exercise phase 5 byte order operations at every valid packet offset. The [host](../tests/platform/word-bridge.c) checks 18,576 exchanges and releases and 18 guarded failures per optimization level. Both library commands reject two profile violations and four short views before emitting IR.

Phase 5 [word appends](../examples/append-word.gown) grow an owned byte buffer in either order. Phase 3 checks [live borrows](../tests/fail/binary-append-loan.gown), moves, [length overflow with dynamic capacity](../tests/fail/append-length-limit.gown) and known bytes. The [phase 6 runner](../tests/byte_order.py) verifies 1,920 appends, 1,056 resizes and 960 paired releases per optimization level.

Phase 6 [word cleanup and growth failures](../tests/byte_order.py) cover early returns, cloned subranges, nested calls and discarded results. At each optimization level the allocator observes exactly the initialized prefix at eight failed growth attempts. Four invalid reuses point to the original moves.

Phase 3 [saved length checks](../tests/fail/append-saved-end.gown) retain the change in length across an owner move, ordinary appends and both word orders. Phase 7 now uses [native desktop checks](../tests/desktop.py) for Windows, Linux and macOS. The CLI selects the executable suffix for its host and uses the Windows C runtime for file errors on Windows.

The [desktop baseline](testing.md#verified-desktop-revision) passed the host suite on Windows x86-64, Linux x86-64 and macOS arm64 at the same revision. The full development checks passed on macOS.

## Next implementation unit

Follow the [standard library work list](standard-library.md#implementation-order) and [CLI rules](cli.md). Verify the exact tested revision with each platform and the Homebrew tap. Keep the [prior port log](go1-port-log.md) as historical evidence.

Step 09 covers compression, archives, [color and palettes](language.md#converting-colors-and-choosing-a-palette), [geometry and nine packed pixel formats](language.md#images-pixels-and-rectangles) and [drawing, uniform and indexed images](language.md#drawing-masks-and-indexed-pixels). [YCbCr and NYCbCrA](language.md#ycbcr-and-alpha-planes) cover the six chroma layouts. [PNG configuration](language.md#reading-a-png-header) checks header dimensions, metadata and indexed transparency. [PNG decoding](language.md#decoding-png-pixels) covers all scanline filters, depths and interlacing. [PNG writing](language.md#writing-png-files) covers compression levels, direct colors and indexed output. [GIF metadata and first frames](language.md#reading-a-gif) include both palette sources and row interlacing. [DecodeAll](language.md#reading-all-gif-frames) adds ordered frames with timing and disposal information. [GIF writing](language.md#writing-gif-files) handles indexed frames, sequences and general images. [JPEG header decoding](language.md#reading-a-jpeg-header) covers frame layout and color model selection. [JPEG decoding](language.md#decoding-jpeg-pixels) reconstructs sequential and progressive scans. [JPEG writing](language.md#writing-jpeg-files) preserves Go's baseline color and gray output. The first pass over the step 09 packages now includes all their import paths. The dynamic image registry, additional archive formats and other differences still need the API audit. Step 10 begins with [clock conversion, comparisons and rounding](language.md#clock-units-and-rounding). [Duration conversion](language.md#reading-and-writing-durations) covers signed text and nanosecond precision. [Layout parsing and formatting](language.md#calendar-layouts-and-appended-text) include ordinal dates, offset seconds, fractional precision and checked output ownership. [Calendar construction and locations](language.md#calendar-dates-and-time-zones) normalize fields and preserve local time across daylight saving transitions. [Location-aware parsing](language.md#parsing-in-a-location) distinguishes missing zones, matching offsets and local abbreviations. [Timestamp encoding](language.md#encoding-timestamps) covers binary, Gob, text, JSON and encoding interfaces. [Sleep and Tick](language.md#sleeping-and-receiving-ticks) use the scheduler and a shared monotonic clock. [Timer and Ticker controllers](language.md#stopping-and-resetting-timers) support receive-only C fields, Stop, Reset and ownership transfer. [Duration arithmetic and calendar names](language.md#duration-arithmetic-and-calendar-names) provide signed rounding, unit conversions and diagnostic timestamp text. [Detailed parse errors](language.md#inspecting-timestamp-parse-errors) preserve the original strings and the failure position. [Daylight saving status](language.md#checking-daylight-saving-time) follows local transitions. [Named location loading](language.md#loading-a-named-time-zone) uses all 598 files in the pinned archive. [ZoneBounds](language.md#reading-time-zone-boundaries) covers transition instants and open intervals. [Caller-supplied TZif files](language.md#loading-caller-supplied-time-zone-data) preserve names and rules across input reuse and task handoffs. [AfterFunc](language.md#running-a-function-after-a-delay) schedules a replayable worker with typed captures. The [time probe](../tests/stdlib/api/time.gown) now exercises all 145 public names. [Explicit time data imports](language.md#embedding-time-zone-data) retain the pinned archive exactly once, including through local dependencies. [Manual wait group counts](language.md#counting-work-with-add-and-done) now coexist with managed task launches. [Mutex, RWMutex and Locker](language.md#locking-shared-work) cover exclusive and shared access, nonblocking attempts, read adapters and retained worker handles. [Once.Do](language.md#initializing-exactly-once) waits for initialization and deferred cleanup across worker captures. [OnceFunc, OnceValue and OnceValues](language.md#calling-a-function-with-a-cached-result) share an initializer and copyable results. [Condition variables](language.md#waiting-on-a-condition) retain the original lock and support Wait, Signal and Broadcast. [Shared integer maps](language.md#sharing-an-integer-map) support atomic updates and reentrant Range callbacks. [Pool](language.md#reusing-byte-buffers) transfers ownership of byte buffers, invokes an optional factory on a miss and releases unused entries. All 46 sync names now have compiler examples. Track dynamic key, value and pooled object types in the audit. [Value contexts](language.md#keeping-values-across-cancellation) now support TODO, scoped integer lookups and detached cancellation. [WithDeadline and Deadline](language.md#reading-a-context-deadline) preserve absolute timestamps across early cancellation and prefer the earlier inherited time. [Cancellation causes](language.md#finding-the-cancellation-cause) preserve the first error from a parent, a child or a deadline. [AfterFunc](language.md#running-a-callback-on-cancellation) registers independent one-shot callbacks with a boolean stop function. The context probe includes all 21 names. Integer keys and values remain an audit item. [Atomic counters and flags](language.md#sharing-atomic-counters) support sequentially consistent typed operations and checked integer borrows. [Atomic value publication](language.md#publishing-an-integer-value) distinguishes an empty cell from a stored zero. The first Value port stores integers. [Atomic pointers](language.md#sharing-an-atomic-pointer) retain Int64 targets and support identity comparisons. All 94 sync/atomic names have compiler probes. Review broader target types and dynamic values in the audit. [Test flags and coverage metadata](language.md#detecting-a-test-run) are now available through one testing import. Test binaries share their flags with dependencies. [Borrowed testing.TB helpers](language.md#sharing-test-helpers) support names, logs and failure tracking. [Structured attributes](language.md#adding-test-attributes) validate Unicode keys and print verbose events. [Marked helpers](language.md#marking-a-test-helper) report failures at the nearest unmarked caller and retain marks for the life of one test. [Test termination](language.md#stopping-a-test) returns through helper cleanup, distinguishes skips and preserves prior failures. [Formatted messages](language.md#formatting-test-messages) support integer arguments and expanded slices. [Cleanup](language.md#registering-test-cleanup) runs registered callbacks in reverse order after the test and its deferred work. [Context](language.md#using-a-test-context) supplies one cancellation signal per test and closes it before Cleanup. Next, expose the test process timeout through T.Deadline. Keep instrumentation, benchmarks, fuzzing and subtests visible in the audit. The audit must also cover using time.Time as a field in a user record. Keep remaining APIs visible in the [library plan](standard-library.md#implementation-order).

## API case priorities

P0 through P2 cover the original API cases. Once those cases pass, continue with the remaining phase criteria and the [next implementation unit](#next-implementation-unit).

The [JSON suite](../tests/contracts/go-api.json) uses P0 through P2 independently of the seven phases. Each case is a separate package. The suite keeps its `design_only` metadata. `make api` separately verifies all 25 original sources. Fourteen execute at O0 and O2 and eleven fail at their expected locations.

| Stage | Expected acceptance | Expected rejection |
|---|---|---|
| P0. Language and ownership | `Snapshot`, `SortedIDs`, `ViewLastUse`, `TwoFields`, `NoAlloc`, `DeclaringStruct`, `MapValue` | `ViewAfterReset`, `MoveReuse`, `AppendWhileBorrowed`, `LocalEscape`, `TwoMutable`, `HeapInCore`, `ConditionalMove` |
| P1. Files, streams and JSON | `LoadUser`, `FirstLine`, `DropBranch`, `ReadOnlyStillOwned`, `ReadPartial` | `ImmutableOutput`, `DeferredMove`, `NextScan` |
| P2. HTTP, SQL and detached tasks | `Register`, `UserName` | `WriterEscape` |

## Proof-of-concept criteria

- **Safety.** Pair valid and invalid programs for borrowing and moves. Measure leaks and duplicate releases on success, failure and early return after introducing owned structures.
- **Execution.** Produce native programs without GC. Specify the conditions safe callers must satisfy around raw pointers and external calls.
- **Portability.** Build the compiler and run its native outputs on Windows, Linux and macOS. Use the same [release checks](testing.md#desktop-acceptance) on each OS.
- **Performance research.** Keep the [measurement procedure](testing.md) and the proposed 10% comparison with C, C++ and Rust as longer-term research. The current release is evaluated on functional execution.

A board-specific adapter, physical interrupt tests and hardware timing belong to a future embedded effort. The [plan to 1.0](release-plan.md#scope-boundaries) covers task scheduling and loopback services. Direct SIMD control, stable C++ interoperability, GPU kernels and additional application workloads remain separate research topics.
