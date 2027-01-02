# Testing and performance measurement

## Stable Go source verification

Use [the pinned source](go-language-plan.md#source-verification) and the [32 work items](go-implementation-plan.md). Each row has a positive case and a failure or boundary case. Headings naming an older Go version identify the origin of retained regression tests. Historical comparisons carry no acceptance credit.

```sh
python3 -B scripts/go_source.py --mirror target/go
python3 -B tests/source_plan.py
python3 -B tests/support_matrix.py
python3 -B scripts/check-project.py
python3 -B scripts/render-manual.py --check
python3 -B tests/ci_reuse.py
```

The mirror comparison checks the official commit, tree, first version line, notices and blob IDs. The [negative tests](../tests/source_plan.py) exercise missing, duplicated and incomplete work, incorrect source pinning, missing reviews and stale IDs in the work list, release notes, manuals, progress record and Ubuntu workflow. The normal project check verifies the tracked manifest and work list offline. The Ubuntu job reads the official tag with a sparse checkout at `target/official-go` and repeats the source comparison. A passing static check alone cannot establish compiler behavior or a working installation.

## First-stage support comparison

Use the [support matrix](compatibility.md#supported-behavior-in-go1275) to compare observable behavior with the source list. [The support check](../tests/support_matrix.py) validates each positive case against the native run and build lists and every negative against the four-command diagnostic suite. It compares the expected error code and line. Test imports without an executable, unregistered programs, mismatched errors, missing packages, duplicate packages and incorrect line totals with deliberately altered input.

The [source checker](../scripts/go_source.py) reads the exact API file from the Go tree and reproduces the package line counts saved in the [manifest](../upstream/go1.27.5/source.json). The support check requires every package to appear exactly once. This only accounts for API records. Require the actual native and install jobs before accepting the demonstration.

## Branch and loop ownership checks

The [passing fixture](../tests/pass/owner-paths.gown) prints `17`, `17`, `42`, `43` on separate lines. Run it through the desktop build, the O0 and O2 owner checks and the sanitizer. The [rejection](../tests/fail/owner-path.gown) expects E209 on line 12 with no IR or executable. The [compiler tests](../compiler/gownc/tests/owners.rs) compare validation with IR emission for the move on line 9, a previous loop iteration, a branch that returned, a replenished slot and two programs with opposite E204 and E209 ordering.

## Projected field loans

The [lending field example](../tests/pass/field-view.gown) must print 3, 2, 42 and 1 on separate lines. The [conflict](../tests/fail/field-view-conflict.gown) must report E201 at the attempted mutation on line 17, with notes for the child view on line 16 and the final read on line 18. Check the source locations and whole-record replacement in the [compiler tests](../compiler/gownc/tests/subranges.rs). Verify the positive case under the sanitizer and the negative case in all four CLI paths.

## Socket progress and task shutdown

Run [socket.gown](../tests/scheduler/socket.gown) with `GOWN_WORKERS` set to 1 and 3 at O0 and O2. The harness waits for a pending pooled read before scheduling 128 round trips on unbuffered channels. Only then can main write 42, close the peer or cancel the context. Expect 42, 0 and -1 on separate lines. Each round must create and retire exactly two stacks and leave zero live tasks. The observation happens after fiber deletion or successful unmapping. A 10-second socket deadline, a 60-second probe deadline and the 90-second process limit fail stalled work. Only this harness enables `GOWN_STACK_PROBE` alongside `GOWN_TASK_PROBE`.

## Joined worker ownership

Run [the nested group program](../tests/pass/joined-capture.gown) at both optimization levels on one and three workers. The expected output is `42`, `1` and `2`, followed by `owners 5/5 42` from the instrumented run. The counts cover two worker packets, two group records and one payload. [The compiler tests](../compiler/gownc/tests/closures.rs) require matching diagnostics for abstract and bound receivers, use of the old owner in either caller and excessive nesting.

## Selection under load

[The selection test](../tests/pass/select-evaluation.gown) sends twice, reads values whose bitwise OR is three, sends once with a disabled alternative and reports ten evaluations. The external provider requires `owners 12/12 1 1 2 2 4 4 1 1 2 2` in allocation order. This covers two channels, seven losing temporaries, two received buffers and one buffer left in a queue. Reading a [possibly moved owner](../tests/fail/select-moved.gown) fails at line 11 with the first transfer at line 7.

[The cancellation probe](../tests/scheduler/select-cancel.gown) registers 32 parked tasks, cancels twice, closes a common gate, waits for every task and checks every identifier exactly once. Eight rounds must print `256` on one and three workers at `-O0` and `-O2`. The probe bounds registration and reclamation waits at 60 seconds. The desktop harness bounds each process at 90 seconds.

## Channel allocation checks

For capacities zero and one, [the desktop harness](../tests/desktop.py) runs at `-O0` and `-O2` with one and three pool workers. [The test allocator](../tests/scheduler/ownership.c) records one-byte payloads and their values at release. The channel programs require `owners 4/4 65` after task reclamation. This accounts for two queues, one worker packet and the original byte buffer. Extra copies, growth, incorrect bytes or missed releases fail the test. [The compiler cases](../compiler/gownc/tests/channels.rs) compare sender reuse, a borrowed buffer and an invalid direction on the checking and emission paths.

## Bound method demonstration

[The example](../tests/pass/method-value.gown) prints `40`, `42`, `42` and `43`. Call the bound reader, mutate after its last use, forward an exclusive callback through two local functions and project `Large` to `Small`. The final mutation proves that the projection released its loan. Check the [failure locations](diagnostics.md#method-value-lifetime) and [additional cases](../compiler/gownc/tests/method_values.rs) for type arguments, captured owners and retained callback loans. Run this with the [generic method example](#generic-method-dispatch) for the fourth review.

## Generic method dispatch

[The method suite](../compiler/gownc/tests/generic_methods.rs) checks one definition per receiver and type, identical explicit and inferred calls, callback inference, a separate type parameter on a specialized receiver and a package import. [The execution case](../tests/pass/generic-method.gown) prints `42 43 44 45 46 3` on separate lines. The final count includes two updates through the same borrowed field. Check the [four rejected forms](diagnostics.md#generic-method-calls) before invoking the backend.

## Promoted keys and move order

[The literal suite](../compiler/gownc/tests/promoted.rs) checks shallower paths, conflicts in both orders, duplicate leaves, equal-depth ambiguity, shadowing, private fields across packages and a native layout. [The execution case](../tests/pass/promoted.gown) prints `1 2 3 4` in call order, then `1 42 4 2 3` from the assembled value, one number per line. Run at both optimization levels and under AddressSanitizer. Check the [three CLI failures](diagnostics.md#promoted-keys) on all desktops.

## Scanner and parser checks

[The scanner suite](../compiler/gownc/tests/scanner.rs) compares IR and formatter output across LF, CRLF and a missing final newline. [go-tokens](../tests/pass/go-tokens.gown) prints `1000`, `1001`, `26` and `9` on successive lines. The borrow crosses a line after `mut`. Verify [the two syntax failures](diagnostics.md#numeric-separators-and-newlines) on every desktop with no emitted artifacts.

## Native memory demonstration

Run the [scoped access](#scoped-raw-access-checks), [pointer](#native-pointer-checks) and [layout](#native-layout-checks) checks before the allocator probe. The [desktop suite](../tests/desktop.py) builds one [Gown buffer workload](../tests/platform/allocator_boundary.gown) with external hooks, redirects the terminal trap in the test module and links the [counting C provider](../tests/platform/allocator_boundary.c). At `-O0` and `-O2`, require the same values and counts on all three hosts. The provider moves storage on every successful resize and verifies the prefix before releasing the owner. A zero buffer makes no allocation.

| Failed request | Acquisitions | Successful resizes | Releases | Outcome |
|---|---:|---:|---:|---|
| None | 1 | 2 | 1 | Return 170 |
| Initial allocation | 0 | 0 | 0 | Trap |
| First resize | 1 | 0 | 1 | Trap after checking byte 41 |
| Second resize | 1 | 1 | 1 | Trap after checking bytes 41, 42 and 43 |

Reject a [foreign owner transfer](../tests/fail/foreign-buffer.gown) at line 4 with E301. [Compiler tests](../compiler/gownc/tests/platform.rs) reject the same allocating workload under `core` with E302 and check the absence of system allocator calls in external mode. The test trap exits with status 77. Production failures keep the native trap.

## Native layout checks

[The layout example](../tests/pass/native-layout.gown) prints 16, 4, 4, 12, 8, 2, 4 and 42. Require the [nested C probe](platform-abi.md#nested-native-records) to match all seven layout values at `-O0` and `-O2` while preserving neighboring fields. Reject an [unmarked nested type](../tests/fail/native-layout-private.gown) at line 7 and [explicit alignment](../tests/fail/native-alignment.gown) at line 3 with E301. [Header tests](../compiler/gownc/tests/header.rs) compare diagnostics from checking and both emission paths.

## Native pointer checks

Run [raw-offset](../tests/pass/raw-offset.gown) and expect 42, 2, 40. The [desktop suite](../tests/desktop.py) generates a C header and LLVM module for [raw_words](../tests/platform/raw_words.gown), then links the [C probe](../tests/platform/raw_words.c) at `-O0` and `-O2`. Verify original addresses and alignment, exactly one callback, unchanged source value and matching updated words. Reject [null](../tests/fail/raw-null.gown), [misaligned](../tests/fail/raw-misaligned.gown) and [one-past-end](../tests/fail/raw-range.gown) access with E304 at line 6. Reject [retention](../tests/fail/raw-escape.gown) with E205 at line 6. Confirm no IR or executable survives rejection.

## Scoped raw access checks

[raw-word](../tests/pass/raw-word.gown) prints 41, 42, 0 and 42. The third value checks 32-bit wraparound. The final write in `publish` uses a caller-supplied address. The offset fixture reads a borrowed array and the layout fixture updates a borrowed record. AddressSanitizer must emit actual access checks in all three programs. A local scalar alone can be proven safe before instrumentation. Require [E304 after leaving the block](../tests/fail/raw-outside.gown) at line 8 and [E304 in the nested function](../tests/fail/raw-nested.gown) at line 7. Compare checking, IR emission, building and running. [Compiler tests](../compiler/gownc/tests/raw.rs) verify the formatter, integer width, core profile, lifetime of block locals, nested permission and ordinary borrow conflicts. The compiler emits no IR or executable on rejection.

## Memory safety demonstration

1. Run [owner-paths](../tests/pass/owner-paths.gown) and [field-view](../tests/pass/field-view.gown). Expect `17 17 42 43` and `3 2 42 1` on separate lines. Follow the [moved element](../tests/fail/owner-path.gown) from line 9 to the rejected read on line 12. In [field-view-conflict](../tests/fail/field-view-conflict.gown), the writer on line 17 falls between the loan and the final read on lines 16 and 18.
2. Run the [borrowed result tests](#borrowed-result-tests). Check each diagnostic across all four desktop commands and verify that failed compilation leaves neither IR nor an executable.
3. Run [cleanup-order](../tests/pass/cleanup-order.gown) with the [counting allocator](../tests/memory.py) under `-O0` and `-O2`. Each call allocates one fixed owner collection and two byte buffers. Require six acquisitions, six releases and zero resizes in total. Normal output is `3 42 2 11 1 <nil>`. The error path prints `42 2 11 1 3 early`. The order distinguishes explicit cleanup of job 3 from automatic cleanup and catches a repeated or missing call even when total allocations balance.
4. Require [E204 and E206](diagnostics.md#repeated-or-misordered-cleanup) on line 14 with the prior operation on line 13. The [compiler tests](../compiler/gownc/tests/defer.rs) also exercise a new owner after cleanup, an ordinary move, double registration and safe reverse order.

## Borrowed result tests

Run [view-origin](../tests/pass/view-origin.gown) through the native desktop suite. Expect 42, 7, 5 and 8 on separate lines, including both updates after the last read. Require E205 at line 10 of [view-ambiguous](../tests/fail/view-ambiguous.gown) with notes naming both parameters and at line 18 of [view-receiver](../tests/fail/view-receiver.gown) with the owner on line 17. The [compiler tests](../compiler/gownc/tests/views.rs) compare checking with LLVM emission and exercise writes while the loan is live. The desktop suite checks that failure leaves no executable.

## Integer and packet checks

Run the [width checks](../compiler/gownc/tests/widths.rs) and [word tests](../compiler/gownc/tests/byte_order.rs) with the rest of the compiler suite. The [desktop driver](../tests/desktop.py) checks five traps for dynamic shifts and conversions, plus invalid constant, short-view and known-variable diagnostics across all four CLI commands. The [smoke checks](../tests/smoke.py) compare the bit, width and packet examples at O0 and O2. The packet uses [upstream byte vectors](go-reuse.md#integer-operations) for both byte orders. The arithmetic example creates one byte buffer. Check that allocation separately from examples requiring no heap.

## Relocation and single ownership

The [desktop test](../tests/desktop.py) runs the [same allocator](../tests/memory.c) with `GOWN_TEST_RELOCATE` at O0 and O2. It allocates the successor while the original storage is live, copies the old bytes and frees the original. A resize counts as one logical move. Verify the output as well as the counts.

| Input | Logical allocations | Releases | Moves |
|---|---:|---:|---:|
| [Generic batch and map](../tests/pass/owner-relocate.gown) | 13 | 13 | 4 |
| [833 names](../tests/pass/owner-growth.gown) | 834 | 834 | 11 |
| [Map splits and updates](../tests/pass/map-growth.gown) | 68 | 68 | 4 |

The first program reports capacity 16, removed payload 43, map size 0 and sum 76. Compare the ordinary allocator counts on Unix. Check an [element view across append](../tests/fail/owner-loan.gown) for E201 at line 6 with the loan at 5. Check a [second move](../tests/fail/owner-twice.gown) for E209 at line 8 with the prior move at 6. Both failures must prevent code generation.

## Owner collection checks

Check [initialization and ownership](../compiler/gownc/tests/owners.rs) before code emission. All three systems run the growth, clone, replacement and nested record programs. Reject [moving a single field](../tests/fail/owner-field.gown), [borrowing across append](../tests/fail/owner-loan.gown), [reading a vacant slot](../tests/fail/owner-hole.gown) and [taking beyond the new end](../tests/fail/owner-take.gown) across all four commands.

At O0 and O2, [count releases](../tests/memory.py) for the [early return](../examples/owners.gown), nested copies, cloned buffers, 833 strings and replacement. Require 43, 10, 8, 834 and 3 releases respectively. During [injected failure](../tests/memory.c) the third allocation returns null. Check the old identifier, pointer, length, capacity and byte before cleaning up outside the counters. Reuse the same programs with address instrumentation. The [queued record](../tests/pass/owner-queue.gown) leaves one message unread. Require seven allocations and releases across the two messages and their queue.

## Floating-point checks

The [Rust tests](../compiler/gownc/tests/floats.rs) cover syntax, constant range checks, known invalid conversions, ownership and IEEE predicates. The [desktop suite](../tests/desktop.py) checks runtime traps on overflow, negative input to an unsigned conversion, infinity and NaN. Compare [arithmetic](../examples/floats.gown), [text](../examples/decimal.gown) [Go decimal vectors](../tests/pass/go-decimals.gown) and [formatting cases](../tests/pass/go-formats.gown) at O0 and O2 in the [smoke suite](../tests/smoke.py). Test both signs of zero, the minimum subnormal values and a substring without its neighbors.

The [decimal sweep](../tests/decimal_powers.py) compares 277 binary32 powers and 2,098 binary64 powers at O0 and O2. Compute adjacent IEEE encodings and the exact rational midpoints independently. Require the shortest decimal in that interval, prefer the closest candidate and resolve ties toward an even final digit. Parse every output back at its original width. Go case 88 needs the wider upper half of this interval.

## Go 1.0.1 template escaping

The [template fixture](../tests/pass/go-template.gown) checks the Go script example, adjacent replacements, UTF-8, empty text and arbitrary bytes. Compare both the writer's byte stream and its call count. A writer returning a short count or an error still receives subsequent chunks. The [incorrect writer](../tests/fail/template-writer.gown) requests a mutable byte slice and must fail with `E102` on line 12. Check alias resolution, one shared HTML implementation, private helpers and the `core` profile in the [interface tests](../compiler/gownc/tests/interfaces.rs).

## Go 1.0.1 template execution

Use the [native template cases](../tests/pass/go-template.gown) for literal text, raw quoted delimiters, repeated execution and reparsing. Check the previous program after a failed parse, output errors and short counts. The [moved owner](../tests/fail/template-moved.gown) fails both compiler paths with `E204` on line 8.

Require successful parsing followed by a failed execution and zero writes for `{{3|len}}` and `{{"four"|printf "%d"}}`. They exercise fixed and variadic type mismatches separately. `{{5|printf "%d:%d" 4}}` must write `4:5`. Other cases check quoted format-only input, an explicit argument mismatch and the upstream `bug7a` non-callable value. The exact `bug8a` and `bug8b` names and signatures still need user function maps.

## Go 1.0.1 file handlers

Use the [adapted example](../tests/pass/go-file-server.gown) with the repository's [test file](../tests/data/net/site/somefile). Verify prefix removal and mismatch, nested names, static and file routes on a moved mux, 404 responses for missing or invalid entries, non-GET requests and the direct root handler. A [borrowed local root](../tests/fail/file-handler-borrow.gown) must fail with `E102` on line 6. The [service harness](../tests/service.py) creates a private tree for loopback requests. Check extension precedence, a body of exactly 65536 bytes, one extra byte and malformed UTF-8. Include the extra four requests in the handle and heap counts.

## Go 1.0.1 content types

The [MIME tests](../tests/pass/go-mime.gown) exercise all nine built-in extensions, case differences, missing dots and independent string owners. Run [content detection](../tests/pass/go-content-type.gown) on all three hosts with HTML delimiters, skipped whitespace, text controls, truncated masks, image and archive headers, and bytes at offsets 511 and 512. Require `E204` at line 8 for the [moved buffer](../tests/fail/content-type-owner.gown) before any executable or IR is produced.

## Go 1.0.1 redirects

Run [the recorder cases](../tests/pass/go-http-redirect.gown) on all three hosts. Cover relative paths, slash cleanup, query preservation, malformed escapes, a prior status, both quote entities and the two final newlines. Require an empty note on HEAD and POST. Reject a [constant 600](../tests/fail/http-redirect-status.gown) with `E105` at line 6. The [loopback tests](../tests/data/net/service.gown) compare the raw Location with the escaped GET note and require a clean 500 response for a line break or 2049-byte target. Include all three exchanges in the worker, handle and heap totals.

## Go 1.0.1 HTTP status text

The [status fixture](../tests/pass/go-http-status.gown) checks all 41 names, integer values and spellings in the tagged table through an import alias. Verify independent owners, empty results for unassigned codes and a socket-free executable. Both compiler entry points must reject a [string status code](../tests/fail/http-status-code.gown) with `E102` at line 6.

## Go 1.0.1 scalar reflection

The [native fixture](../tests/pass/go-reflect.gown) starts with the upstream nil type case and 13 equality cases. It checks mixed widths, Gown aliases, signed zero and a string owner after a query. Require exactly four calls to `visit` in evaluation order `1234`, even if a type query or a nil operand determines the result.

Run the [compiler tests](../compiler/gownc/tests/reflect.rs) with the canonical and aliased imports. A [moved input](../tests/fail/reflect-moved.gown) fails at line 8 with `E204`. Compare diagnostics in checking and emission for unsupported aggregates, integer forgeries, wrong arity and a moved string next to nil. Verify `alloc` support and `E302` for `core`.

## Go 1.0.1 string operators

The [native program](../tests/pass/go-string-ops.gown) must print only `ok`. Verify ordering on empty input, equal and unequal prefixes and high bytes. Check self-concatenation, a slice from the destination, a string field and insertion and replacement with one map key call each. Repeated expressions must release intermediate owners. The [live loan](../tests/fail/string-append-loan.gown) fails with `E201` on line 6. Check [expired operands, transferred keys and view escape](../compiler/gownc/tests/strings.rs) through both compiler entry points.

## Go 1.0.1 string results

The [string comparison fixture](../tests/pass/string-results.gown) compares literals, owners, string views and direct calls. Check scalar equality separately. All 64 loop iterations must observe call order `12` without leaks. [Transferring the left operand](../tests/fail/string-result-move.gown) on the right must fail before emission with `E204` on line 7. Preserve `E205` on a borrowed view of an owner that would die before the view. Recheck the [original template expression](../tests/pass/go-template.gown).

## Go 1.0.1 compound assignments

Run the [operator regressions](../compiler/gownc/tests/bits.rs) and the [native fixture](../tests/pass/go-assign.gown). The fixture prints only `ok`. It checks two index calls in total across one buffer and one map update, one mask call, integer wrap, floating-point updates, a moved string key and a loop post statement. Format a compact program twice and check the token stream and resulting spacing.

Check both validation paths for split tokens, multiple operands, type mismatches, invalid indices, zero integer divisors, negative shifts, transferred keys and a worker capturing a loan. The [shared update](../tests/fail/assign-shared.gown) must fail at line 4 with `E202` and leave no output.

## Data boundary regressions

Exercise all nine [upstream disposition cases](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/mime/multipart/multipart_test.go) added in the December patch. [The Gown test](../tests/pass/go-multipart.gown) splits the input every seven bytes. Verify matching and conflicting duplicates, fallback, extended filenames, ignored continuations, folded headers and the basename of a percent-encoded path. Repeat both accessors after reading the body.

On all three desktops [the JSON test](../tests/structured.py) tries one versus 5,000 invalid numbers at O0 and O2. The first failure must leave [the input bytes and previous record](../tests/data/json/shapes.gown) intact. It must have a typed cause, keep the acquisition and release totals identical across input sizes and request less than 1 MiB from the guest allocator, including resizes. Both a 32 KiB field name and an error after two valid integers are covered.

## Go 1.0.1 multipart boundaries

[Read both inner parts and the outer attachment](../tests/pass/go-multipart.gown). Drop the CRLF before the outer boundary exactly once. The inner closing delimiter now has no newline and must return `io.EOF`. Read the first body after advancing to the second one. Check repeated EOF, LF, CRLF, preambles, empty bodies, longer boundary prefixes, missing or malformed delimiters, failed reads, invalid counts and stalled readers. [Reusing a moved reader](../tests/fail/multipart-moved.gown) must fail at line 8 with `E204` on all four CLI paths.

[Graph checks](../compiler/gownc/tests/local_packages.rs) require one nominal part type across two import paths. The [provider test](../compiler/gownc/tests/modules.rs) checks private fields and stable local source indices.

## Go 1.0.1 file errors

[Check cause identity](../tests/pass/go-os-errors.gown) against nil, a wrapped status, an unrelated sentinel and an independently constructed error with identical text. Require [an integer passed to IsPermission](../tests/fail/os-permission.gown) to fail with `E102` on line 6 without producing IR or a binary.

The [stream tests](../tests/streams.py) replace only the native `fopen` symbol with [a failing provider](../tests/data/streams/open-errors.c). Run [seven opens](../tests/data/streams/open-errors.gown) at O0 and O2 without changing host permissions. Verify access denial, both existence and missing-path cases, and a distinct read failure. On Windows, a sharing violation must stay distinct even with the same CRT code as access denial. On Unix check both `EPERM` and `EACCES`.

## Go 1.0.1 time parsing and formatting

Run the [tagged examples](../tests/pass/go-time-format.gown) on all three hosts. Compare local calendar fields, fractional nanoseconds and exact strings. The reference instant for the formatting table is 1,233,810,057,012,345,600 Unix nanoseconds. Check both RFC 822 layouts, upper and lower case, extra spaces, the two-digit year boundary, midnight and a numeric offset. Require the omitted fraction to accept both `.0` and `.7`. The latter must produce 700,000,000 nanoseconds.

A missing digit after the decimal point, trailing text, a truncated numeric zone, a nonnumeric field or a component outside the tagged limits must return the zero value and an error. [A non-string argument](../tests/fail/time-parse.gown) must fail with `E102` on line 6 in all four CLI paths. The manual program prints `700000000` and `04 Feb 10 21:00 +0000`.

## Go 1.0.1 calendar and zones

The [calendar program](../tests/pass/go-calendar.gown) compares UTC date fields and weekdays around leap centuries, the 1601 and 1970 epochs and the beginning of year 1. Cross-check local clock fields against an explicit UTC shift.

Run the [zone program](../tests/data/time/zones.gown) at O0 and O2 on all three hosts. [Desktop checks](../tests/desktop.py) set `TZ` only in the Unix subprocess. Windows substitutes a [test provider](../tests/data/time/zones.c) for `GetTimeZoneInformation` in the test IR. Keep the real native layout and conversion logic. With zero transition months, all seven samples must use UTC+9 despite nonzero bias adjustments. With the Pacific rules, test both sides of both 2010 clock changes. For 1931-04-16, expect PDT under the recurring Windows test rule and PST under the [historical America/Los_Angeles rules](https://data.iana.org/time-zones/tzdb/northamerica) on Unix. Normal calendar tests also query the real Windows host.

## Go 1.0.1 Unix time

[Exercise both signed nanosecond endpoints](../tests/pass/go-time.gown), fractional borrow and carry across the Unix epoch, equality and location identity. Require a six-word slot for a timestamp sent through a buffered channel and read through `select`. Verify the host clock, timer delivery and the next exact second with the same program. [A Boolean nanosecond argument](../tests/fail/time-unix.gown) must fail with `E102` before emission on line 6.

Use the [deterministic clock](../tests/clock.gown) for elapsed time and the [TCP program](../tests/data/net/deadlines.gown) for both deadline paths. The Unix epoch is already expired, while a zero `time.Time` clears a deadline. Keep cancellation, ownership and sanitizer checks enabled.

## Go 1.0.1 time layouts

[Check the original 15 exported layouts](../tests/pass/go-time-layouts.gown) with an import alias. Compare the strings byte for byte, test the old compact spelling, read a map key, copy into a writable slice and print after deferral. Expect `02 Jan 06 15:04 MST`, `02 Jan 06 15:04 -0700` and `3:04PM` on successive lines. Run under both optimization levels and the address sanitizer.

[An assignment to a layout](../tests/fail/time-constant.gown) must fail with `E202` on line 6. Require the same diagnostic from checking and emission with a note on the import. The [compiler tests](../compiler/gownc/tests/cancellation.rs) also reject an unknown layout.

## Go 1.0.1 SQL commands

The [command driver](../tests/pass/sql-exec.gown) prints a failure marker if dispatch happens after an invalid conversion. Require the first invalid argument number even if several values exceed the signed limit. With no driver, conversion failure takes priority over the missing callback. Check success at the signed maximum, an empty list, a transferred slice, an unsuccessful command and a subsequent row query. Require exact output on all three hosts and check cleanup on Ubuntu and macOS.

The [compiler tests](../compiler/gownc/tests/sql.rs) reject the wrong callback signature and non-integer arguments with `E102`. [Reusing the submitted slice](../tests/fail/sql-exec-moved.gown) gives `E204` on line 9 before emission.

## Go 1.0.1 integer lengths

Run `gown test src/encoding/asn1` in the [hosted tool checks](../tests/tooling.py). Verify all 15 upstream header rows plus empty, truncated and oversized inputs. Compare the tag, class, length, constructed bit and next offset on success. Parse 2,147,483,647 as a header length without allocating that much storage. Reject 2,147,483,648 before shifting. Check that a leading zero gives a different error.

The [public calls](../tests/pass/go-asn1.gown) cover eight signed boundary values, each followed by another byte, and eight malformed inputs. Compare exact messages and require an unchanged destination on failure. The [compiler checks](../compiler/gownc/tests/asn1.rs) reject an incorrect type or [missing writer permission](../tests/fail/asn1-target.gown) before emission. Include the runnable fixture in the sanitizer suite.

## Go 1.0.1 PEM blocks

The [native fixture](../tests/pass/go-pem.gown) expects `output closed`, `short write` and `ok` on separate lines. Read two adjacent blocks, skip malformed candidates, trim tabs and spaces before LF, CRLF and EOF, and preserve an empty or incomplete input at offset zero. A buffer held by the caller may be replaced after decoding. Check empty, 48-, 49- and 96-byte payloads at the 64-character line boundary. Confirm that decoded binary zero and 255 survive. Run the sanitizer for early exits and repeated bad blocks.

[Compiler cases](../compiler/gownc/tests/pem.rs) cover aliases, profile limits and the exclusive writer argument. A [moved input](../tests/fail/pem-moved.gown) must give `E204` on line 8. The CLI must reject the program before producing IR or an executable.

## Go 1.0.1 MIME headers

The [host program](../tests/pass/go-mime.gown) runs all 38 parser rows, three malformed headers from the patch and three formatter rows from the tagged MIME table. Check the six exact error lines in [the output oracle](../tests/smoke.py) followed by `ok`. Exercise replacement of the input while retaining the map, UTF-8 split over two segments, malformed escapes, unsupported bytes, case-insensitive duplicates and partial failures. Include the URL fixtures after changes to the shared hex decoder.

[Compiler cases](../compiler/gownc/tests/media_type.rs) cover aliases, profile limits and a [conflicting map update](../tests/fail/mime-loan.gown) on line 8. Expect `E201` from both checking and emission. Require the desktop builder to leave no executable. Run the successful program under the sanitizer as well.

## Go 1.0.1 server name selection

Run `gown run tests/pass/go-sni.gown --package gown/internal/tls=src/crypto/tls/selection.gown`. Expect `ok`. The [fixture](../tests/pass/go-sni.gown) puts `snitest.com` in slot 1 and tries both directions of the mismatch between slots 0 and 1. Check empty, single and multiple configurations, missing names, exact matches ahead of wildcards, progressive wildcard replacement, mixed case and trailing dots. Reject invalid indices, oversized names and raw non-ASCII names. Require `E204` on line 9 of [the moved response set](../tests/fail/sni-moved.gown) with no IR or binary. Repeat under the desktop and sanitizer jobs.

This covers the [selection step](go-reuse.md#server-certificate-selection-in-go101). Keep actual server handshakes, chain and key use, status bytes on the wire and cleanup after failure open until a transport can run those cases.

## Go 1.0.1 UTF-8

Run [the UTF-8 corpus](../tests/pass/go-utf8.gown) at O0 and O2. Iterate the same text as borrowed string and byte suffixes. Check width, scalar, valid prefixes and recovery at both ends, especially U+D7FF, U+E000 and U+10FFFF. An invalid second byte makes a prefix complete. [ReadString and ReadBytes](../tests/pass/go-buffer-text.gown) must respectively reject and preserve the same surrogate bytes. Compare the [generator](../scripts/unicode_tables.py) against the pinned Unicode 17.0.0 source and reject any changed row.

## Go 1.0.1 code point searches

[The native cases](../tests/pass/go-string-search.gown) cover 11 rows each for `IndexAny`, `LastIndexAny` and `ContainsAny`, four for `IndexRune` and eight for `ContainsRune`. Verify all four tagged field splits and the 19 trim rows representable as Gown strings. Check predicate offsets with Thai digits, variable widths, all-match, empty and no-match cases. Test ownership of split and trimmed strings after source replacement. The [live predicate view](../tests/fail/trim-func-loan.gown) must reject source replacement at line 10 with E201. Test invalid UTF-8 through [byte buffers](#go-101-utf-8) separately. These checks do not count arbitrary byte strings as Gown text.

## Go 1.0.1 string mapping

Run the [case fixtures](../tests/pass/go-case.gown) on all three hosts. Check the five original upper and five lower cases, growing and shrinking UTF-8, supplementary code points, titlecase, idempotence and unchanged character counts. Check the growth, shrinkage, two rotations, dropped input and independent identity cases. Require replacement of invalid outputs. Verify the ASCII and Kelvin sign prefix differences on Windows, unchanged separators, empty prefixes and a longer prefix. Check a [wrong callback result](../tests/fail/map-case-type.gown) fails with E102 on line 8 and the compiler cannot emit IR. Rerun the [SNI cases](#go-101-server-name-selection) after switching the helper to the same lowercase routine.

## Go 1.0.1 byte splitting and joining

[Run 13 split, 13 split-after, 11 field and four custom field cases](../tests/pass/go-byte-split.gown) from [bytes_test.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes_test.go). Check the number of pieces, their contents and reconstruction. Include a very large limit, empty fields, malformed bytes, historical encodings, U+180E and a custom decimal-digit predicate. Confirm input mutation and element replacement leave the other owners intact. Require E204 on line 10 after [moving the pieces](../tests/fail/byte-split-moved.gown).

## Go 1.0.1 byte predicates

[Native tests](../tests/pass/go-byte-search.gown) cover 78 rows from [bytes_test.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes_test.go) across seven search, conversion and trim tables. Combine matching inputs from the forward and backward searches. Preserve raw malformed bytes and check byte positions in both directions. Verify that [writing the owner](../tests/fail/byte-trim-loan.gown) fails with E201 on line 11. [Compiler tests](../compiler/gownc/tests/imports.rs) check read-only access, callback types and release after last use for all three predicate trims. Cutset results and decoded integer buffers must survive later writes.

## Go 1.0.1 repetition and replacement

[Native tests](../tests/pass/go-replace.gown) share seven repeat and nineteen replacement cases from [strings](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go) and [bytes](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes_test.go). Check non-overlap, empty patterns, multiple encodings and live results after mutation. Require E105 at line 6 of the [overflow case](../tests/fail/repeat-overflow.gown). [Check both compiler paths](../compiler/gownc/tests/sequence_results.rs) for negative lengths, wrapped products, known result bounds and moved owners. [Desktop tests](../tests/desktop.py) must trap before printing on dynamic negative and overflowing repeat counts.

## Go 1.0.1 title and byte mapping

[Case tests](../tests/pass/go-case.gown) use the seven title pairs from [strings](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go) and [bytes](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes_test.go). Check underscores, ASCII punctuation, em dashes, ideographic spaces, U+180E and mixed case. Byte tests exercise growth, shrinkage, deletion, ROT13, invalid UTF-8, NUL, a surrogate and replacement. Check that writing the input leaves the result unchanged. [Compiler tests](../compiler/gownc/tests/imports.rs) reject the wrong callback, exclusive references and moved owners before code generation.

## Go 1.0.1 simple case folding

[Run the cycles](../tests/pass/go-fold.gown) from [letter_test.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter_test.go) with all 19 starting positions. Exercise both argument orders of the eleven comparisons shared by [strings](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go) and [bytes](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes_test.go). Check empty, unequal, decomposed, supplementary, NUL, malformed and surrogate inputs. Compare the 94 exceptional pairs against the pinned sources with `python3 -B scripts/go_source.py --mirror target/go`. Require E204 on line 8 of the [moved argument](../tests/fail/fold-moved.gown) with no output file.

## Go 1.0.1 Unicode predicates

Compare the ten category tables against the pinned tree with `python3 -B scripts/go_source.py --mirror target/go`. [Native cases](../tests/pass/go-unicode.gown) cover all 256 Latin-1 property masks, 160 examples from [letter_test.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter_test.go) and [digit_test.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/digit_test.go), invalid values, stride gaps and supplementary code points. Check titlecase, combining marks, Roman numerals and the exclusion of U+180E from both graphic and printable characters. Exercise named predicates in [string searches](../tests/pass/go-string-search.gown). In `core`, check that category data needs no allocation, private bounds and readers stay hidden, and both compiler paths reject a string argument with E102.

## Go 1.0.1 Unicode case mapping

[The native case fixture](../tests/pass/go-unicode.gown) runs all 71 rows of [caseTest](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter_test.go) and seven additional examples, including an odd range start, titlecase and an unmapped code point. Verify constant values, aliases and the private table in `core`. Reject [text as a code point](../tests/fail/unicode-string.gown) with E102 on line 6 before producing output. Compare all 336 ranges, covering 2,989 code points, with the upstream tree using `python3 -B scripts/go_source.py --mirror target/go`. Check upper, lower and title deltas independently of the host Unicode library.

## Go 1.0.1 splitting and joining

Check [the tagged examples](../tests/pass/go-split.gown) by piece count, contents and reconstruction. Cover both separator policies, empty separators and inputs, multibyte code points, Unicode whitespace and limits through the maximum integer. Replace a label after joining a server name and check that both the original and joined text survive. Reject [joining a moved slice](../tests/fail/join-moved.gown) with `E204` at line 8.

## Go 1.0.1 flag declarations

Use [the flag tests](../tests/pass/go-flags.gown) to check integer, string and boolean defaults, both dash forms, repeated settings, stopping rules, lookup snapshots, independent suffixes and errors. Verify that a moved [argument vector](../tests/fail/flag-args-moved.gown) gives `E204` at line 9. Import aliases, the `core` rejection and both compiler entry points are covered by [the compiler tests](../compiler/gownc/tests/flags.rs).

## Integer parsing and formatting in go1.27.5

The [native cases](../tests/pass/go-parse-values.gown) retain the earlier integer and boolean corpus with current expected widths. Check 140 round trips for the signed endpoints, zero and the unsigned maximum in every base from 2 to 36. Compare decimal output with `fmt.Sprintf`. Reject invalid separators, explicit-base underscores, invalid bit sizes and bases. An eight-bit unsigned parse of `256` must return 255 and `ErrRange`. Match that cause through wrapping and reject an error with the same message but a different identity. [The typed codec case](../tests/pass/go-hex.gown) also extracts the offending byte after wrapping.

## Go 1.0.1 integer formatting

Run the [integer cases](../tests/pass/go-fmt.gown) as native programs on all three hosts. The only output is `ok`. The first 39 cases use the distinct signed integer inputs and expected strings from the [tagged table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/fmt/fmt_test.go). They include `int64(-1 << 63)` formatted with `%b`. Another 27 calls cover dynamic widths, exceptional inputs, UTF-8, both limits, precision above 65, plain printing and ownership. Check in the sanitizer suite too.

[Compiler checks](../compiler/gownc/tests/formatting.rs) require the alloc profile to work through a package alias. Verify that [reusing an expanded argument](../tests/fail/fmt-moved.gown) produces `E204` on line 8. Wrong types and mixed expansion fail with `E102` before code emission.

## Go 1.0.1 variadic calls

The [native program](../examples/variadic.gown) prints `0`, `6`, `42`, `123`, `3`, `456` and a deferred `65` on separate lines. Check both packing and forwarding. Three calls to `next` establish the order of fixed and variadic arguments. Reusing a [transferred slice](../tests/fail/variadic-moved.gown) fails on line 8 with `E204`. Neither the IR command nor the builder may publish output for a rejected call.

[Compiler cases](../compiler/gownc/tests/variadic.rs) check malformed declarations, wrong types, misplaced expansion, a fixed-arity function with the same name in another package, the core profile, spacing and generated documentation. Run the shared fixtures through the sanitizer on Ubuntu and macOS.

## Go 1.0.1 slash path joining

[Run the 11 tagged Join examples](../tests/pass/go-path-join.gown) with direct arguments and with the original reassignment and forwarding helper. Exercise leading, interior and trailing empty components, cleaning, non-ASCII components, the empty tail and the `[]string` spread. Require `ok` and exactly three ordered calls to `step`. Check ownership of each element, wrong argument types, a live loan, local package aliases and [E204 at line 8](../tests/fail/path-join-moved.gown) after moving the expanded slice. Recheck deferred integer and byte calls and SQL argument conversion.

## Go 1.0.1 path matching

Run [the 49 original tagged cases and the go1.27.5 updates](../tests/pass/go-path-match.gown), including escaped characters, Unicode ranges, a four-byte character, repeated stars, slashes in classes, complete consumption and malformed suffixes. Expect `ok`. Verify a distinct error with the same text fails the identity test. [A moved pattern](../tests/fail/path-match-moved.gown) must report `E204` on line 8 without emitting code. Check [the same 49 tagged rows](../tests/pass/go-path-match.gown) for `filepath.Match` on Unix. On Windows follow the original driver by skipping the 11 escape patterns, cleaning the other 38 pairs and checking 7 additional raw backslash cases separately. Require distinct error identities across packages even at O2. The IR must define each sentinel once.

## Go 1.0.1 host paths

The [host fixture](../tests/pass/go-filepath.gown) checks the two separator constants, 36 shared cleaning cases, 56 other shared operations and 39 relative paths. This includes 11 forwarded Join cases, zero and one argument calls and leading empty elements. Add eight Unix absolute path cases or 109 Windows cases, including 16 more cleaning examples and 22 volume names. Use literal expected values in each arm, including both forms of UNC paths. Check a second clean, a Unicode component, separator conversion and preservation of empty list entries. Each host must print its path separator byte, list separator byte and `ok`. The [compiler cases](../compiler/gownc/tests/file_output.rs) check a nonprinting `alloc` caller and [an owner replacement](../tests/fail/filepath-loan.gown) with a live extension. Expect `E201` on line 8 and no IR or executable.

## Go 1.0.1 repository selection

The [selector tests](../cmd/gown/src/project/repository.rs) use the original 35 labels in both orders, omit `go1` and try close spellings and an empty list. The [module checks](../tests/modules.py) use distinct numeric outputs for a default checkout, a tagged file, a tagged directory and an exact dependency version. Keep explicit mappings and manifest requirements authoritative. Test an uppercase label even on a case-insensitive file system. Missing slashes, missing hostnames, ambiguous checkouts, missing manifest pins and symbolic links on Unix must fail consistently on `check`, `emit-llvm`, `build` and `run` without an executable. The fixture performs no fetches.

## Go 1.0.1 return forwarding

The [results fixture](../tests/pass/results.gown) forwards two owners and an error on success, failure and discard. Keep its three printed values and its six acquisitions and six releases at O0 and O2. The [compiler checks](../compiler/gownc/tests/results.rs) require exactly one call in the forwarding body, `E103` on wrong arity or type at either result and `E204` on an input moved before the call. The Base64 decoders exercise public forwarding across a package boundary on all hosts.

## Base32 and Base64 stream checks

The [native tests](../tests/pass/go-block-stream.gown) check six encodings across 155 input and write-size pairs, with partial groups, short reads, padding errors, long newline runs, a stalled reader and a short writer. Verify native output at both optimization levels and run AddressSanitizer. The [compiler cases](../compiler/gownc/tests/block_streams.rs) cover aliases, the error location for a wrong encoding (E102), conflicting endpoint access (E201), missing exclusive borrows (E203), moves (E205) and deferred cleanup (E206). The desktop rejection cases must generate no IR or executable. Run the [Go comparison](standard-library.md#reproduce-the-base32-and-base64-stream-comparison) after changing read sizes or error timing.

## Test context checks

Run the [context comparisons](standard-library.md#reproduce-the-test-context-comparison), [compiler checks](../compiler/gownc/tests/testcontext.rs) and [driver checks](../tests/tooling.py). Test cancellation before the first Cleanup callback and after deferred calls, shared signals, independent states and retained handles. The [fixture](../tests/pass/go-testcontext.gown) releases six allocations. The 1,024-pair case releases 1,032 at both optimization levels. Reject [a shared receiver](../tests/fail/testcontext-alias.gown), [closing Done](../tests/fail/testcontext-close.gown) and [reading internal state](../tests/fail/testcontext-secret.gown).

## Test cleanup checks

Run the [cleanup comparisons](standard-library.md#reproduce-the-test-cleanup-comparison), [compiler tests](../compiler/gownc/tests/testcleanup.rs) and [driver checks](../tests/tooling.py). Verify callback order across helpers, test returns, FailNow and SkipNow. The [fixture](../tests/pass/go-testcleanup.gown) releases six allocations. The 2,048-callback case releases 2,056 allocations at both optimization levels. Reject [a retained borrow](../tests/fail/testcleanup-retain.gown), [reuse of a moved buffer](../tests/fail/testcleanup-payload.gown) and [a forged handle](../tests/fail/testcleanup-direct.gown).

## Formatted test message checks

Run the [formatting comparisons](standard-library.md#reproduce-the-formatted-test-message-comparison), [compiler tests](../compiler/gownc/tests/testformat.rs) and [test driver checks](../tests/tooling.py). Verify direct and interface calls, skipped and failed messages, deferred cleanup, helper attribution and the first error after quiet logging. The [fixture](../tests/pass/go-testformat.gown) releases 18 allocations and resizes 14 times. Reject [mixed arguments](../tests/fail/testformat-mix.gown), [reuse after expansion](../tests/fail/testformat-move.gown) and [non-integer inputs](../tests/fail/testformat-type.gown).

## Test termination checks

Run the [termination comparisons](standard-library.md#reproduce-the-test-termination-comparison), [compiler tests](../compiler/gownc/tests/testexit.rs) and [driver checks](../tests/tooling.py). Check the caller location, a quiet skip, a prior failure and isolation of the following test. Expect four releases for the [recursive fixture](../tests/pass/go-testexit.gown). Reject a [read-only receiver](../tests/fail/testexit-alias.gown), [forged locations](../tests/fail/testexit-fatal.gown) and [a result across a stopping helper](../tests/fail/testexit-forward.gown).

## Test helper location checks

Run the [location comparisons](standard-library.md#reproduce-the-test-helper-location-comparison), [compiler tests](../compiler/gownc/tests/testhelper.rs) and [test driver checks](../tests/tooling.py). Verify first failure columns and crossing an import boundary. Expect nine releases for the [direct, nested and recursive cases](../tests/pass/go-testhelper.gown). Reject [forged frames](../tests/fail/testhelper-private.gown), [a shared receiver](../tests/fail/testhelper-shared.gown) and [an escaping test state](../tests/fail/testhelper-escape.gown). An ordinary helper that never calls Helper must require no trace storage.

## Test attribute checks

Run the [attribute comparisons](standard-library.md#reproduce-the-test-attribute-comparison), [compiler tests](../compiler/gownc/tests/testattr.rs) and [CLI tests](../tests/tooling.py). Check both receiver types, Unicode spacing, tabs in values, quoted line breaks and verbose-only valid events. The [ordinary program](../tests/pass/go-testattr.gown) makes no allocation for valid literal attributes. Reject [forged positions](../tests/fail/testattr-position.gown), [an escaping borrow](../tests/fail/testattr-escape.gown) and [a read-only state](../tests/fail/testattr-shared.gown).

## Test helper checks

Run the [Go comparisons](standard-library.md#reproduce-the-test-helper-comparison), [compiler tests](../compiler/gownc/tests/testtb.rs) and [driver checks](../tests/tooling.py). Check a quiet success in both local and explicit-package mode. Verify that a failure flushes its earlier messages exactly once and retains the first location. Expect four releases in the [ordinary program](../tests/pass/go-testtb.gown). Reject [forged coordinates](../tests/fail/testtb-position.gown), [a read-only mutation](../tests/fail/testtb-readonly.gown) and [a detached borrow](../tests/fail/testtb-worker.gown).

## Testing package checks

Run the [mode and metadata comparisons](standard-library.md#reproduce-the-testing-flag-comparison), [compiler tests](../compiler/gownc/tests/testing.rs) and [CLI tests](../tests/tooling.py). Vary both flags independently and explicitly reset them. A dependency importing testing first sees the same configuration. Invalid local dependencies must name their own file even with an empty selection. Check all 84 registered imports in the candidate installation. Reject [forged error positions](../tests/fail/testing-position.gown), [overflowing columns](../tests/fail/testing-width.gown) and [an escaping test loan](../tests/fail/testing-worker.gown).

## Atomic pointer checks

Run the [Go comparison](standard-library.md#reproduce-the-atomic-pointer-comparison) and [compiler tests](../compiler/gownc/tests/atomicptr.rs). The [lifetime test](../tests/pass/go-atomicptr.gown) retains a local after its helper returns and drops a populated pointer at exit. Expect five releases. The [eight-worker test](../tests/scheduler/atomicptr.gown) races loads with replacements. Expect one winner, 1,024 increments across the two targets and 13 releases. Reject [a raw address](../tests/fail/atomicptr-raw.gown), [a cycle](../tests/fail/atomicptr-cycle.gown), [aliased arguments](../tests/fail/atomicptr-conflict.gown) and [an escaping loan](../tests/fail/atomicptr-worker.gown) before emission.

## Atomic value checks

Run the [Go comparison](standard-library.md#reproduce-the-atomic-value-comparison) and [compiler tests](../compiler/gownc/tests/atomicvalue.rs). Compare the empty state to a stored zero and preserve both signed limits. Reject [a nil replacement](../tests/fail/atomicvalue-new.gown), [a captured loan](../tests/fail/atomicvalue-worker.gown) and [an update through a shared loan](../tests/fail/atomicvalue-shared.gown) before output. Verify three releases in the [scalar test](../tests/pass/go-atomicvalue.gown) and 13 in the [eight-worker test](../tests/scheduler/atomicvalue.gown).

## Atomic counter checks

Run the [Go comparison](standard-library.md#reproduce-the-atomic-counter-comparison) and [compiler tests](../compiler/gownc/tests/atomic.rs). Check the generated instruction width and sequential ordering. Verify six releases in the [boundary program](../tests/pass/go-atomic.gown) and 14 in the [eight-worker program](../tests/scheduler/atomic.gown). Try one and three pool workers and native threads at O0 and O2. The compiler must reject [a copied handle](../tests/fail/atomic-copy.gown), [an update under a read loan](../tests/fail/atomic-borrow.gown), [the wrong scalar width](../tests/fail/atomic-width.gown) and [a borrowed address escaping to a worker](../tests/fail/atomic-worker.gown) before emitting code.

## Context callback checks

Run the [callback comparison](standard-library.md#reproduce-the-context-callback-comparison) and [compiler tests](../compiler/gownc/tests/ctxafter.rs). The compiler must reject [an escaping borrow](../tests/fail/ctxafter-borrow.gown), [a moved owner after stop](../tests/fail/ctxafter-lost.gown) and [arguments to stop](../tests/fail/ctxafter-stop.gown) before output. Check seven balanced allocations in the [inert program](../tests/pass/go-ctxafter.gown) and 13 in the [worker program](../tests/scheduler/ctxafter.gown). Keep time.AfterFunc rearming and the prohibition on replaying unique owners in the regression set.

## Cancellation cause checks

Run the [comparison](standard-library.md#reproduce-the-cancellation-cause-comparison) and [compiler tests](../compiler/gownc/tests/ctxcause.rs). Include the fixed-clock ordering case. Check the [wrong signature](../tests/fail/ctxcause-assign.gown), [escaping error borrow](../tests/fail/ctxcause-ref.gown) and [uninitialized deferred call](../tests/fail/ctxcause-deferzero.gown) before emission. The [basic case](../tests/pass/go-ctxcause.gown) releases 13 allocations and the [worker race](../tests/scheduler/ctxcause.gown) releases 12. Run both optimization levels, native threads and pools of one and three workers.

## Context deadline checks

Run the [controlled comparison](standard-library.md#reproduce-the-context-deadline-comparison) and [compiler tests](../compiler/gownc/tests/ctxdeadline.rs). Reject [an integer timestamp](../tests/fail/ctxdeadline-type.gown), [an escaping borrow](../tests/fail/ctxdeadline-escape.gown) and [a missing second result](../tests/fail/ctxdeadline-pair.gown) before output. Keep the [TCP suite](../tests/tcp.py) and timer drivers in the regression set. Require ten balanced allocations in the [basic case](../tests/pass/go-ctxdeadline.gown) and 19 in the [worker case](../tests/scheduler/ctxdeadline.gown). Test native threads and one and three pool workers at O0 and O2.

## Context value checks

Run the [comparison](standard-library.md#reproduce-the-context-value-comparison) and [compiler tests](../compiler/gownc/tests/ctxvalue.rs). Verify that [sending to Done](../tests/fail/ctxvalue-send.gown), [escaping a borrowed context](../tests/fail/ctxvalue-escape.gown) and [reading a moved buffer as a key](../tests/fail/ctxvalue-moved.gown) fail before emission. Confirm the [basic case](../tests/pass/go-ctxvalue.gown) releases all ten allocations while checking nil and shared channel identity. The [eight-worker case](../tests/scheduler/ctxvalue.gown) must release all 22 allocations on native threads and with one and three pool workers at O0 and O2.

## Pool checks

Run the [buffer pool comparison](standard-library.md#reproduce-the-buffer-pool-comparison) and [compiler tests](../compiler/gownc/tests/pool.rs). Check [moving a borrowed buffer](../tests/fail/pool-loan.gown), [returning one twice](../tests/fail/pool-twice.gown), [a capturing factory](../tests/fail/pool-capture.gown) and [calling a cleared factory](../tests/fail/pool-clear.gown) before emission. The [basic program](../tests/pass/go-pool.gown) must release all 85 allocations, including overflow and cached leftovers. The [worker case](../tests/scheduler/pool.gown) must release all 20. Check the total after 128 increments on native threads and pools of one and three workers at O0 and O2.

## Shared map checks

Run the [shared map comparison](standard-library.md#reproduce-the-shared-map-comparison) and [compiler tests](../compiler/gownc/tests/syncmap.rs). Check that an [escaping borrow](../tests/fail/syncmap-escape.gown), a [moved capture](../tests/fail/syncmap-moved.gown) and a [wrong result type](../tests/fail/syncmap-void.gown) fail before output. The [basic case](../tests/pass/go-syncmap.gown) must release all four allocations. The [handoff case](../tests/scheduler/syncmap.gown) must release all 29 allocations at O0 and O2. It grows from eight to nine entries once, so the handoff counter requires one resize for this program and zero by default. Exercise native threads and pools with one and three workers.

## Condition checks

Run the [notification comparison](standard-library.md#reproduce-the-condition-comparison). The [compiler tests](../compiler/gownc/tests/cond.rs) cover registration order, borrowed receivers, lock aliases and invalidation through a helper or worker. Require E210 before emission for an [unlocked wait](../tests/fail/cond-no-lock.gown) and [wrong lock](../tests/fail/cond-wrong-lock.gown). Dynamic invalid Wait must trap before output. The [scheduler case](../tests/scheduler/cond.gown) runs on native threads and one and three pool workers. Expect 16 balanced allocations for that case and 13 for the [basic case](../tests/pass/go-cond.gown) at O0 and O2.

## Stored initializer checks

Run the [once function comparison](standard-library.md#reproduce-the-once-function-comparison). The [compiler tests](../compiler/gownc/tests/oncefunc.rs) check independent caches, signatures, profile restrictions and transfer of unused owners. The [basic fixture](../tests/pass/go-oncefunc.gown) covers reassignment after defer, direct use in Once.Do and WaitGroup.Go, shared initialization and dropping an unused wrapper. The [handoff](../tests/scheduler/oncefunc.gown) covers detached use after parent return and two aliases observed by ten workers. Require 24 and 19 balanced allocations respectively, and run the handoff on native threads and on one and three workers at O0 and O2.

## Once checks

Run the [Go comparison](standard-library.md#reproduce-the-once-comparison). The [compiler tests](../compiler/gownc/tests/once.rs) verify synchronous capture, nested borrows, invalid aliases and forbidden moves. Preserve rejection before code generation for [reentry](../tests/fail/once-reenter.gown), [read-only receivers](../tests/fail/once-shared.gown) and [escaping captures](../tests/fail/once-escape.gown). The [desktop suite](../tests/desktop.py) runs the [ten-worker case](../tests/scheduler/once.gown) on native threads and one- and three-worker pools. Expect 16 balanced allocations for this handoff and separately for the [basic case](../tests/pass/go-once.gown) at both optimization levels.

## Lock checks

Run the [lock comparison](standard-library.md#reproduce-the-lock-comparison). The [compiler tests](../compiler/gownc/tests/locks.rs) cover aliases, borrowed interfaces, method dispatch, profiles and the point where the compiler loses knowledge of a local lock's mode. Verify that [unmatched releases](../tests/fail/locks-unlocked.gown) and [upgrades](../tests/fail/locks-upgrade.gown) fail with E210 before emission. The [desktop suite](../tests/desktop.py) checks three dynamic invalid releases and the [task handoff](../tests/scheduler/locks.gown) under both schedulers. The [memory suite](../tests/memory.py) requires two balanced allocations for the basic case and seven for the task handoff at O0 and O2.

## Wait group count checks

Run the [barrier comparison](standard-library.md#reproduce-the-wait-group-comparison) and [scheduled barrier](../tests/scheduler/waitcount.gown) on native threads and one- and three-worker pools. The [ownership harness](../tests/memory.py) expects five acquisitions and releases for the mixed case. Preserve the existing cleanup-before-Wait and early parent return checks. The [compiler cases](../compiler/gownc/tests/waitcount.rs) cover imports, profiles, helper calls, captured handles and joins. Test known bad counts before LLVM emission. The [desktop checks](../tests/desktop.py) verify that dynamic negative counts, extra Done and overflow trap before output.

## Embedded time zone checks

Use the [full archive comparison](standard-library.md#reproduce-the-embedded-zone-comparison). The [native example](../tests/pass/go-tzdata.gown) checks the two locations in Go's embedded data test across winter and summer. The [compiler cases](../compiler/gownc/tests/tzdata.rs) cover direct, transitive and unreachable imports, deduplication, private names, alias collisions, allocation profiles, shadowing and coexistence with a blank embed import. The [installed checks](../tests/installed.py) inspect the linked executables for the exact archive with and without an explicit data-only import.

## Function timer checks

Run the [function timer comparison](standard-library.md#reproduce-the-function-timer-comparison) and earlier clock tests. The [execution case](../tests/pass/go-afterfunc.gown) checks nil C, a changed outer value, discarded handles, moves and stop/reset outcomes. The [overlap test](../tests/scheduler/afterfunc.gown) keeps one invocation blocked while the second enters, and checks that the first call respects the requested delay. Run it with native threads and pools of one and three workers at both optimization levels. The [allocator checks](../tests/memory.py) wait for worker cleanup and require seven acquisitions and seven releases. The [compiler checks](../compiler/gownc/tests/afterfunc.rs) cover aliases, schedule generation, repeatability and rejected inputs before LLVM output.

## Caller supplied zone data checks

Run the [file comparison](standard-library.md#reproduce-the-caller-supplied-zone-comparison). The [scheduler case](../tests/scheduler/zonefile.gown) races sixteen loads and checks that timestamps retain the same location after the senders return. Test native threads and pools of one and three workers at both optimization levels. The [compiler tests](../compiler/gownc/tests/zonefile.rs) cover aliases, library cleanup, the two worker modes, profile restrictions, private entry points, seven invalid calls and matching diagnostics before code generation. The [allocation fixture](../tests/pass/go-zonefile.gown) checks duplicate and distinct entries with balanced cleanup.

## Time zone interval checks

Run the [transition comparison](standard-library.md#reproduce-the-zone-boundary-comparison) and the ordinary daylight, location and calendar regressions. The [native fixture](../tests/pass/go-zonebounds.gown) checks both endpoints at the spring and autumn crossings without allocation. The [compiler checks](../compiler/gownc/tests/zonebounds.rs) cover aliasing, profile selection, archive inclusion and seven invalid uses including a live exclusive loan. The [host case](../tests/data/time/zones.gown) uses the same fixed and recurring rules as the earlier zone tests.

## Named location checks

Run the [all-zone comparison](standard-library.md#reproduce-the-named-location-comparison) and the local zone and parsing regressions. The [compiler tests](../compiler/gownc/tests/locationdata.rs) check one archive per program using LoadLocation and no archive for ordinary time queries. Eight rejections check input, arity, results, private access and aliasing. The [native fixture](../tests/pass/go-locationdata.gown) uses six allocations, six releases and eight resizes. The mirror check in [the inventory script](../scripts/stdlib_inventory.py) verifies both copied files against the pinned tree.

## Daylight saving checks

Run [the comparison across eight time zones](standard-library.md#reproduce-the-daylight-saving-comparison). The [desktop driver](../tests/data/time/zones.gown) prints offsets, names and flags immediately before and at both Pacific transitions. The Windows job supplies a recurring rule and a fixed zone. Unix jobs use TZ. The [public fixture](../tests/pass/go-daylight.gown) needs zero allocations. The [compiler checks](../compiler/gownc/tests/daylight.rs) cover aliasing, profiles and five rejected cases including a conflicting loan.

## Timestamp parse failure checks

Run the [detailed error comparison](standard-library.md#reproduce-the-parse-error-comparison) and the ordinary layout, location and wire comparisons. The [desktop fixture](../tests/pass/go-parseerror.gown) retains the result after replacing both inputs and uses 65 allocations, 65 releases and 44 resizes. The [compiler tests](../compiler/gownc/tests/parseerror.rs) verify two package orders, alias handling, nested ParseError records and a single parser body. Ten rejected programs cover fields, arity, wrong results, visibility, moves and a live field borrow.

For the separate record support audit, `type Entry struct { When time.Time }` currently fails with E102. Keep it separate from public-name measurements. Time is a compiler-defined six-word value and the nested type check currently expects ordinary records.

## Duration arithmetic checks

Run the [calculation comparison](standard-library.md#reproduce-the-duration-calculation-comparison) under UTC, New York and Seoul. The [native fixture](../tests/pass/go-timecalc.gown) uses 15 allocations, 15 releases and 19 resizes. The [compiler tests](../compiler/gownc/tests/timecalc.rs) cover aliases, result lifetime and profiles. Eight negative programs check arity, argument and result types, a private helper and an exclusive borrow conflict before code generation.

## Timer controller checks

Run [the timer control comparison](standard-library.md#reproduce-the-timer-control-comparison) and the earlier recurring tick comparison. The [desktop suite](../tests/desktop.py) independently predicts stop results and deadlines. It verifies [controller transfers to workers](../tests/scheduler/timers.gown) on native threads and on pools with one or three workers at both optimization levels. Dynamic nonpositive intervals trap on construction or reset. The [native fixture](../tests/pass/go-timers.gown) uses five allocations and five releases with no resizes. [Compiler tests](../compiler/gownc/tests/timers.rs) check aliases, the std requirement, move origins and 17 invalid calls including direction, field writes, period bounds and overlapping loans.

## Sleep and recurring tick checks

Run [the virtual clock comparison](standard-library.md#reproduce-the-recurring-tick-comparison). [Desktop tests](../tests/desktop.py) compute each deadline independently at both optimization levels and run [two competing readers](../tests/scheduler/ticks.gown) on native threads and pools with one or three workers. Assert positive sleep duration, strictly increasing scheduled times at integral periods, nil nonpositive ticks, no immediate backlog and no early overflow. Avoid a narrow upper bound on wall time. [The public fixture](../tests/pass/go-ticks.gown) expects five acquisitions, five releases and no resizing. [Compiler tests](../compiler/gownc/tests/ticks.rs) cover aliases, clock profiles, receiver direction, ten invalid calls and borrow errors. Repeat cancellation, deadline and parked worker cleanup checks.

## Timestamp encoding checks

Run [the timestamp comparison](standard-library.md#reproduce-the-timestamp-encoding-comparison) and [location parser checks](#location-parser-checks). [The native case](../tests/pass/go-timewire.gown) passes timestamps through the six binary and text interfaces, preserves a binary prefix on failure, verifies version 2 negative seconds and keeps the destination intact on bad binary frames. Expect 23 acquisitions, 23 releases and 49 resizes. [Compiler tests](../compiler/gownc/tests/timewire.rs) reject 13 incorrect calls and loans and check receiver mode, argument type and missing methods through an interface.

## Location parser checks

Run [the parser comparison](standard-library.md#reproduce-the-location-parser-comparison) and [the calendar comparison](standard-library.md#reproduce-the-calendar-arithmetic-comparison). The [desktop case](../tests/data/time/zones.gown) interprets PST at half past midnight on March 31, 2024. Expect 01:30 PDT in Los Angeles and a fixed PST at zero offset in Seoul. The [fixture](../tests/pass/go-locparse.gown) expects 19 allocations, 19 releases and three resizes. [Compiler tests](../compiler/gownc/tests/locparse.rs) verify shared parsing across imports and nine invalid calls and loans.

## Calendar arithmetic checks

[Calendar tests](../tests/pass/go-dates.gown) check normalization, location equality, lossless fixed names, out-of-range names, offset seconds and reused inputs. Expect 16 allocations, 16 releases and 15 resizes. [Compiler checks](../compiler/gownc/tests/dates.rs) enforce the std profile, test an alias and reject 15 invalid calls, operations and borrow conflicts. Run the [calendar comparison](standard-library.md#reproduce-the-calendar-arithmetic-comparison). The [desktop tests](../tests/desktop.py) distinguish a calendar day from exactly 24 hours. Check local noon before and after both 2024 transitions, with 23 and 25 elapsed hours in Los Angeles and 24 in Seoul.

## Calendar layout checks

[The fixture](../tests/pass/go-timelayout.gown) checks month lengths, day zero, leap centuries, day-of-year conflicts, nanosecond truncation, optional fractions, numeric offset fields, abbreviated zones, literal names and buffer prefixes. Expect 43 allocations, 43 releases and 81 resizes. The [compiler tests](../compiler/gownc/tests/timelayout.rs) cover ten invalid uses including access to a moved destination or a live view. Repeat [the layout comparison](standard-library.md#reproduce-the-calendar-layout-comparison), the duration comparison and the earlier calendar checks.

## Duration text checks

[The fixture](../tests/pass/go-duration.gown) checks signs, both micro symbols, compound terms, trimming, truncation below a nanosecond and both signed limits. Also reject a sum of two magnitudes of 2⁶³ without allowing the unsigned accumulator to wrap. Expect 21 allocations, 21 releases and 24 resizes. [The compiler tests](../compiler/gownc/tests/duration.rs) check aliases, profiles, input and result lifetimes and ten rejected programs. Run [the Go comparison](standard-library.md#reproduce-the-duration-text-comparison) at O0 and O2.

## Clock conversion and arithmetic checks

[The native fixture](../tests/pass/go-timeunits.gown) checks signed epochs, local and wall readings, date layouts, ISO boundaries, rounding and both elapsed bounds. The difference from the zero time to 2100-01-01 UTC previously appeared negative. Expect 9,223,372,036,854,775,807 nanoseconds in that direction and −9,223,372,036,854,775,808 in reverse. Expect six allocations, six releases and ten resizes. [The compiler checks](../compiler/gownc/tests/timeunits.rs) cover import aliases, std access and 11 negative programs. Repeat [the Go comparison](standard-library.md#reproduce-the-timestamp-comparison) after arithmetic or representation changes.

## JPEG writing checks

[The fixture](../tests/pass/go-jpegencode.gown) exercises grayscale, color, planar input, a partial block, invalid sizes, empty chroma storage, impossible strides and writer errors. Expect 104 acquisitions and releases. [Compiler tests](../compiler/gownc/tests/jpegencode.rs) check shared imports, profiles, source lifetime and 13 invalid uses. Run the [Go writer comparison](standard-library.md#reproduce-the-jpeg-writing-comparison) for exact output and cross-reading and repeat the [block tests](standard-library.md#reproduce-the-jpeg-pixel-comparison) for transform changes.

## JPEG pixel checks

[The decoder fixture](../tests/pass/go-jpegdecode.gown) covers the three frame markers, positive and negative coefficient differences, progressive refinement, restart numbering, malformed segments, truncated scans and both allocation limits. Expect 250 acquisitions and releases. The [compiler tests](../compiler/gownc/tests/jpegdecode.rs) check import aliases, ownership, profiles and 13 rejected programs before emission. Run the [pixel and transform comparisons](standard-library.md#reproduce-the-jpeg-pixel-comparison) and repeat the header comparison when changing the shared reader.

## JPEG header checks

[The configuration fixture](../tests/pass/go-jpeg.gown) checks JFIF and Adobe selection, repeated identifiers, unsupported precision, short segments, bad sampling factors, fill bytes and missing scans. Expect 105 acquisitions and releases. [Compiler cases](../compiler/gownc/tests/jpeg.rs) cover allocation, reader lifetimes and 12 invalid programs. Run the [Go comparison](standard-library.md#reproduce-the-jpeg-header-comparison) for changes to marker and component handling.

## GIF output checks

[The fixture](../tests/pass/go-gifencode.gown) checks global table reuse, delays, short writes and seven injected writer failures, frame offset translation, invalid storage, bad frame counts and a generic conversion. Expect 152 acquisitions, 152 releases and six resizes. [Compiler tests](../compiler/gownc/tests/gifencode.rs) include 13 invalid programs. Reproduce the [writer comparison](standard-library.md#reproduce-the-gif-writing-comparison) after changes to palette quantization, dithering or LZW.

## GIF sequence checks

[The fixture](../tests/pass/go-gifall.gown) requires complete timing data, independently owned palettes and cleanup on errors after a successful frame. Expect 91 acquisitions, 91 releases and six resizes. [Compiler cases](../compiler/gownc/tests/gifall.rs) include 12 invalid programs. Run the [sequence comparison](standard-library.md#reproduce-the-gif-sequence-comparison) and check both sides of the frame limit.

## GIF frame checks

[The native fixture](../tests/pass/go-gif.gown) checks header length, global and local tables, transparent index extension, frame offsets, bad bounds, invalid LZW padding and the frame pixel limit. Expect 83 acquisitions and releases. [Compiler tests](../compiler/gownc/tests/gif.rs) cover aliases, profiles, image ownership and 14 rejected programs. Run the [comparison](standard-library.md#reproduce-the-gif-comparison) after changing color tables, sub-blocks or interlacing.

## PNG output checks

[The fixture](../tests/pass/go-pngencode.gown) round-trips hidden color, alpha and packed indices. It checks short writes, an injected failure at each of nine writes, an empty image and an invalid index. Expect 231 acquisitions and releases. [Compiler checks](../compiler/gownc/tests/pngencode.rs) cover aliases, allocation profiles, last-use borrows and 12 rejected programs. Use the [Go reader and writer](standard-library.md#reproduce-the-png-writing-comparison) to check the same pixels and raw scanlines independently.

## PNG pixel checks

Run both the [pixel](standard-library.md#reproduce-the-png-pixel-comparison) and [header](standard-library.md#reproduce-the-png-header-comparison) comparisons for shared chunk changes. Include short final rows, extra compressed input on each side of a 4 KiB boundary, interrupted IDAT chunks, split trailers, invalid filters and empty interlace passes. [The fixture](../tests/pass/go-pngdecode.gown) checks hidden straight color, transparency keys, out-of-range palette indices, explicit resource limits and empty images on error. Expect 112 acquisitions and releases. [Compiler tests](../compiler/gownc/tests/pngdecode.rs) cover imports, profile and lifetime boundaries plus 13 rejections.

## PNG configuration checks

[The header fixture](../tests/pass/go-png.gown) checks reads up to IDAT, premultiplied palette entries, palette extension, invalid order, checksums, truncation and zero results on error. [Compiler cases](../compiler/gownc/tests/png.rs) guard package identity, visibility, profiles, moves and 14 rejected programs. [The comparison](standard-library.md#reproduce-the-png-header-comparison) includes the pinned PNG test corpus and generated boundaries. The allocation test checks all 52 acquisitions are released.

## Planar image checks

Run the [layout comparison](standard-library.md#reproduce-the-planar-image-comparison) for YCbCr and NYCbCrA changes. [The native fixture](../tests/pass/go-ycbcr.gown) checks nonoverlapping storage, malformed strides, zero area, alpha, negative coordinates and rounding close to the largest integer. [Compiler tests](../compiler/gownc/tests/ycbcr.rs) exercise import aliases, simultaneous loans, rejection of nested image transfers to workers and 17 negative programs. [The external allocator](../tests/memory.py) also checks four invalid plane layouts, including two whose individual plane sizes fit but whose sums overflow.

## Drawing checks

[The drawing program](../tests/pass/go-draw.gown) covers index zero, absent entries, uniform snapshots, clipped alpha, both operators, self-copy in two directions, drawer dispatch and a checkerboard. [Compiler cases](../compiler/gownc/tests/draw.rs) check import identity, qualified records including os.File aliases, profiles, ABI exclusions and 25 invalid calls. Run the [Go comparison](standard-library.md#reproduce-the-drawing-comparison) when changing blend arithmetic, coordinates or error diffusion. The desktop cases require rejection by check, emit-llvm, build and run. The memory fixture requires nine acquisitions and nine releases.

## Image checks

[The native case](../tests/pass/go-image.gown) covers negative coordinates, empty rectangles, channel order, zero alpha, moves, short and malformed buffers and a JSON round trip with two named point fields. Expect 60 acquisitions, 60 releases and 15 resizes at O0 and O2. [The allocator test](../tests/memory.py) checks five invalid dynamic sizes at both levels with zero allocations before the trap. [The compiler tests](../compiler/gownc/tests/image.rs) exercise field separation, type identity, layout limits and profile selection. All 27 `image-` rejections must agree on check, emit-llvm, build and run with no IR or executable. See [the Go comparison](standard-library.md#reproduce-the-image-comparison) for geometry and the nine buffer formats.

## Color and palette checks

[The native test](../tests/pass/go-color.gown) covers every gray and alpha byte, premultiplication, zero alpha, chroma saturation, CMYK black, caller-defined colors, palette ties, bounds and independent tables. At O0 and O2 expect four acquisitions, four releases and no resizes. [Compiler tests](../compiler/gownc/tests/color.rs) exercise aliases, shared interfaces, last use and profiles. All 20 `color-` inputs must fail identically before code generation across four commands. Use the [two-level Go comparison](standard-library.md#reproduce-the-color-and-palette-comparison) for all model and palette output.

## ZIP writer checks

[The native test](../tests/pass/go-zip-writer.gown) checks a prefixed archive, a 130,000-byte member, a directory, DOS timestamps, UTF-8, duplicate names, ZIP64 offsets, invalid methods, size limits, a short write, explicit and deferred close and an abandoned archive. At O0 and O2 expect 178 acquisitions, 178 releases and ten resizes. [Compiler tests](../compiler/gownc/tests/zip_writer.rs) check import aliases, profile selection, last use and the retained destination. All 30 `zipw-` rejections must produce consistent diagnostics across check, emit-llvm, build and run. Use the [Go comparison](standard-library.md#reproduce-the-zip-writer-comparison) to verify independent decoding and the ZIP64 directory count.

## ZIP reader checks

[The native test](../tests/pass/go-zip.gown) covers an independent snapshot, a one-byte destination, two opens, ZIP64 fields, checksums, unsupported methods and corrupt offsets. At O0 and O2 expect 188 acquisitions, 188 releases and five resizes. [Compiler tests](../compiler/gownc/tests/zip.rs) cover the alloc and std profiles, aliasing, the shared inflater and ownership transfer to a worker. All 25 `zip-` rejection cases must agree across check, emit-llvm, build and run with no executable or IR. [The installation probe](../tests/installed.py) opens a two-entry file with a space in its path and reads an existing member after closing the archive. Run the [comparison](standard-library.md#reproduce-the-zip-reader-comparison) to check the same Gown code against Go at two optimization levels.

## USTAR checks

[The stream fixture](../tests/pass/go-tar.gown) checks entry skipping, owned headers, final reads, a deferred trailer, path splitting at 155 and 100 bytes, size limits, early EOF, sticky failures and short writes. Expect 245 acquisitions and releases with zero resizes at O0 and O2. [Compiler tests](../compiler/gownc/tests/tar.rs) include aliases and last use. Check the 35 `tar-` rejections with check, emit-llvm, build and run. Expect identical source diagnostics and no executable, IR or program output. [The differential test](standard-library.md#reproduce-the-ustar-comparison) checks full archive bytes and status codes against Go.

## Bzip2 checks

[The native fixture](../tests/pass/go-bzip2.gown) reads concatenated files, one-byte destinations and a one-megabyte run. It distinguishes bad block and file checksums, invalid continuation headers, truncated input, no progress, invalid counts and underlying reader errors. It verifies the structured cause after wrapping. The allocation counter must report 311 acquisitions, 311 releases and nine resizes at O0 and O2.

[Compiler checks](../compiler/gownc/tests/bzip2.rs) cover profile selection, last use, hidden entry points and code generation. Exercise each of the 22 `bz2-` rejection cases with check, emit-llvm, build and run. Require the same diagnostic and no IR, program output or executable. Use the [Go comparison](standard-library.md#reproduce-the-bzip2-comparison) to check every emitted byte and the final error at both optimization levels.

## Gzip checks

[The gzip fixture](../tests/pass/go-gzip.gown) must print `ok` at O0 and O2 with 438 acquisitions, 438 releases and 63 resizes. Exercise all fifteen upstream inputs, a bad header CRC, truncated optional fields, the 512-byte name limit, single-byte reads, 1,024 empty members followed by data, Multistream, invalid levels and sticky output errors. Require the [bidirectional comparison](standard-library.md#reproduce-the-gzip-comparison), raw DEFLATE and zlib comparisons, the [compiler tests](../compiler/gownc/tests/gzip.rs) and all 33 rejections across four actions. Import gzip, flate and zlib together and verify they share one workspace layout and constructor helper while keeping private reset operations inaccessible.

## Zlib checks

[The fixture](../tests/pass/go-zlib.gown) must print `ok` at O0 and O2 with 370 acquisitions, 370 releases and 60 resizes. Cover the fourteen upstream inputs, a bad method with a valid check field, shared DEFLATE error identity, dictionary mutation, unread suffixes, truncated data, sticky EOF and failures in the header, payload or trailer. Exercise all twelve levels, deferred Close, single-byte reads and constructor discard. Run the [bidirectional comparison](standard-library.md#reproduce-the-zlib-comparison), the two raw DEFLATE comparisons and the [compiler tests](../compiler/gownc/tests/zlib.rs). Reject all 32 invalid uses across four actions.

## DEFLATE writer checks

[The native writer](../tests/pass/go-deflate.gown) must print `ok` at O0 and O2. Expect 251 acquisitions, 251 releases and 38 resizes. Check the exact stored representation, fixed and dynamic headers, copied dictionary, all twelve levels, multiple blocks, explicit and deferred Close, sticky errors, invalid levels and both forms of discarded writer. Verify the [792 streams](standard-library.md#reproduce-the-deflate-writer-comparison) with the pinned Go decoder. Run the [compiler checks](../compiler/gownc/tests/deflate.rs) and require all 22 invalid uses to fail across four actions.

## DEFLATE reader checks

[The fixture](../tests/pass/go-flate.gown) must print `ok` with 312 acquisitions and releases and zero resizes at O0 and O2. Exercise the 28 Go TestStreams cases, every incomplete prefix of a 22-byte stored stream, invalid type and length offsets, bad read counts and an error delivered with a byte. Change the preset dictionary before reading one byte at a time. Decode an LZW stream immediately after a raw DEFLATE stream from the same source. Require the [Go corpus](standard-library.md#reproduce-the-deflate-reader-comparison) and [compiler tests](../compiler/gownc/tests/flate.rs). Reject all 20 flate cases across four actions, including a dictionary that aliases the source and conflicts through deferred Close.

## LZW checks

Require `ok`, 122 acquisitions and releases and five resizes in [the native cases](../tests/pass/go-lzw.gown) at O0 and O2. Verify GIF and PDF vectors, the maximum 12-bit code after the dictionary fills, a truncated final code, invalid widths and literals, stalled input, data with a pending error, short writes, split output, repeated Close, deferred Close and an unread trailing byte. Run the [comparison](standard-library.md#reproduce-the-lzw-comparison) and [compiler tests](../compiler/gownc/tests/lzw.rs). Reject all 28 lzw cases across four actions. Include deferred endpoint conflicts, mutable and shared aliases, transfers, worker capture and private calls.

## Gob checks

Require `ok` and 159 acquisitions and releases with zero resizes at O0 and O2 for [the native cases](../tests/pass/go-gob.gown). Check the literal four-byte frame for integer seven, narrowing overflow, preserved values after failure, recovery after a wrong wire type, byte and text fields, short writes, fragmented reads and EOF distinctions. Verify that a large length without a body fails without allocating its claimed size. Run the [2,695-line comparison](standard-library.md#reproduce-the-gob-comparison) and [compiler tests](../compiler/gownc/tests/gob.rs). Reject all 32 gob cases across four actions, including endpoint aliases, borrowed replacements, hidden adapter calls, worker capture and owner checks outside the bundled decoder.

## JSON v2 checks

The [two-package cases](../tests/pass/go-json-v2.gown) require `ok`, 359 allocations and releases and 161 resizes at O0 and O2. Keep the legacy JSON encoding for HTML punctuation and byte slices. Require v2 to preserve punctuation, encode bytes as Base64 and reject duplicate keys even in ignored values. Check failure rollback, short writes, partial input, null, arrays, record lists and standalone booleans. Run [the comparison](standard-library.md#reproduce-the-json-v2-comparison) and [compiler tests](../compiler/gownc/tests/json_v2.rs). Reject all 25 jv2 cases across four actions, including conflicting loans and unsupported shapes.

## Template tree checks

Compare the [template tree driver](standard-library.md#reproduce-the-template-tree-comparison) against Go at O0 and O2. For the [native cases](../tests/pass/go-template-parse.gown), require `ok`, 238 acquisitions, 238 releases and 28 resizes in both builds. Retain independent copies across delimiter and source changes, preserve the previous root on failure and check the interpreter with escaped strings and base prefixes. The [compiler tests](../compiler/gownc/tests/template_parse.rs) cover aliases, shared parser symbols, profiles and 18 invalid programs. Require all four commands to reject them.

## Text scanner checks

For [the native cases](../tests/pass/go-text-scanner.gown), require `ok`, 168 acquisitions, 168 releases and three resizes at O0 and O2. Exercise failed reads with a complete prefix, malformed UTF-8, NUL, repeated EOF and live snapshots across a second Init. Run [the Go comparison](standard-library.md#reproduce-the-text-scanner-comparison) at both levels. The [compiler tests](../compiler/gownc/tests/text_scanner.rs) cover profiles, aliases and 20 invalid programs. Require all four actions to reject them before output.

## Tab writer checks

Compare [the same driver](standard-library.md#reproduce-the-tab-writer-comparison) with Go at both optimization levels. The first pass drops the writer without flushing and measures the bytes already delivered. A second pass calls Flush and observes the final bytes. This arrangement respects the exclusive loan in both passes.

The [native cases](../tests/pass/go-tabwriter.gown) check split UTF-8, forced flushes, deferred cleanup and failing or short writers. Expect 112 acquisitions, 112 releases and 50 resizes. The [compiler tests](../compiler/gownc/tests/tabwriter.rs) cover import aliases, profiles, io.Writer dispatch and 23 invalid programs. Require the four compiler actions to reject them. The dynamic pad byte test must trap before allocation at O0 and O2.

## JSON value and number checks

Run [the raw value cases](../tests/pass/go-jsontext-value.gown) and [canonicalization cases](../tests/pass/go-jsontext-canonical.gown) at O0 and O2. Require `ok`, with 440 acquisitions and releases and 172 resizes for raw values, and 935 acquisitions and releases and 289 resizes for canonical values. Verify the depth limit, escaped duplicate keys, UTF-16 ordering, nested objects, stable repeated formatting, rounding and unchanged input after failure. [Compare 66,130 value cases](standard-library.md#reproduce-the-json-value-comparison) and [66,849 numeric and canonical cases](standard-library.md#reproduce-the-canonical-json-comparison). Rerun the quoting comparison.

Require the 18 jvalue and 13 jcanon cases to fail on four actions. [Raw value tests](../compiler/gownc/tests/jsontext_value.rs) cover ownership, profiles and aliases. [Canonicalization tests](../compiler/gownc/tests/jsontext_canonical.rs) cover checked widths and float services. [The allocation tests](../tests/memory.py) use a width returned by a C function to verify a dynamic trap before the first allocation at both optimization levels.

## JSON string checks

The [quoting fixture](../tests/pass/go-jsontext-quote.gown) must print `ok` at O0 and O2 with 72 acquisitions and releases and 38 resizes. Verify embedded NUL, controls, non-ASCII characters, surrogate recovery, malformed UTF-8 and truncated escapes. [Compare 131,282 lines](standard-library.md#reproduce-the-json-string-comparison) and require the 18 jtext cases to fail on all four actions. The [compiler tests](../compiler/gownc/tests/jsontext_quote.rs) also cover aliases, profile limits, concurrent imports of the two JSON packages and retained views.

## Template escaping checks

Run the [two-package fixture](../tests/pass/go-template-escape.gown) at O0 and O2. Require `ok`, 291 acquisitions and releases and 18 resizes. The parsed `js` pipeline now constructs a temporary tree. Check [70,032 lines](standard-library.md#reproduce-the-template-escaping-comparison), the original text template suite, short and failed writes and the 19 tesc rejections across all four actions. [Compiler tests](../compiler/gownc/tests/template_escape.rs) check both import orders, profile limits, link symbols, alias diagnostics and private functions.

## Regular expression replacement checks

Require `ok` from [the fixture](../tests/pass/go-regexp-replace.gown) at O0 and O2 with 155 acquisitions and releases and 37 resizes. Exercise byte inputs with NUL and invalid UTF-8, bound method callbacks, failed reloads, duplicate names and empty matches. [Compare 16,272 lines](standard-library.md#reproduce-the-regular-expression-replacement-comparison) and rerun the capture comparison. The 24 rerep cases must fail on all four actions. [Compiler tests](../compiler/gownc/tests/regexp_replace.rs) cover borrowed byte arguments and callback lifetimes.

## Regular expression capture checks

Run [the fixture](../tests/pass/go-regexp-captures.gown) at O0 and O2 and require `ok`, 111 acquisitions and releases and 19 resizes. Check a missing capture, an empty capture, a repeated group, nullable priority, multibyte text, malformed bytes and independent nested copies. [Compare 13,000 lines](standard-library.md#reproduce-the-regular-expression-capture-comparison) and rerun the search and boolean comparisons. The 20 recap cases must fail across four actions. [Compiler checks](../compiler/gownc/tests/regexp_captures.rs) also exercise nested byte buffer fields, JSON adapters and returned collections.

## Regular expression search checks

The [search fixture](../tests/pass/go-regexp-find.gown) must print `ok` with 98 acquisitions and releases and 12 resizes at O0 and O2. Check multibyte offsets, longest selection, nullable loops, suppression of adjacent empty matches, word boundaries after previous matches, split limits and owned results after editing a byte slice. Compare [13,000 search lines](standard-library.md#reproduce-the-regular-expression-search-comparison) and rerun [boolean matching](standard-library.md#reproduce-the-pattern-matching-comparison). All 18 refind cases fail on four actions. [Compiler tests](../compiler/gownc/tests/regexp_find.rs) cover return lifetimes and exclusive access to Longest.

## Compiled pattern checks

The [pattern fixture](../tests/pass/go-regexp-match.gown) must print `ok` and balance 248 acquisitions and releases at O0 and O2 with no resizes. Check an expression that outlives a local string, input mutation after matching, invalid UTF-8, NUL, empty alternatives, quantifiers with empty cycles, and both sides of the program and stack limits. [Compare 65,813 lines](standard-library.md#reproduce-the-pattern-matching-comparison). All 20 rem programs must fail on four compiler actions. The [compiler tests](../compiler/gownc/tests/regexp_match.rs) distinguish errors in arguments and loans from malformed patterns that return an error during execution.

## Regular expression primitive checks

Run the [instruction fixture](../tests/pass/go-regexp.gown) at O0 and O2 and require `ok`, 17 acquisitions and releases and no resizes. Check a literal owner after its source changes, all metacharacters, ASCII boundaries, a non-ASCII fold cycle, singleton and paired ranges, and incomplete pairs. [Compare 121,495 lines](standard-library.md#reproduce-the-regular-expression-comparison) with Go. All 18 re cases must fail on the four compiler actions. [Check the diagnostic](../compiler/gownc/tests/regexp.rs) for the caller's spelling of a missing method.

## CSV batch checks

Run the [batch fixture](../tests/pass/go-csv-batch.gown) at O0 and O2 and require `ok`, 96 acquisitions and releases and 18 resizes. Check an empty remainder, a partial read followed by ReadAll, cleanup on width and quote failures, independent nested copies, a delimiter error and a failed flush. [Compare 24,576 results](standard-library.md#reproduce-the-csv-batch-comparison) with Go. The 20 csvb cases must fail on all four compiler actions. The [compiler tests](../compiler/gownc/tests/csv_batch.rs) also cover package aliases, profiles, JSON conversion and helper emission for a zero-valued record.

## CSV reader checks

Run [the fixture](../tests/pass/go-csv-reader.gown) at O0 and O2. Require `ok`, 78 acquisitions and releases and 20 resizes. Check comments, a quoted CRLF, a delimiter crossing a 4,096-byte boundary, retained rows, partial I/O, rejected UTF-8 and NUL, and the last field positions after EOF. [Compare 54,818 lines](standard-library.md#reproduce-the-csv-reader-comparison) with Go. The 22 csvr programs fail on four compiler actions. A negative or unrepresentable constant index fails with E104. The [desktop checks](../tests/desktop.py) trap at runtime for a dynamic negative index, the first index beyond the row and a large index that could overflow scaling.

## CSV writer checks

[The native fixture](../tests/pass/go-csv-writer.gown) expects `ok` with 35 acquisitions, 35 releases and no resizes at O0 and O2. Check delimiters and CRLF, empty records, Unicode whitespace, quoted newlines, a short write, a failing sink and the 4,097-byte direct path. Include a sink with one field. A CSV setting must never be indexed in that sink's layout. [Compare 12,800 lines](standard-library.md#reproduce-the-csv-writer-comparison) with Go. Require all 24 csvw failures to stop all four compiler actions and [check the flush before both file closes](../compiler/gownc/tests/csv_writer.rs).

## JSON formatting checks

Require `ok` from the [formatting fixture](../tests/pass/go-json-indent.gown) at O0 and O2, with 64 acquisitions and releases and 15 resizes. Verify unchanged output on errors, arbitrary binary input to HTMLEscape and round trips of a record with escaped text. [Compare 61,178 lines](standard-library.md#reproduce-the-json-formatting-comparison) against Go. Twelve jfmt programs must fail before producing output, including a destination borrowed as its own source. [Link checks](../compiler/gownc/tests/json_indent.rs) cover a lone JSON import, both orders of aliased direct dependencies and the visibility of private imports.

## JSON validation checks

Run the [validation fixture](../tests/pass/go-json-valid.gown) at O0 and O2. Require `ok`, 118 acquisitions and releases, and 41 resizes. Check 9,999, 10,000 and 10,001 levels, control bytes, arbitrary high bytes, surrogate escapes, large numbers and invalid delimiters. [Compare all 184,595 booleans](standard-library.md#reproduce-the-json-validation-comparison) with Go. Eight jvalid cases reject conflicting borrows, a move, the wrong mode, types, argument count and a private helper on all four compiler actions.

## XML element checks

Run the [element snapshot](../tests/pass/go-xml-tokens.gown) and [nested JSON](../tests/pass/go-record-slice.gown) programs at O0 and O2. Expect `ok` from both. The element test requires 35 acquisitions and releases without resizing. JSON requires 40 acquisitions and releases and 35 resizes. Reject missing required fields without disturbing the previous destination. Compare [29,643 lines](standard-library.md#reproduce-the-xml-element-comparison) with the pinned implementation.

The [compiler tests](../compiler/gownc/tests/xml_tokens.rs) cover a nested type referenced only by a slice, qualified names, a 32-level limit and repeated JSON branches. All eight `xtok-*` and seven `rslice-*` failures must agree on all four actions. Include a live field loan, moved parent, wrong element type, forward reference, custom cleanup, native layout and file owner.

## XML text checks

Check [both XML entry points](../tests/pass/go-xml-escape.gown) with empty input, all eight special characters, zero and other excluded code points, valid Unicode and malformed sequences. A writer fails on each of five consecutive calls, including empty writes. Require `ok`, 31 acquisitions, 31 releases and no resizes at O0 and O2. Compare [74,240 lines](standard-library.md#reproduce-the-xml-text-comparison) with the pinned implementation.

Run the [compiler checks](../compiler/gownc/tests/xml_escape.rs) for aliases, writer forwarding, alloc support, core rejection and import reservation. Run all eleven `xml-*` failures on four actions with no code output. A byte view from the destination cannot be passed back during an exclusive write to the same buffer. The input may be changed after the last use.

## ASCII85 stream checks

The [native tests](../tests/pass/go-ascii85-stream.gown) include 173 round trips, 2,048 spaces before a zero block, a corrupt final digit, a reader that never progresses, a short write, repeated close and a write after close. Both the [reader loan](../tests/fail/ascii85-reader-loan.gown) and [writer loan](../tests/fail/ascii85-writer-loan.gown) fail at line 12 with E201. Verify the fresh standalone installations, negative actions, interface calls, AddressSanitizer and the [Go block comparison](standard-library.md#reproduce-the-ascii85-stream-comparison).

## Entry and part cursor checks

The [entry program](../tests/pass/go-iter-entries.gown) covers map pairs, independent keys and values, views into temporary inputs, a successful empty part, early stop, string replacement and deletion, and chunk sizes up to the maximum integer. Check 29 balanced allocations and one resize. The [compiler tests](../compiler/gownc/tests/iter_entries.rs) verify final-use borrows, a single scanner step and invalid producer types. Run eight desktop rejections and the [order-independent comparison](standard-library.md#reproduce-the-entry-and-part-comparisons).

## NopCloser checks

[The native program](../tests/pass/go-nop-closer.gown) distinguishes Read, Close and WriteTo with counters. It exercises repeated closes, ongoing reads, an independent original close and direct copying through an optional WriteTo. The [compiler cases](../compiler/gownc/tests/nop_closer.rs) require a live exclusive loan, reject wrapper moves and private projections and check the legacy constructor without importing io. [The comparison](standard-library.md#reproduce-the-nopcloser-comparison) includes empty input, a read splitting UTF-8 bytes and the remaining byte count.

## OffsetWriter checks

[The offset writer fixture](../tests/pass/go-offset.gown) observes the absolute destination and relative position. Check partial writes, invalid counts, failed seeks, absolute overflow, nested adapters and WriterAt calls that preserve the sequential cursor. [Compiler tests](../compiler/gownc/tests/offset.rs) reject invalid owners, including a named result without a target. [The comparison](standard-library.md#reproduce-the-offset-writer-comparison) traces each target call before reporting the returned count and status.

## Discard writer checks

Use [the native cases](../tests/pass/go-discard.gown) to check binary data, counts, aliased imports, mixed writers, partial reads, exact EOF, errors returned with bytes and repeated empty reads. [The compiler checks](../compiler/gownc/tests/discard.rs) require distinct storage per use, ordinary loan checking for a bound sink and no access to a writable package global. The [comparison](standard-library.md#reproduce-the-discard-comparison) also records the buffer sizes passed to readers.

## Buffered split checks

[The native driver](../tests/pass/go-split-funcs.gown) exercises CRLF, empty lines, final CR, mixed whitespace, incomplete and invalid UTF-8 and raw byte ownership. [Compiler tests](../compiler/gownc/tests/split_funcs.rs) check imports in alloc, mixed source and token lifetimes and private helpers. [The comparison](standard-library.md#reproduce-the-buffered-split-comparison) prints all returned bytes, counts, advances and error presence. Calling ScanBytes or ScanRunes with an empty, unfinished block is outside the Go scanner callback contract. Gown returns zero advance safely.

## Scanner selection checks

[Run the four modes](../tests/pass/go-scanner-split.gown) with an aliased import, a terminal error arriving with data, invalid UTF-8, NUL, Unicode separators, impossible read counts and 101 consecutive empty reads. The reader must stop after the final byte. The same fixture now acquires and releases ten allocations without resizing. The [compiler checks](../compiler/gownc/tests/scanner_split.rs) distinguish fresh loop locals and exclusive branches from changes reachable after a scan. Run the [differential check](standard-library.md#reproduce-the-scanner-selection-comparison) and the two invalid text cases in the desktop harness.

## Scanner buffer checks

[The storage fixture](../tests/pass/go-scanner-buffer.gown) replaces an unused buffer, supplies capacity above the configured maximum, drains three tokens with one read carrying a terminal error, grows by doubling and compacts a Unicode word. Count 11 acquisitions and 11 releases without resizing at both levels. [Compile-time cases](../compiler/gownc/tests/scanner_buffer.rs) cover invalidation, moved storage, a borrowed slice, aliasing, wrong types, late changes and loop edges. The FirstLine file probe expects 14 and six attempts for the 13-byte LF and five-byte CRLF samples, including the EOF attempt. Each file closes once. Run the [comparison](standard-library.md#reproduce-the-scanner-buffer-comparison) to check both tokens and reader position.

## Buffered writer checks

[The writer fixture](../tests/pass/go-buffered-writer.gown) covers a typed writer loan, an interface, explicit and deferred flush, direct and partial writes, invalid counts, Unicode and a failed read. Expect 13 acquisitions, 13 releases and one resize. [The compiler checks](../compiler/gownc/tests/buffered_writer.rs) require the sink to remain borrowed through a deferred flush. The desktop suite builds [a file program](../tests/stdlib/buffered-file.gown) in a private directory and requires exactly `one` after an early return and `onetwo` after the ordinary return. Run the [comparison](standard-library.md#reproduce-the-buffered-writer-comparison) at both levels.

## Stream and file error checks

[The native fixture](../tests/pass/go-stream-errors.gown) exercises stalled reads through a scanner, two buffered destinations and Discard. It checks invalid counts, retries and cause matching through a wrapper. Six acquisitions and six releases are expected. The [compiler tests](../compiler/gownc/tests/stream_errors.rs) require a single definition across imports, equivalent aliases and file-status comparisons without host file calls in alloc. Run the [error comparison](standard-library.md#reproduce-the-stream-error-comparison).

## Buffered reader checks

[The reader fixture](../tests/pass/go-buffered-reader.gown) returns a three-byte rune one byte at a time and attaches a non-EOF error to the final byte. Check both scanner interfaces, invalid unreads, a direct read, byte restoration, negative counts, a stalled reader, an impossible read count and a nested Scanner. Expect nine acquisitions and nine releases. [Compiler cases](../compiler/gownc/tests/buffered_reader.rs) verify typed borrows, interface projection, rejection before code generation and use in alloc. Run the [comparison](standard-library.md#reproduce-the-buffered-reader-comparison) at both levels.

## Reader window checks

Run `cargo test -p gownc --test reader_windows` and the [native example](../tests/pass/go-reader-windows.gown). Verify the [Go comparison](standard-library.md#reproduce-the-reader-window-comparison) at both optimization levels. Include a CR at the last position in the buffer, a following LF, empty lines, a final unterminated line, binary delimiters and short lookahead. Exercise all twelve `bview-*` rejections through check, emit-llvm, build and run. A reader window must block the next mutation through either handle until the last use. A clone can survive it. Check that an owned return signature cannot forward the borrowed result tuple.

## Owned reader results and transfers

Run `cargo test -p gownc --test reader_owned` and the [native fixture](../tests/pass/go-reader-owned.gown). Check a split UTF-8 rune, multiple full windows, a delimiter followed by a deferred read error, empty EOF and explicit binary data. Validate that a partially accepted write leaves the suffix in the reader. Force zero and oversized counts, wrong method signatures and projected interfaces when extending these cases. Run the twelve `bowned-*` rejections on all four compiler actions. Compare the [byte and text trace](standard-library.md#reproduce-the-owned-reader-comparison) with Go.

## Text mapper checks

Run the [Go examples and extra mapper cases](../tests/pass/go-expand.gown) at O0 and O2. Require `ok` and 113 acquisitions, 113 releases and 56 resizes in each build. Use the [24,000-input comparison](standard-library.md#reproduce-the-expansion-comparison) and repeat the existing environment comparison to verify delegation to Getenv.

The [compiler tests](../compiler/gownc/tests/expand.rs) require local mapping in alloc, reject core, check formatted signatures and exercise a bound receiver in a compiler-assisted package. Check all 13 `expand-*` failures through check, emit-llvm, build and run. Rejected inputs must leave no code. Include a moved result, a live exclusive loan, an escaping input, a returned view, a detached callback and an external registration.

## Environment checks

Run `cargo test -p gownc --test environment`. Check the [portable example](../tests/pass/go-environment.gown) and the ten `env-*` rejection fixtures. The [desktop test](../tests/desktop.py) builds the [environment probe](../tests/stdlib/environment.gown) once and launches it with isolated child environments. Cover absent and empty values, Unicode names, expansion, an exact key slice, missing user directories, each host's selection rules, and both absolute and relative XDG paths on Linux. The child cases do not update the login environment.

## Embedded file checks

Test the [pattern matcher](../compiler/gownc/src/embed.rs) with `cargo test -p gownc --lib embed::`. Compare the file sets selected by `data`, `data/*` and `all:data`. Require one Unicode match, directory exclusions, correct lookup from a bare source filename and equivalent reads through explicit and discovered packages. Missing matches, empty directories, malformed classes, nested modules and excess text matches must fail all four compiler actions. Place `message.txt` containing exactly `hello` beside extracted manual snippets before compiling them.

The [directory program](../tests/pass/go-embed-dir.gown) checks root, zero FS, name order, file kinds, complete modes, independent metadata and the size of a UTF-8 file. Require `ok` at O0 and O2, 151 acquisitions and 151 releases with two resizes. The [compiler checks](../compiler/gownc/tests/directory_entries.rs) cover alloc without host files and reject core. The ten `edir-*` failures must agree across check, IR, build and run. A borrowed entry blocks slice growth and a consumed snapshot cannot be used again.

The [embedded handle program](../tests/pass/go-embed-open.gown) checks independent positions, offsets, short reads, end-of-file rules, directory batches, direct helpers and the zero FS. Compare [both native builds](standard-library.md#reproduce-the-embedded-handle-comparison). Each has 69 acquisitions and 69 releases with no resizes. Run the [borrowed interface tests](../compiler/gownc/tests/embedded_open.rs) and all twelve `eopen-*` diagnostics on four actions. The new manual example should print 4 and 111 on separate lines.

Run `cargo test -p gownc --test embedded` for loader isolation, static descriptors, text validation and diagnostics. The [example](../tests/pass/go-embedded.gown) compares independent reads against binary and Unicode inputs. The twelve `emb-*` cases check names, bounds, types and ownership through all four compiler actions. The [desktop suite](../tests/desktop.py) relocates an input after building, executes the standalone output, then checks missing input, binary text, nested modules, symbolic links on Unix, explicit mappings and package discovery. Failed builds must leave no executable.

## File metadata checks

Compare the [embedded and custom providers](../tests/pass/go-fs-stat.gown). Stat and Lstat must agree with an opened handle on the root, nested directories and regular files. Check ErrNotExist on malformed or missing paths and ErrInvalid when reading a link in an embedded tree. A custom provider returns a link, a different target and permission errors. Change the original path and target after the call to check independent ownership. Expect 169 acquisitions, 169 releases and zero resizes at O0 and O2. Compare the [4,368 path cases](standard-library.md#reproduce-the-file-metadata-comparison).

The [metadata volume check](../tests/memory.py) embeds `payload.bin` at sizes 0 and 65,537. The returned size must match the payload. At both optimization levels require one 12-byte allocation for the name and terminator, one release and no resize in either build.

[Compiler tests](../compiler/gownc/tests/fs_stat.rs) cover borrowed interfaces and profile selection. Check all twelve failures under check, emit-llvm, build and run. Reject a shared access during an exclusive loan, a write during a shared loan, moved operands and results, invalid types, missing methods, wrong signatures, private access and incorrect counts. Do not emit IR or a binary.

## Directory walk checks

Compare [the Go and Gown event sequences](standard-library.md#reproduce-the-directory-walk-comparison). The [walk fixture](../tests/pass/go-fs-walk.gown) checks root errors, file and directory skips, early termination, ordinary errors with identical text, partial reads, invalid names, a child link, a bound receiver, a text slice and two temporary paths. Expect `ok` with 145 acquisitions, 145 releases and five resizes at O0 and O2. Run the [visitor tests](../compiler/gownc/tests/fs_walk.rs) and all fifteen `walk-*` cases. Require agreement on the source position and diagnostic in check, emit-llvm, build and run with no IR or executable on failure.

The [depth test](../tests/stdlib/fs-walk-depth.gown) doubles the descent from one to 128 levels and injects a partial read with a permission error. Continue, skip the directory, stop the walk or propagate the error. Each mode checks the number of visits including the second callback. The memory harness requires `ok`, 13,922 acquisitions, 13,922 releases and 1,020 resizes at both optimization levels.

## Directory pattern checks

[The glob program](../tests/pass/go-fs-glob.gown) checks literal files and directories, escaped names, classes, nested results in order, nonexistent paths, unreadable directories with partial entries, invalid children and the zero FS. Check both sides of the 10,000-separator limit. The first comparison found 414 missing errors for directory patterns with an escaped slash or a slash inside a class and an invalid prefix. Validate the pattern before rejecting the prefix. Compare [both matchers and Glob](standard-library.md#reproduce-the-pattern-comparisons) to the pinned Go sources at O0 and O2.

Require `ok` with 494 acquisitions, 494 releases and 22 resizes in the native glob fixture at both levels. [Rust tests](../compiler/gownc/tests/fs_glob.rs) check profiles, aliases, argument borrows and result ownership. Require ten rejected examples to fail check, emit-llvm, build and run without IR or an executable. Include a moved provider, moved pattern, moved result, mutation during a loan, a wrong provider method, argument and result counts, type mismatches and the private helper.

## Stream interface checks

[The writer fixture](../tests/pass/go-io-writers.gown) projects ReadSeekCloser to ReadSeeker, dispatches through ByteWriter and StringWriter and distinguishes direct text from byte writes. [The compiler tests](../compiler/gownc/tests/io_writers.rs) require the dynamic byte guard before indirect dispatch. They reject out-of-range constants, missing methods, incompatible receivers, shared writers and moved text. A concrete writer with a consuming WriteString still uses Write. The [comparison](standard-library.md#reproduce-the-stream-writer-comparison) cycles through all byte values.

## Local path checks

[The host driver](../tests/pass/go-local-path.gown) selects Unix or Windows cases by `filepath.Separator`. Check parent traversal, reserved device names, non-ASCII components, invalid path syntax, a borrowed suffix and independent ownership of the localized result. Gown rejects invalid UTF-8 and NUL before these functions receive a string. [The compiler checks](../compiler/gownc/tests/local_path.rs) verify the profiles, private calls, host symbol selection and the absence of file opens. Use [the comparison](standard-library.md#reproduce-the-local-path-comparison) on the same host for both tools. A cross-compiled object only checks the Windows binding. Count Windows execution through the hosted job.

## File system path and mode checks

[The native driver](../tests/pass/go-fs.gown) covers all 23 upstream path cases plus Unicode, dot-prefixed names and a borrowed suffix. It checks the zero mode, special flags, directory permissions and every flag at once. [Compiler tests](../compiler/gownc/tests/fs.rs) cover the import alias, profile selection, width and lifetime errors, and caller-facing method names. [The Go comparison](standard-library.md#reproduce-the-file-mode-comparison) exercises all combinations of the high flags. These cases perform no host file operations.

## Default logger checks

Run [go-default-log](../tests/pass/go-default-log.gown) both through the CLI and as a native program. Compare stdout and stderr separately, including the final blank line. Check initial flags, Unicode prefixes, retained copies, mixed arguments, spreads, embedded newlines and rejected source options. The [compiler tests](../compiler/gownc/tests/default_log.rs) check six invalid programs, prefix storage and conditional C symbol reservations. The [Go comparison](standard-library.md#reproduce-the-default-logger-comparison) exercises both streams at two optimization levels.

## Logger checks

Run `cargo test -p gownc --test logger --test format_output`, [the logger fixture](../tests/pass/go-logger.gown) and the [comparison](standard-library.md#reproduce-the-logger-comparison). Test all 11 `logger-` rejections before output. Verify one write per complete message, UTC microseconds, prefix replacement, error propagation, release after early return, discarded construction and access to the writer after the last use. At each optimization level the allocator should record 61 acquisitions and releases plus 44 resizes. Verify the package is listed, reserved and excluded from core and alloc.

## Numeric FlagSet checks

Run `cargo test -p gownc --test flag_numeric`, [the native case](../tests/pass/go-flag-numbers.gown) and the [comparison](standard-library.md#reproduce-the-flagset-comparison). Keep declarations across Init, verify snapshots and typed reads, reject incompatible numeric values, and leave failed updates uncommitted. Verify 156 paired allocations and 21 resizes at both optimization levels. All seven `flag-num-` fixtures must fail before output on all four commands. Verify alloc builds exclude the host decimal functions and Float64.

## Output destination checks

Run `cargo test -p gownc --test format_output --test formatting`. Check [writer, buffer and console output](../tests/pass/go-fmt-output.gown) at both optimization levels. Expect one writer call, left-to-right argument evaluation, preservation of the borrowed string and exact partial write reporting. The external allocator must pair 29 acquisitions and record 24 resizes. Check all nine `fmt-out-` failures on the four commands. Repeat [the Go comparison](standard-library.md#reproduce-the-output-comparison).

## Numeric append and quote checks

Run `cargo test -p gownc --test strconv_append`. Check [number appends](../tests/pass/go-append-numbers.gown) and [quoting](../tests/pass/go-quotes.gown) on both optimization levels and through the installed driver. The external allocator should record 681 paired acquisitions and 301 resizes for the first, 84 pairs and 48 resizes for the second. Verify that the 13 `append-number-` and `quote-` programs fail through all four commands. Exercise invalid UTF-8 and NUL after unescaping, an independently retained prefix and tail, an invalid code point, spare capacity and negative rounding. Repeat the [Go checks](standard-library.md#reproduce-the-numeric-append-comparison).

## Error inspection checks

Run `cargo test -p gownc --test error_inspection`, the [native case](../tests/pass/go-error-inspection.gown) and the [four-codec comparison](standard-library.md#reproduce-the-error-inspection-comparison). Exercise a loop with hits on either side of a miss, nil input, an empty prefix, a copied status, a lookalike string and a JSON field path. Count one evaluation of the argument and 11 paired allocations at each level. The nine `unwrap-` cases must reject invalid calls before output. The standalone library test checks that Unwrap links without a constructor.

## Pull cursor checks

The [pull fixture](../tests/pass/go-iter-pull.gown) interleaves cursors, forms a subview once, calls stop repeatedly, reads past the end, defers stop in a loop and reuses each source after its last read. Expect three acquisitions and releases, all for input slices. The [compiler checks](../compiler/gownc/tests/iter_pull.rs) verify scope, direct calls and the absence of an eager clone or suspended worker. Run all 12 desktop rejections across the four CLI actions and [compare the sequence transcripts](standard-library.md#reproduce-the-slice-pull-comparison).

## Special case and first nonzero checks

The [case program](../tests/pass/go-special-case.gown) checks the Turkish alphabet, the four I variants, title case digraphs, invalid bytes, aliases and the ordinary fallback. The [Or program](../tests/pass/go-cmp-or.gown) covers typed empty calls, a moved string slice and three effectful arguments. Expect 24 and 10 balanced allocations respectively. The [special case](../compiler/gownc/tests/special_case.rs) and [Or tests](../compiler/gownc/tests/cmp_or.rs) verify scalar operation without the allocator. Run the 14 bad programs on all four actions and [both Go probes](standard-library.md#reproduce-the-special-case-and-comparison-checks).

## Builder and replacer checks

The [native program](../tests/pass/go-builder.gown) writes a split UTF-8 rune, moves a live builder and keeps two snapshots through Reset. It exercises pair priority, empty keys, prefix overlap, reuse, Unicode, short writes, invalid counts and partial errors. Both builds should balance 144 allocations without resizing. The [compiler tests](../compiler/gownc/tests/string_builder.rs) import through an alias and an indirect dependency and verify that local record methods do not inherit the bundled checks. Run the 12 desktop rejections on four actions and the [Go comparison](standard-library.md#reproduce-the-builder-and-replacer-comparison).

## String and byte cut checks

The [cut program](../tests/pass/go-cuts.gown) edits its byte input before checking the owned pieces. It checks empty, absent, overlapping and Unicode separators, invalid UTF-8 runs interrupted by a real U+FFFD, predicate matches and zero-width replacement. Expect 68 acquisitions and releases at each optimization level. The [compiler cases](../compiler/gownc/tests/cuts.rs) cover bounds on both sides of a cut, dynamic indexing, overflow without a numeric count argument, moves and conflicting borrows. Run the nine desktop rejections through all four actions and the [Go comparison](standard-library.md#reproduce-the-string-and-byte-cut-comparison).

## String and byte sequence checks

The [native fixture](../tests/pass/go-part-sequences.gown) records the two predicate arguments before a break, 97 and 44. It also checks a returned first byte from temporary inputs, a final empty split, Unicode space, invalid UTF-8, clipped capacities and source independence after collection. Both native builds should report 76 acquisitions and releases with 19 resizes. [Compiler tests](../compiler/gownc/tests/part_sequences.rs) check that input and separator expressions execute once, the plain loop avoids eager splitting, and a borrowed part cannot escape its temporary input. Nine desktop rejection cases cover source and separator conflicts, invalid arguments and moves. Run the [comparison with Go](standard-library.md#reproduce-the-string-and-byte-iteration-comparison) after changes to these paths.

## Sequence consumer checks

The [native test](../tests/pass/go-slice-consumers.gown) checks all five consumers, alias imports, independent dynamic text keys after deletion, string values, stable ties, byte subranges and preserved spare capacity. The external allocator reports 36 acquisitions, 36 releases and five resizes at both optimization levels. [Compiler tests](../compiler/gownc/tests/sequence_consumers.rs) also cover forwarded comparators, a returned input view evaluated once, result bounds and rejection before LLVM emission. The [Go probe](standard-library.md#reproduce-the-sequence-consumer-comparison) checks output at two optimization levels.

## Map and slice iteration checks

The [native example](../tests/pass/go-map-iterations.gown) filters integer and string maps, copies dynamic keys and checks independent storage, projected values, nested elements, reverse indices, early exit, empty sources, oversized steps and clipped chunks. Expect 166 acquisitions, 166 releases and 21 resizes at each optimization level with the external allocator. Test a zero size from an external function before entering the loop.

The [compiler tests](../compiler/gownc/tests/iterations.rs) require the same diagnostics with and without LLVM generation for wrong signatures, type or arity errors, conflicting loans, moved owners and invalid sizes. The desktop suite checks eleven rejection programs with all four CLI actions. Use the [independent Go comparison](standard-library.md#reproduce-the-iteration-comparison) to avoid relying on map traversal order.

## Slice edit checks

The [native fixture](../tests/pass/go-slice-edits.gown) covers editing with and without room to grow, empty inputs, adjacent comparisons, reuse after Clip and both forms of variadic numeric slice calls. [Compiler tests](../compiler/gownc/tests/slice_edits.rs) check result sizes, transfers, invalid indices, invalid counts, private operations and variadic formatting. The ten rejection fixtures must give the same diagnostic from check, emit-llvm, build and run without creating IR or a binary.

The [external allocator](../tests/memory.py) counts 37 acquisitions, 37 releases and no resizes at both optimization levels. Dynamic negative or reversed ranges, endpoints beyond length, negative growth and repetition, and product overflow must trap before allocating a result. Run the [Go comparison](standard-library.md#reproduce-the-slice-edit-comparison) to compare output independently.

## List and ring checks

The [native fixture](../tests/pass/go-list-ring.gown) checks traversal, slot reuse, foreign and invalid marks, movement, growth, transfer and reinitialization. It also tests empty and one-element rings, both movement directions and every split up to the length for sizes 1 through 32. Require the same output at both optimization levels and under AddressSanitizer. The [compiler cases](../compiler/gownc/tests/containers.rs) require E201 on self-extension, E203 on mutation through a shared argument and E204 on use of a transferred list or ring. Compare [the sequence of values with Go](standard-library.md#reproduce-the-list-and-ring-comparison) when changing traversal or storage.

## Sorting and heap checks

The [collection cases](../tests/pass/go-heap.gown) exercise all five heap operations, stable tie order, ordinary sorting, and string ownership and lower bounds. Require identical output at both optimization levels and run the same program under AddressSanitizer. The [compiler cases](../compiler/gownc/tests/sort_heap.rs) check package aliases, negative heap indices, reading during a mutation, modifying a shared heap and retaining an element across a string sort. See the [Go comparison](standard-library.md#reproduce-the-sorting-and-heap-comparison) for a larger run.

## Seeded map hashing

Exercise the [map hash cases](../tests/pass/go-maphash.gown) in desktop, installation and sanitizer checks. Cover 29 lengths, nine input widths, byte and string writes, a UTF-8 character crossing a block boundary, moved prefixes and independent clones. The [compiler cases](../compiler/gownc/tests/maphash.rs) require E105 at the uninitialized seed, E203 for a write through a shared hash and E204 for a use after a move. Check that a later valid assignment before first use succeeds. Verify E302 for a profile without host entropy and reject access to the private provider. Reproduce the [integer comparison](standard-library.md#reproduce-the-map-hash-comparison) when updating the algorithm.

## Streaming checksum checks

The [native comparison](../tests/pass/go-checksums.gown) covers empty input, a sum with a destination prefix, two consecutive writes, reset, sizes and the Adler-32 reduction interval. The same ten constructors ran under Go 1.27.5 and Gown. To replay with Go, remove the borrow markers on the hash parameters and arguments and replace the output calls with fmt.Println. Both runs must print only one line containing ok. Each standalone archive runs the Gown fixture. [Reusing a moved prefix](../tests/fail/hash-moved.gown) must fail with E204 on line 9. [Resetting a shared digest](../tests/fail/hash-shared.gown) must fail with E201 on line 8. Check all four compiler actions and require no generated program.

Use the pinned Go build to regenerate the ten saved states with `go run tests/stdlib/hashstate/main.go`. Compare the lines in order with the expected arguments in [go-encoding.gown](../tests/pass/go-encoding.gown). The test checks append prefixes, round trips, invalid identifiers and sizes, incompatible CRC polynomials, mismatched FNV variants, a resumed write and the three text interfaces. A [read-only unmarshaler](../tests/fail/encoding-shared.gown) must fail on line 6 with E203.

## Go 1.0.1 Base64

The [native fixture](../tests/pass/go-base64.gown) follows the [Go 1.27.5 cases](https://github.com/golang/go/blob/go1.27.5/src/encoding/base64/base64_test.go) for both alphabets with and without padding, all input lengths from 0 to 256 for raw URL round trips, append operations, a one-byte padded destination, errors wrapped with `%w`, a literal with the same message and a target from a different codec. Check the printed offsets 0 and 3 followed by `ok`. The [compiler tests](../compiler/gownc/tests/base64.rs) cover static sizes, aliasing, canonical names, private constructors and both validation paths. The [short destination](../tests/fail/base64-short.gown) fails with `E104` on line 8. Its length is two and four valid digits require three bytes. Invalid or unknown digits can terminate decoding before writing. Keep their dynamic checks. The ASCII85 tests additionally check both original corruption offsets and a final singleton.

## Go 1.0.1 hexadecimal conversion

[Native tests](../tests/pass/go-hex.gown) cover buffer, append and string operations from [hex_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/hex/hex_test.go) and the 40-byte dump layout. Round-trip all 256 byte values and check mixed case, retained prefixes before odd and invalid suffixes, NUL, Latin-1, distinct causes and wrapping. Compare the owned `Error()` result and direct output for each invalid byte. Require E104 at line 8 for [a short destination](../tests/fail/hex-short.gown). [Compiler tests](../compiler/gownc/tests/hex.rs) distinguish known completed pairs from odd, invalid and unknown input. Check aliases, hidden constructors and conflicting or moved buffers.

[Stream conversion tests](../tests/pass/go-hex-stream.gown) exercise the Go 1.27.5 encoder and decoder through io.CopyBuffer and io.ReadAll. Check inputs up to 4,097 bytes, partial reads, EOF attached to data, typed invalid bytes, short writes and retained writer errors. The [differential test](standard-library.md#reproduce-the-hexadecimal-stream-comparison) compares the returned count and error timing with Go. Test the [reader](../tests/fail/hex-reader-loan.gown) and [writer](../tests/fail/hex-writer-loan.gown) while their adapters are still live. Both require E201 on line 12. Moves out of the declaring scope and deferred access also fail.

[Streaming tests](../tests/pass/go-dumper.gown) use all 39 chunk sizes from the pinned `TestDumper` and compare each byte to its fixed three-row text. Exercise short writes, header, cell, row and padding errors, repeated close, a late write and an empty stream. Check [a conflicting mutation](../tests/fail/dumper-loan.gown) reports `E201` on line 11 with no output. Access to the writer after the last dumper use must succeed.

[Buffer write tests](../tests/pass/go-buffer-write.gown) adapt [basic operations and large writes](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/buffer_test.go). Exercise both sides of `io.Writer` through the 39 hex dump chunk sizes. Check growth, reset, truncation, byte counts for Unicode text and binary input. Verify [an oversized truncation](../tests/fail/buffer-truncate.gown) fails with `E104` on line 9 and test negative and oversized dynamic lengths and byte overflow on the three hosts. The [allocation checks](../tests/memory.py) expect one initial allocation for a six-byte write with no resize. The same 64-byte reservation covers the short writes in [trim](../examples/trim-bytes.gown), [range](../examples/range.gown) and [view](../examples/views.gown) examples. Only the separate integer append in the range example resizes its allocation. Keep the acquisition and release counts unchanged.

[Buffer reads](../tests/pass/go-buffer-read.gown) reproduce all 147 cases in `TestNext` from the same Go source, varying offset, size and requested count. Check zero-length reads, EOF, unread after failed or repeated reads, growth with a consumed prefix, partial truncation and `io.Copy`. [A live prefix](../tests/fail/buffer-next-loan.gown) must block a write with `E201` on line 8. Check [static lengths, moves and reborrows](../compiler/gownc/tests/views.rs) and trap negative dynamic counts before returning a view.

[Buffer text tests](../tests/pass/go-buffer-text.gown) adapt 1,000 `TestRuneIO` values and the seven `TestReadBytes` inputs. Check repeated rune reads, malformed encodings, a four-byte scalar, delimiter inclusion, partial EOF, independent output and failed text conversion. [Truncating a two-byte character](../tests/fail/buffer-text.gown) and calling `String` must fail with `E105` at line 8. Check dynamic UTF-8 failures and delimiter overflow on each host.

[Buffer transfer checks](../tests/pass/go-buffer-transfer.gown) adapt the nine source sizes and five repetitions of `TestReadFrom` and `TestWriteTo`. Verify overlapping compaction, minimum input space, partial progress, zero progress, invalid counts, one-call output, post-error remainders and common I/O error identity through different imports. Reject [self-copy](../tests/fail/buffer-self-copy.gown) with `E201` on line 7. Check both endpoint permissions before generating IR.

[Length and capacity tests](../tests/pass/go-length-temp.gown) check exactly two calls, both owned and borrowed string results, a literal and a direct allocation. [External allocation counters](../tests/memory.py) expect nine acquisitions and nine releases at both optimization levels. Reject [string capacity](../tests/fail/length-temp-cap.gown) at line 7 with `E102`. Keep moved inputs, live views and out-of-range indexing visible to [bounds analysis](../compiler/gownc/tests/views.rs).

[The reader fixture](../tests/pass/go-readers.gown) adapts nine seek/read and six positional cases each from [bytes](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/reader_test.go) and [strings](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/reader_test.go). Check invalid whence, zero-length requests at EOF, independent cursors, partial characters and copying through `io.Reader`. Reject [source mutation](../tests/fail/reader-source.gown) at line 8 with `E201`. [Compiler tests](../compiler/gownc/tests/readers.rs) retain the loan through interfaces, views, exclusive references and scanners.

## File and collection demonstration

Run [the binary copy program](../tests/data/streams/roundtrip.gown) through [the desktop stream suite](../tests/streams.py) at O0 and O2. `filepath.Join` builds the native path and `ToSlash` checks its portable form. The program reads a four-byte header, collects the remainder with `io.ReadAll` and moves both buffers into an owner slice. A borrowed view feeds a writer. Compare all 4,356 bytes, including NUL, 255 and newline, against the original. Repeat with only the header, verifying truncation of a longer destination.

[The stream probe](../tests/data/streams/roundtrip.c) injects a host permission error on open. It requires zero successful opens in that case, one for an incomplete header or an expired application deadline, and two for a successful copy. Require matching closes and balanced logical allocations. Each failure must leave a preexisting destination untouched. The application checks time before reading the body. The [socket tests](../tests/data/net/deadlines.gown) cover interruption of a pending network operation separately.

## Whole-stream reads and exact lengths

[The stream program](../tests/pass/go-io.gown) checks EOF with data, a non-EOF error with one byte, an impossible count after a valid prefix and 100 empty reads. Read a 4,097-byte pattern through multiple chunks and mutate the output independently of its input. Exercise an exact final byte with a reader error through both `CopyN` paths and `ReadFull`. A short transfer keeps its cause. [A live buffer view](../tests/fail/io-read-all.gown) prevents `ReadAll` at line 8 with E201 before IR or a binary exists.

## Go 1.0.1 stream operations

Run [read and copy cases](../tests/pass/go-io.gown) for buffer and string input, zero requests, exact and premature EOF, separate and combined final reads, stalled readers, invalid counts, UTF-8 writes, writer errors and the last byte of a 32 KiB chunk. Require `ok` and a preserved suffix on a short `WriteTo`. [Check lowering](../compiler/gownc/tests/io_streams.rs) for general and specialized calls, including an import alias. Reject [a read into a shared argument](../tests/fail/io-read-dst.gown) at line 7 with `E203` and an overlapping buffer with `E201` before IR or executable output.

Check [limited and mirrored reads](../tests/pass/go-io-readers.gown) against `TestTeeReader` and `TestCopyNEOF`. Cover the final byte with EOF, a negative limit, an exhausted quota, early input exhaustion, invalid writer counts and nested readers. Reject [mutation of the tee writer](../tests/fail/tee-writer.gown) on line 9 with `E201`. The [compiler cases](../compiler/gownc/tests/io_streams.rs) also exercise a scanner, an interface parameter, the shared source behind a cursor, worker capture and early reuse of either endpoint.

[Section tests](../tests/pass/go-section.gown) exercise both string and byte input, nested reads, all three seek origins, overflow, short sources, zero-length sections and a clipped positional read with no extra EOF. Project `ReadSeeker` into `Seeker` and `Reader`. [Compiler cases](../compiler/gownc/tests/io_streams.rs) check the remaining combinations, incomplete method sets and wrong permissions. Reject [a write behind two sections](../tests/fail/section-source.gown) at line 9 with `E201`.

[Multiple streams](../tests/pass/go-multi.gown) exercise three upstream read schedules, empty lists, data with EOF, invalid counts and early writer failure. Check output order, repeated writes and nested output lists. Reject [a write behind the second cursor](../tests/fail/multi-source.gown) at line 9 with `E201`. Include direct and nested aliases in [compiler tests](../compiler/gownc/tests/io_streams.rs).

## Current MultiReader EOF behavior

The [go1.27.5 cases](go-reuse.md#multireader-in-go1275) run in the three-host desktop suite, smoke tests and sanitizer suite. The expected output of [go-multi.gown](../tests/pass/go-multi.gown) is `ok`. Each check uses a bounded number of reads.

| Input | Expected result and next operation |
|---|---|
| Readers A and B each return one byte and EOF on every read | Receive `a` with nil, `b` with EOF, then two empty EOFs. Each reader is called once. |
| Empty reader followed by one final byte inside a nested reader | Return one byte and EOF on the first call. A later read returns zero and EOF. |
| Empty read with nil or a non-EOF error | Return the count and exact cause. Retry this input before the next reader. |
| EOF wrapped with `fmt.Errorf` | Preserve the wrapper and cause. Retry the input. |
| Negative or oversized read, including oversized data with EOF | Return zero and a count error. Do not skip the failing input. |
| Short or failing writer in the middle | Verify the first writer, return the first failure and leave the last writer untouched. |

Check the second input's [exclusive access](memory-model.md#reader-lifetimes) even when the previous input has reached EOF. The invalid program fails in all four CLI modes before code generation.

## Go 1.0.1 ASCII85

The [native fixture](../tests/pass/go-ascii85.gown) compares both upstream pairs, a wrapped 269-byte input, the two corruption examples, short groups, repeated zero blocks, high bytes, output limits and flush counts. Each host requires a single `ok` line. Ubuntu and macOS also check the IR calls, both optimization levels and sanitizer output. The [compiler cases](../compiler/gownc/tests/ascii85.rs) verify the scratch bound on literal and sparse slices, dynamic writes, aliasing and moves. The [short destination](../tests/fail/ascii85-short.gown) has nine writable bytes and capacity ten. Its first four bytes of input cannot compress. Require `E104` on line 8 before LLVM or executable output.

## Go 1.0.1 HTML and query escaping

[Run the upstream fixture](../tests/pass/go-escape.gown) on all three desktop jobs. Expect only `ok`. Check all five query escape vectors and eleven decode vectors from the tag. Test round trips, both hex cases, truncated escapes, literal plus, a UTF-8 subslice, invalid text, NUL and the five HTML replacements. Check that the returned string survives replacement of the input. Run both the CLI and the independent executable. Reject [a moved argument](../tests/fail/escape-input-moved.gown) at line 8 with E204. [Package tests](../compiler/gownc/tests/packages.rs) verify alias lookup and ensure that private helpers cannot turn arbitrary bytes into text.

## Go 1.0.1 nested workers

The original [closure](../examples/closure.gown) still requires five allocations and five releases. Its outermost deferred close needs no queue packet. The [nested worker](../tests/pass/nested-capture.gown) prints 42 on a pool with one or three workers. In the [native memory probe](../tests/memory.py), expect two workers, one channel, two argument packets and one byte buffer. Count four allocations and four releases at O0 and O2. Trace the one-byte allocation separately, disallow resizing and join both workers before checking the final totals. The [compiler tests](../compiler/gownc/tests/closures.rs) cover local shadowing, a transfer inside the parent, an ordinary callback launching a direct child and the block nesting limit. Reject [a moved buffer](../tests/fail/nested-capture-owner.gown) and [an escaping borrow](../tests/fail/nested-capture-borrow.gown) through the CLI with no generated output.

## Go 1.0.1 field names

[Compiler cases](../compiler/gownc/tests/json_records.rs) exercise Unicode range endpoints, a hole in a strided range, letters added after Unicode 6.0, non-decimal numerals, reserved characters and duplicate tags. Check the tag's first byte on line 2 at column 23 and the same diagnostic from both compiler entry points. In [structured tests](../tests/structured.py), build the [tagged record](../tests/data/json/tagkeys.gown) at O0 and O2. Decode literal and escaped names, compare encoded bytes and require the complete typed path and original value for missing or invalid fields.

## Desktop acceptance

The desktop job allows 90 minutes for the complete suite. On [run 303](https://github.com/tsmvision/gown/actions/runs/53256799517/job/164926457667), Ubuntu passed 302 native cases, 1,359 diagnostics and 260 sanitizer cases. The 60-minute job ended during fuzzing. On [run 287](https://github.com/tsmvision/gown/actions/runs/53231766354/job/164846268977), macOS passed 285 native cases, 956 diagnostics and 243 sanitizer cases. Fuzzing started with less than one minute left in the 45-minute window. The runner cancelled the job during fuzzing. The extra time applies to the whole job only. Keep every verification step and each per-case timeout. A cancelled job remains unverified until its retry succeeds.

The [scheduler checks](scheduler.md#acceptance) replay 15 programs with one and three workers. Use [a waiting foreign function](../tests/scheduler/blocking.gown) to test independent task progress at O0 and O2. Run the [Go relay](scheduler.md#upstream-channel-chain) with 10,000 links on two workers. Measure the [common workload](../tests/scheduler/load.gown) in both modes at 64 tasks. The 10,000-task pooled run requires 10,000 registered waits, three process threads including main, each ID exactly once and zero remaining task records after reclamation. Keep raw times, peak resident bytes and process thread counts in the hosted log.

The [early handoff](../tests/scheduler/early.gown) pauses the receiving worker after registration and before its first stack switch. The main caller sends the owner and resumes it. Use the [external allocator probe](../tests/task_memory.c) to require four releases for two channels, one packet and one buffer. The same harness checks controlled cancellation, a round trip and a canceled group with a single ordinary worker at O0 and O2. The [nested group](../tests/scheduler/nested.gown) must let a child run and wait for its timer on the same worker.

For [reused Go cases](go-reuse.md), record the tag, commit, source path, modifications and expected behavior. Count only code actually executed by Gown as a Gown result. Check shared behavior against the upstream case. Check intentional differences against Gown's ownership, ABI and safety rules. Keep [feature coverage](go-language-plan.md#measuring-100-percent) separate from desktop acceptance and the completed 1.0.0 milestones.

Compare each [work item](go-implementation-plan.md) with the [pinned source and official notes](go-language-plan.md#release-workflow). Reuse the upstream implementation and tests where their assumptions hold. Record Gown-specific borrowing, cleanup and native behavior. Replay earlier Gown consumers and distinguish a documented migration from an unintended regression.

Compare the release name, CLI version field, archive metadata and branch suffix with the [exact Go tag](go-language-plan.md#version-policy). Reject any changed prefix or added, missing or altered version component. Record the final commit and links to the GitHub Actions jobs for each release. Require both `desktop` and [`install`](#clean-installation) on Windows, Linux (Ubuntu) and macOS, then [`qualify`](#distribution-checks) on Ubuntu for all three archives. A pending or failed job keeps this version open. After a fix, verify the new commit on all three hosts before [integration and tagging](../CONTRIBUTING.md#release-branches).

[GitHub Actions](https://github.com/tsmvision/gown/actions/workflows/desktop.yml) is the default test environment. Each push to `release/**` and each manual run executes the [workflow](../.github/workflows/desktop.yml) on Windows Server 2025, Ubuntu 24.04 and macOS 26. A push to `main` checks for an earlier successful release run in the same repository at the exact SHA and release ID in [VERSION](../VERSION). The [lookup](../scripts/verified_release.py) reads [workflow runs](https://docs.github.com/en/rest/actions/workflow-runs) and [jobs](https://docs.github.com/en/rest/actions/workflow-jobs) with read-only access. Require the native steps on every host, source verification on Ubuntu and the full regression step on both Unix hosts. Reuse that release run via its summary link. An incomplete match or unavailable API triggers the full matrix. [Decision tests](../tests/ci_reuse.py) cover stale commits, skipped checks and unrelated branches. Select the run for the commit under review. All three jobs must pass for that revision. A queued job is still pending. Reuse successful results for the same SHA. Verify the final [release branch](../CONTRIBUTING.md#release-branches) tip before integration. A fast-forward preserves that commit. If the resulting SHA changes, run the matrix on that revision before tagging. Save the run URL and tag for the tested SHA. After [branch cleanup](../CONTRIBUTING.md#release-branches), confirm that the tag still resolves to this commit and neither release branch remains.

[Check the driver](../tests/installed.py) before and after packaging. Close a pipe's reader before launching `gown list std`, `gown help` and `gown version`. Expect empty standard error and status 141 on Unix or 1 on Windows. Also test the first failed write, a failed flush and preservation of the original exit status on success.

The [shared desktop suite](../tests/desktop.py) builds from the repository root with each runner's Rust and Clang toolchains and Cargo in offline mode. Ubuntu and macOS then use Python 3.12 and a separate Rust 1.68.0 build in `target/verify` to keep rustfmt and Clippy consistent. They run `make verify`, `make sanitize` and `make fuzz`. Windows runs the shared suite with MSVC. See the [development guide](../CONTRIBUTING.md#hosted-verification) for reproduction instructions.

| System | Command | Default program path |
|---|---|---|
| Windows with MSVC | `python tests/desktop.py` | `build/<stem>.exe` |
| Linux | `python3 tests/desktop.py` | `build/<stem>` |
| macOS | `python3 tests/desktop.py` | `build/<stem>` |

The runner builds the workspace and runs the Rust suite. Native programs cover console output, control flow, borrowing, buffers, word encoding, UTF-8, JSON, file reads, [scalar channels](../examples/channels.gown) and [named workers](../examples/worker.gown). For each program it checks the source, emits IR, compares `run` output, builds an executable and starts that executable independently. A separate call resolves two local packages. The runner also tests a CRLF source with spaces and a dotted stem in its path and verifies that a failed second build preserves the original file.

On Windows, [check the CLI](../tests/installed.py) before packaging and again after extraction. The amd64 [PE32+ optional header](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format#optional-header-windows-specific-fields-image-only) must reserve at least 8 MiB for the main stack. Run [JSON validation](../tests/pass/go-json-valid.gown) with this compiler. A stack overflow fails the job even if an earlier revision passed. Keep the 9,999, 10,000 and 10,001 nesting cases intact.

The [nested package-call test](../compiler/gownc/tests/byte_order.rs) supplies 512 nested calls both at function scope and inside twenty blocks. Require the original `E002` expression limit on line five from both compiler entry points. A shallow pair reaches the ordinary argument check. Run these tests on the default test-thread stack, including Rust 1.68 on macOS. A process crash fails the test.

The [producer workload](../tests/pass/channel-workers.gown) runs eight times per host. Two producers each send 128 values at capacities zero, one and eight. Check each producer's sequence independently of interleaving. Two child programs wait for closure by another thread, then try a send or a second close. Require a trap within ten seconds. A normal exit, segmentation fault or timeout fails the test. For a nil send and a nil receive, use separate children and require each to stay blocked for the half-second observation window.

For `--tasks native` the [worker allocation probe](../tests/task_memory.c) replaces the detach operation in the test harness on Ubuntu and macOS. Join each recorded thread after the Gown entry point returns. Count successful allocations and releases under a mutex at O0 and O2. A worker with no parameters uses zero heap packets. Three queues and three argument packets require six releases. The producer workload uses four queues and seven packets. Inject failure at the first queue allocation, first packet allocation and first thread creation. Each failure must trap before any worker starts.

The [select example](../examples/select.gown) forces both inputs, default and a drained receive. Each desktop job runs the [worker](../tests/pass/select-workers.gown) and [ownership](../tests/pass/select-owners.gown) workloads four times. Expect 64 rendezvous, both winners in a sequence of 64 simultaneous pairs with initial seed 1, one value removed per pair and one evaluation of each source operand. A closed send traps in its child process. An empty selection and a selection with only nil cases must remain blocked. Under the allocation probe the worker test releases six allocations and the ownership test releases seven, including losing expressions. Test at O0 and O2.

The [round trip](../examples/channel-transfer.gown) moves a one-byte buffer through two channels. Require one backing allocation and one release for that byte, plus two queues and one task packet. The [payload tests](../tests/pass/channel-payloads.gown) cover an overwritten ring slot, abandoned messages, custom cleanup, ignored receives, loop exits and discarded task results. The expected total is fifteen allocations and fifteen releases. Check [reuse](../tests/fail/channel-moved.gown) and [live views](../tests/fail/channel-loan.gown) across all four commands.

Invalid programs cover moved values, live borrows, escaping views, out-of-bounds indexing, capacity overflow, [invalid channel direction](../tests/fail/channel-direction.gown), [sending after an alias closes the channel](../tests/fail/channel-closed.gown) and [an escaping writer](../tests/fail/writer-escape.gown). All four CLI commands must return the same diagnostic for each program with a missing Clang executable. Failure must leave stdout empty and produce no executable. Desktop acceptance requires no cross-compiler, emulator, hardware access or timing target.

Run the [canceled producer](../examples/cancel.gown) and four trials of [deadline handling](../tests/pass/deadlines.gown) per desktop. Check rejection of [closing a signal](../tests/fail/cancel-close.gown) and [reusing a moved argument](../tests/fail/cancel-move.gown) across all four commands. The Unix [clock probe](../tests/clock.gown) controls monotonic time at ticks 0, 9, 10 and 11. A test hook stops the first waiter after registration and before retry. Cancel it while it is waiting and also exercise cancellation after successful delivery. Require exactly ten allocations and ten releases including the unused timer at O0 and O2.

The [generic group case](../tests/pass/group-generic.gown) starts a worker from two specializations of one declaration. Both workers register the same nested deferred print. Check the signed and unsigned output and one private entry per specialization. The allocation probe requires six releases for six allocations at both optimization levels.

The [nested defer probe](../tests/pass/defer-loop.gown) registers zero, two and four loop calls. The early return precedes the registration in source order and must still run calls from earlier iterations. Check conditional cancellation and close, discarded results and 18 allocations with 18 releases at O0 and O2.

The [defer example](../examples/defer.gown) checks argument evaluation, return evaluation, reverse execution, discarded owned results and cancellation on both ordinary and early returns. Expect six releases for six allocations at O0 and O2. Run the [move](../tests/fail/defer-owner.gown) and [loan](../tests/fail/defer-loan.gown) cases on all hosts.

The [worker pool](../examples/wait-group.gown) must print `4`, `48` and `1`. One job supplies 42 and four deferred sends supply the worker indices 0 through 3. Verify eleven allocations and eleven releases at O0 and O2. The [group probe](../tests/group.gown) checks that a captured buffer is already free when `Wait` returns. Only the group allocation may remain. It also drops another group's owner while its worker remains blocked. Both groups together with the gate and packets must free all six allocations.

### Hosted Apple silicon runner

Use the standard [macOS 26 arm64 runner](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) with the same native, verification, sanitizer and fuzz checks. During 0.20.0, the macOS 15 queue canceled two attempts [on the earlier revision](https://github.com/tsmvision/gown/actions/runs/52892874206). Recheck all hosts for the runner change. Preserve macOS 15 results as evidence for their original SHAs.

### Verified desktop revision

The [desktop suite](../tests/desktop.py) passed on all three systems at [`63952e0`](https://github.com/tsmvision/gown/commit/63952e00a87d00c7229b39e6b6563029027973ad). Each native run passed 387 Rust tests, eight pairs of CLI and executable runs, local package imports, default naming, output protection and six invalid programs across all four commands. The [workflow](https://github.com/tsmvision/gown/actions/runs/52835960040) records the hosted jobs.

| Host | Architecture | Rust | Clang | Evidence |
|---|---|---|---|---|
| Windows Server 2025 | x86-64, MSVC | 1.100.1 | 20.1.8 | [Windows run](https://github.com/tsmvision/gown/actions/runs/52835960040/job/163557242285) |
| Ubuntu 24.04 | x86-64 | 1.100.1 | 18.1.3 | [Linux run](https://github.com/tsmvision/gown/actions/runs/52835960040/job/163557242133) |
| macOS 15.8.3 | arm64 | 1.100.1 | Apple 17.0.0 | [macOS run](https://github.com/tsmvision/gown/actions/runs/52835960040/job/163557241614) |
| macOS | arm64 | 1.68.0 | Apple 21.0.0 | Local `make desktop` with the checked-out revision unchanged before and after execution |

The local macOS baseline also passed `make verify` with 113 native cases and 215 diagnostic checks. Separate runs covered 75 AddressSanitizer cases and 512 compiler mutations. The table records the configurations tested. It makes no claim about other CPU architectures, OS versions or graphical applications.

### Ubuntu on OrbStack

A separate [OrbStack run](../CONTRIBUTING.md#ubuntu-on-orbstack) used [`b72339f`](https://github.com/tsmvision/gown/commit/b72339fb51561087b05d44d485f613f9120b46b4) on Ubuntu 24.04.5 LTS arm64. The container received the Git archive without a host mount. Rust 1.75.0 and Clang 18.1.3 passed the desktop suite, including all 387 Rust tests. The [packet example](../examples/append-word.gown) produced an AArch64 ELF64 executable. The [conflicting loan](../tests/fail/binary-append-loan.gown) failed at line 8, column 41 with `E201` and produced no executable.

Ubuntu's rustfmt 1.7.0 reported formatting differences with `make verify`. On the same source, Rust 1.68.0 with rustfmt 1.5.1 passed the full `make verify` suite, including 113 native cases, 215 diagnostics and the 25 original API cases. The sanitizer suite passed 75 native cases. The compiler mutation run covered 277 seeds and 512 mutations. All 625 tracked files matched the original archive. A fresh container repeated the desktop checks with the documented command.

## Choosing a check

Follow the [environment setup](../CONTRIBUTING.md) and run commands at the project root. `make verify` includes `test`, `smoke`, `bounds`, `memory`, `api`, `contracts` and `lint`. Use `make desktop` to launch the shared runner from Make. The optional `make platform` and `make embedded` checks cover separate experiments.

| Command | Subject | Expected evidence |
|---|---|---|
| `make desktop` | [Native release checks](../tests/desktop.py) | The same sources build, run and fail as expected on each supported OS |
| `make test` | [Rust integration tests](../compiler/gownc/tests/) | Calls, control flow, moves, borrow conflicts, names, syntax, returns, source locations and IR properties |
| `make smoke` | [CLI tests](../tests/smoke.py) with host Clang | Matching `-O0` and `-O2` outputs, rejection diagnostics and output protection |
| `make bounds` | [Generated bounds cases](../tests/bounds.py) | 1,068 native results per optimization level and 484 sources rejected at the expected lines and columns |
| `make memory` | [Allocator probes](../tests/memory.py) and [result cleanup](../tests/result_cleanup.py) | Counts and ordered releases across normal and early exits |
| `make api` | [Original API cases](../tests/api.py) | Fourteen native successes and eleven rejections at the expected anchors |
| `make sanitize` | [AddressSanitizer](../tests/sanitize.py) | Instrumented IR checks on 75 native programs |
| `make bench` | [Cross-language benchmarks](../tests/bench/run.py) | Cross-language checksums, medians and raw times |
| `make fuzz` | [Coverage-guided compiler checks](../tests/fuzz/run.py) | Agreement on acceptance or the full diagnostic for every generated input |
| `make embedded` | [Freestanding link and emulation](platform-abi.md) | O0 and O2 images, branch decoder checks, integers, pointer writes, fixed array updates and traps, callbacks and six simulated transfers with and without synthetic interrupts per image |
| `make contracts` | [Project checker](../scripts/check-project.py) | Eight TOML definitions, links, 25 design cases, six Go comparisons and manual consistency |
| `make lint` | rustfmt and Clippy | Consistent formatting and no warnings in any workspace target |
| `make platform` | [Platform experiments](platform-abi.md) | Integer pointers in both directions, generated and handwritten callbacks, mixed-width offsets and stride checks and ARM object generation |
| `make demo` | [counter.gown](../examples/counter.gown) | `40` and `42` on separate lines |

Leave Python assertions enabled for `make smoke` and `make api`. Avoid `python -O` and `PYTHONOPTIMIZE`. `make test` does not invoke Clang. Report IR text checks separately from native execution.

Edit the [manual in Markdown](gown-one-page.md), then run `python3 scripts/render-manual.py` to update the [HTML page](gown-one-page.html). `make contracts` checks both navigation menus and the copy targets. `make smoke` lowers complete `gown` examples in the README, specification and manual to IR.

[Matching endpoint offsets](../tests/fail/slice-offset.gown) add 48 out-of-bounds programs and 40 valid functions to the bounds generator. Each input width covers lengths one through four, variable starts and offsets relative to the original end.

The [returned bounds probe](../tests/pass/returned-bounds.gown) selects a two-element view at two different offsets. The observed capacities are five and three. Two successive tail calls also preserve the original allocation. The [rejection](../tests/fail/returned-bounds.gown) checks a constant length after forwarding. Compiler tests cover imported functions, unequal return lengths, discarded results, recursive calls and receiver growth.

[Writable slice tests](../compiler/gownc/tests/mutable_slices.rs) check inline and nested reborrows, access through a suspended parent, permissions, escaping views and preserved bounds. The [native example](../examples/mutable-slices.gown) sorts a middle interval and copies UTF-8 into a two-byte destination. Sentinel elements survive at both ends. Each native build acquires and releases only the two original buffers.

[Counted intervals](../tests/pass/returned-bounds.gown) test a two-element result and an empty result at the end of the input. [The invalid size](../tests/fail/window-size.gown) fails at the count and notes the starting offset. Tests also cover maximum signed sizes, reordered arguments, copies of scalar parameters, conditional initialization, reassignment and exclusive access.

[Interval calls](../compiler/gownc/tests/interval_arguments.rs) check scalar argument positions, transitive imports, reordered parameters, suffixes, subranges and the last valid index for each element width. [The native test](../examples/local/regions.gown) forwards two indices, then passes an unsigned count to a suffix operation. The [runtime trap probe](../tests/memory.py) receives opaque endpoints from a C function so that compiler diagnostics cannot replace the eight runtime failures.

[Prefix tests](../compiler/gownc/tests/subranges.rs) include parameter order, local imports, negative and excessive counts, direct and indirect changes to the count and differing return paths. The [native example](../tests/pass/returned-bounds.gown) checks a prefix of length two and capacity five. [Index two](../tests/fail/prefix-argument.gown) fails before code generation.

[Returned suffixes](../tests/pass/returned-bounds.gown) include a nested two-element view with capacity three. [The invalid double trim](../tests/fail/returned-tail.gown) uses a symbolic index derived from the original length. [The empty result](../tests/fail/returned-minimum.gown) still needs a four-byte header. All four CLI actions must fail on the three-byte argument even when its capacity is nine. Compiler tests cover both element widths, minimum input sizes, different return paths, nested capacities and overflow while composing offsets.

The [subrange tests](../compiler/gownc/tests/subranges.rs) check omitted endpoints, signed and unsigned indices, nested bounds, forwarded results, moves and conflicts. The [native example](../examples/subranges.gown) evaluates bound expressions once in source order and keeps four allocations balanced. [Runtime tests](../tests/memory.py) require a trap at both widths for a negative lower or upper endpoint, reversed bounds and an upper endpoint within capacity but past the initialized length.

The [view forwarding test](../tests/pass/view-results.gown) checks length, spare capacity, identity and subsequent writes across 20,000 calls. One allocation and one release cover the whole program. [IR tests](../compiler/gownc/tests/views.rs) check that the caller reserves descriptor storage outside the loop and reject local escapes and conflicting writes.

The [fixed array loop](../examples/range-arrays.gown) checks both integer widths, a borrowed array, a zero-length array and post-loop mutation. Core-profile tests require the absence of buffer and allocator symbols. The [platform suite](platform-abi.md#emulated-array-access) adds four host calls and five emulated array traversals per optimization level.

[Partial integer copies](../compiler/gownc/tests/copy.rs) test independent offsets, shorter sources, unknown inputs, later mutation and sparse transfers near the maximum capacity. The [writable suffix case](../tests/fail/copy-int-prefix.gown) reads a transferred zero through the original owner.

[Exclusive argument checks](../compiler/gownc/tests/zero_int.rs) follow writes through two nested views and an index saved before a branch. The [captured element case](../tests/fail/element-call.gown) verifies that assigning a new value to the index variable cannot redirect an existing reference.

[Integer join tests](../compiler/gownc/tests/zero_int.rs) compare branch assignments, two independently cloned offsets, unchanged positions after loops and repeated shifts across a billion-element buffer. A [zero divisor after a conditional write](../tests/fail/slice-join.gown) must fail on the unchanged element.

[Insertion position checks](../compiler/gownc/tests/int_sequences.rs) cover duplicate values, spare capacity, a dynamic zero fill, an empty input with a dynamic target and unknown ordering. The [past-the-end fixture](../tests/fail/binary-end.gown) discards the presence flag and requires the same call location in all four CLI diagnostics.

[Signed comparison tests](../compiler/gownc/tests/int_sequences.rs) cover common prefixes, different starting positions, independent clones, unknown elements and sparse edits near the maximum capacity. The [nested comparison](../tests/fail/int-compare.gown) has an unknown outer offset but equal inner ranges.

[Integer result tests](../compiler/gownc/tests/int_sequences.rs) check first matches, signed extrema, empty views, sparse entries at maximum capacity, copied prefixes and earlier unknown elements. An [invalid saved result](../tests/fail/int-search.gown) must identify the original search through an import alias.

[Append checks](../compiler/gownc/tests/zero_int.rs) cover growth within capacity, reallocation, multiple elements read from the same owner, dynamic sizes and independent copies. The [clone boundary case](../tests/fail/append-value.gown) checks that only the appended value occupies the new position.

The [sorting checks](../compiler/gownc/tests/zero_int.rs) cover negative values, duplicates, large zero runs, binary search after sorting, nested views and independent clones. The [nested sort](../tests/fail/sort-zero.gown) moves the zero to index 3 of the owner. A custom comparator can leave either position nonzero, while positions outside its window retain their previous values.

The [reversal tests](../compiler/gownc/tests/zero_int.rs) check nested offsets, an independent clone, unknown writes, empty intervals and a sparse allocation of 2⁶⁰ − 1 elements. The [zero divisor](../tests/fail/reverse-zero.gown) moves to the last position of its owner. All four CLI actions reject it at line 9, column 15, and the old position remains readable.

[Integer slice tests](../compiler/gownc/tests/zero_int.rs) check literals, edits to large zero fills, references, nested views, clones, full copies and uniform subranges. The [nested write fixture](../tests/fail/int-slice-value.gown) uses the changed element as an invalid index. Dynamic writes and reordering must never reuse the previous order.

[Uniform range checks](../compiler/gownc/tests/range.rs) cover signed and unsigned arrays, borrowed owners, fresh buffers, repeated bytes in a nonuniform parent and post-load mutation. [Division by a zero element](../tests/fail/range-zero.gown) fails before emission. Empty ranges and local replacements remain valid.

The [range suite](../compiler/gownc/tests/range.rs) checks all binding forms, generic locals, explicit access errors, conflicting writes and last uses. [The cleanup case](../tests/pass/range-cleanup.gown) calls each view producer once, exercises nested loops and releases seven allocations across normal exits, `continue`, `break` and `return`. The [conflict](../tests/fail/range-loan.gown) must fail before emission.

The [subrange generator](../tests/subranges.py) enumerates every ordered quadruple of endpoints within each length from zero to ten. For 6,006 shared views it compares lengths, capacities, indices, elements and early exits with Python. For the same 6,006 writable ranges it updates a nested view, compares the entire owner including its neighbors, then restores the original values through an inline exclusive argument. Byte data include a partial UTF-8 sequence at some lengths. The generator also tries pairs of eight front- and end-relative slice forms over lengths zero through ten. It checks bounds before applying a Python slice, which would otherwise silently clip an invalid endpoint. For 98 feasible chains across both element widths, the smallest and largest valid inputs yield 196 returned views. The checks cover the original starting position, capacity, last element when present, first invalid index and 96 undersized inputs.

The [scalar argument sweep](../compiler/gownc/tests/interval_arguments.rs) tests every pair of endpoints for lengths zero through four, the first excessive index and either −1 or the largest unsigned value. It covers both element widths with signed and unsigned parameters. Of 1,180 calls, 840 fail at the invalid expression and 340 succeed. Each successful call has a corresponding test for the first index past the result. The [native generator](../tests/subranges.py) compares all 340 results with Python slices, including each element, length and remaining capacity.

Each build reports 187,866 values and balances 9,324 acquisitions and releases with no resize. All 540 invalid sources must fail at matching lines and columns before emission.

The [integer window runner](../tests/buffer_copy.py) copies between all 225 pairs of subranges of two four-element views. Python splices the selected source prefix into a six-element list. The compiler must know the count and all six values, including both guards, after the source changes. Each zero divisor has a valid control. A native function with dynamic bounds repeats all transfers at O0 and O2. The integer windows contribute 1,575 values per optimization level.

The [byte window runner](../tests/buffer_copy.py) tests the same 225 subrange pairs using byte arrays. The source contains NUL, 255 and a two-byte nonbreaking space that can be cut at either boundary. The model checks the count, destination, earlier clone, first 255, last NUL and trimmed length even after changing the source. Each native build compares 3,600 additional values.

The [sparse window runner](../tests/buffer_copy.py) starts with two zero-filled byte buffers and writes only their nonzero entries. For all 225 interval pairs, the model checks the copy count, all six destination bytes, the earlier clone and the source after a later write. Both guards are included in every buffer. The compiler rejects division by the sum of squared differences from these 19 expectations and accepts adding one to the denominator. Dynamic calls produce 4,275 additional results per build.

The [mixed byte copy cases](../tests/buffer_copy.py) combine two storage forms on each side, three source positions, three destination positions and three possible unknown bytes. Both compiler paths reject the zero divisor built from the 21 known results in each of 108 cases. Three runtime values for the remaining byte give 324 native calls and 7,128 results per optimization level.

Across all copy suites, each build checks 5,969 transfers and 564,546 results. Both compiler paths diagnose 965 known zero divisors.

The [copy value cases](../tests/buffer_copy.py) compare 182 additional transfers against UTF-8 prefixes and Python byte lists. The selected bytes include partial code points, bytes from a cloned or sliced source, writable windows and zero-filled transfers of both widths. Subtracting the expected element must give `E107` at the divisor in both compiler paths. A neighboring divisor gives −42, and replacing the selected element gives 6. Together with the original cases, these cover 4,970 transfers and 547,968 results per optimization level.

The original [copy cases](../tests/buffer_copy.py) compare 4,788 transfers with Python lists and UTF-8 encodings. For both buffer widths it pairs 21 lengths from 0 through 257 with five source forms. The checks cover a direct owner, explicit address, full view, named view and returned view. Literal and named strings include combining marks and four-byte characters. Each build returns 547,422 integers covering counts, lengths, capacities, every source and destination element and an append after copying. An additional 24 sources must fail with identical diagnostics in `check` and `emit-llvm`.

The [string search runner](../tests/string_search.py) compares seven operations on all 2,500 pairs of 50 UTF-8 strings at O0 and O2. The reference uses byte ordering for comparisons, searches encoded bytes for positions and compares counts against Python's Unicode `str.count`. The [borrow tests](../compiler/gownc/tests/imports.rs) also check shared aliases, moved inputs and conflicting writes to either argument. Cases include Korean, emoji, empty strings, overlapping matches and different Unicode spellings of the same visible text. Only the original string and its replacement allocate in the [example](../examples/string-search.gown).

The runner also compares each [cloned string](../examples/string-clone.gown) byte for byte after replacing the original, moving the copy and cloning it back into the same binding. The allocation probe expects three acquisitions and three releases for the example. Failing its first nonempty clone must trap without a successful allocation. A live [string borrow](../tests/fail/string-clone-loan.gown) blocks an earlier write.

The [decimal conversion tests](../tests/atoi.py) compare 196 inputs with an ASCII grammar and exact Python integers. They check signed limits, leading zeros, long digit strings, signs, malformed suffixes and multibyte characters at O0 and O2. The [allocation probe](../tests/memory.py) observes one allocation and one release for the owned input in the [example](../examples/atoi.gown).

The [version selection tests](../tests/local_packages.py) select two versions of the same package. A direct and transitive caller share a single versioned source. The emitted IR must match explicit mappings in the same order. Tests require missing files, symbolic links, conflicts, invalid versions, import cycles and use of moved values to fail before code generation.

The same runner generates 24 version selections from two workers with the same short name and a common dependency. It varies import order, direct versus transitive access and all eight choices of major versions. The workers contribute separate decimal places to the expected result. The test compares the generated IR with explicit mappings in discovery order and checks native output at O0 and O2. Each of 15 invalid configurations must fail identically under `check`, `emit-llvm`, `build` and `run` with no IR or executable. Missing versions point at the requesting import. A moved value points at the selected source and the earlier move.

The [subrange example](../examples/local/regions.gown) runs with `--package-root examples/local`. A [window](../examples/local/demo/window.gown) orders an exclusive view or selects a byte prefix, then a [second package](../examples/local/demo/region.gown) narrows the result. The caller reads both views, updates the original only after the final use and copies into a separate buffer. Both optimization levels release exactly three allocations. Ten invalid variants identify the caller or dependency responsible in all four CLI actions.

The [directory lookup example](../examples/local/discovery.gown) runs with `--package-root examples/local`. The CLI suite compares discovered and explicitly mapped IR byte for byte. It checks unused invalid files, explicit overrides, symlinks, invalid components, missing files and cycles. The [loader tests](../compiler/gownc/tests/local_packages.rs) count source requests and compare diagnostic indices across checking and emission.

The [local package runner](../tests/local_packages.py) in `make smoke` checks all four CLI actions with paths containing spaces and O0 and O2 execution. It verifies shared dependencies, named, qualified and literal callback references, shared JSON helpers, inferred and explicit generics, excluded type arguments, invalid UTF-8, import cycles and use after a move in an unused dependency function. [Library tests](../compiler/gownc/tests/local_packages.rs) also check profiles, duplicate paths, alias isolation and borrowed result lifetimes. The [imported callback case](../examples/local/callbacks.gown) uses one exported function under two aliases. The runner checks the executable result and rejects a private callback at the argument location in all four CLI actions.

The [sequence results runner](../tests/sequence_results.py) enumerates every pair of views of nine strings and byte sequences, using valid code point boundaries for text. Python supplies the first and last offsets, non-overlapping count and ordering sign for each of 1,400 pairs. For the static checks, each batch of 25 pairs divides by the sum of squared differences. `check` and `emit-llvm` must agree on the final `E107` and produce no output. Adding one to a single difference must permit compilation. Passing the same bounds as function parameters exercises all 5,600 results at both optimization levels.

The [integer sequence generator](../tests/sequence_results.py) uses six four-element tuples including repeated values, negative numbers and zero fills. Python evaluates all 15 views of each tuple for five targets, the extrema of its ten nonempty views and the order of all 225 pairs. This gives 450 first positions, 120 extrema and 1,350 comparison signs. The compiler must reject 48 zero divisors and accept a one-term change in each batch. With bounds passed as parameters, the native results must match all 1,920 expectations at both O0 and O2.

The [insertion checks](../tests/sequence_results.py) enumerate all 15 sorted four-element tuples over `-2, 0, 2`. Each of the 15 views is searched for each target from -3 through 3. A linear scan supplies 1,575 expected positions. Membership supplies an independent presence flag. At both optimization levels the runner also checks 15 reads at a saved insertion position after `append`. Before the append, all four CLI actions must reject the access without invoking Clang. Fifteen batches of constant searches pair an expected zero divisor with a valid control.

The [nested range generator](../tests/sequence_results.py) chooses all nonempty child ranges within every parent interval of a six-byte buffer and a six-character string. It passes a dynamic base offset, then compares the child to a direct range. Both compiler entry points must reject all 252 zero divisors at the comparison. Shifting the direct range left or right by one element gives 420 valid cases, each checked against Python at O0 and O2.

[Saved result diagnostics](../compiler/gownc/tests/sequence_results.rs) check a missed search, a count, a comparison and an inline zero divisor. The CLI verifies the originating file, line, column, operation and value on all four paths. [Dependency checks](../compiler/gownc/tests/local_packages.rs) repeat the failure with the defining package in either input position. Assigning different calls that give the same number must retain the error without pointing to either branch.

[Computed offsets](../compiler/gownc/tests/sequence_results.rs) cover both operand positions, unsigned arithmetic, repeated uses of the same call, byte stores, appends, narrowing, slice bounds, allocation dimensions and counted windows. Calls that agree on a number but differ in origin still give a diagnostic without a misleading source note, even after another computation.

[Matching subranges](../compiler/gownc/tests/sequence_results.rs) exercise byte and text parameters, nested offsets from an unknown base, fixed and counted return values, and control-flow joins. Shifting one interval by one byte or changing one input to a modified clone must permit compilation. The [negative example](../tests/fail/search-nested.gown) uses equal ranges as the operands of a comparison and divides by its result.

[Identity tests](../compiler/gownc/tests/sequence_results.rs) search a parameter, shared alias or named subrange for itself. Two different fields or equal-sized slices can hold different bytes. Comparing them must still compile. The [same field](../tests/fail/compare-self.gown) as both operands must give zero, even for unknown text. [Full views](../tests/fail/search-full.gown) cover omitted and explicit bounds, nested slices, a saved end and forwarding through two functions. Equal-sized but distinct views and modified clones must still compile.

[Searches on dynamic inputs](../compiler/gownc/tests/sequence_results.rs) exercise empty views, capacity ceilings, nested suffixes and larger allocations. Saving the end across a byte write still excludes that index. Appending or replacing the owner can make the saved value valid. The [CLI example](../tests/fail/pattern-length.gown) requires a note on the original search.

The [pattern search tests](../compiler/gownc/src/borrowck/search.rs) check the compiler's first and last offsets, non-overlapping counts and ordering signs for all 65,025 pairs of words of length zero through seven over bytes 0 and 255. [Calls from Gown](../compiler/gownc/tests/sequence_results.rs) also cover shared slices, repeated UTF-8 characters, import aliases, copies and mutation. Both compiler entry points must agree on invalid uses of the results. Each of the 65,536 two-byte inputs also checks the count for an empty pattern. The expected count is two for a well-formed two-byte code point and three otherwise. Longer fixtures check truncation, overlong encodings, surrogates, the largest Unicode scalar and recovery after malformed bytes.

The compiler checks 1,024 known search results across both packages and directions. Each batch sums the squares of differences from expected offsets. A division by the sum must fail with `E107`. Changing one result by one must allow compilation. The CLI also rejects a [missing byte](../tests/fail/search-miss.gown) used as an index and a [continuation byte](../tests/fail/search-split.gown) used as a string bound.

For [single-byte searches](../compiler/gownc/tests/index_byte.rs), the [binary runner](../tests/byte_sequences.py) checks 16,384 input and needle pairs and the [string runner](../tests/string_search.py) checks 12,800. Both compare forward and reverse offsets with Python byte searches for all 256 values. The C probe supplies −1 and 256 to both directions in both packages. All eight calls must trap before a search, even on empty input. The [example](../examples/index-byte.gown) owns just the two inputs.

The [byte sequence tests](../tests/byte_sequences.py) compile a program that compares all 4,096 ordered pairs of 64 inputs across eight operations. The reference uses Python byte strings for binary comparisons, positions and counts. For an empty pattern, an [independent UTF-8 reference](../tests/go1_utf8.py) counts the units recognized by the tagged decoder plus the final boundary. The runner also checks every possible two-byte prefix followed by two continuation bytes, giving 65,536 additional counts per optimization level. Reject each encoded surrogate and out-of-range lead. Each malformed byte contributes one decoding step. Check both compiler paths against the [known counts](../compiler/gownc/tests/sequence_results.rs) for a buffer and its suffix. Cases include empty patterns, overlapping matches, embedded zeroes and all 256 byte values. The [example](../examples/bytes.gown) must allocate only its input buffers and release both at O0 and O2. Writing six bytes grows the buffer from capacity 1 to 3 to 7. All searches and comparisons together add zero allocations and zero resizes.

The [constant tests](../compiler/gownc/tests/constants.rs) exercise a chain of 5,001 declarations, a cycle through the same chain, grouped declarations with repeated expressions, counter resets, qualified import names, checked arithmetic and array bounds. Separate CLI fixtures check the original locations for a cycle, a write and an invalid index. The [executable example](../examples/constants.gown) runs at both optimization levels.

## Continuing after checks

For [ongoing roadmap work](../AGENTS.md#continuous-roadmap-work), record passing checks with the change and proceed to the next unit after publication. On an unexpected failure, isolate the cause, fix it and rerun verification. If the environment prevents a required check, preserve the failing input, identify the missing prerequisite and continue independent work. A rejection expected by a test counts as a pass only when its diagnostic and output checks match.

The [Boolean generator](../tests/logic.py) tests all eight operator sequences with four operands. Each sequence uses five full parenthesizations and the default precedence. With 16 truth assignments each, that yields 768 traces per optimization level. Each call appends its position to a decimal integer whose final sign represents the result. A separate set moves a buffer at each of the four positions and checks the later use. All 192 cases must produce identical `E204` diagnostics and a note at the move, with no IR.

The [trimming tests](../tests/trim.py) use the 25 characters from the seven tagged Unicode 17.0.0 `White_Space` ranges. U+180E must survive trimming. They compare 1,330 byte-exact results, including every pair of edge spaces, interior spaces, adjacent non-space characters and a long all-space input. The allocator probe observes zero allocations for the static inputs at both optimization levels. [Compiler tests](../compiler/gownc/tests/trim_space.rs) check literal bounds, reborrowing and the original owner's lifetime.

The same runner checks 66,985 byte inputs with one reusable owner. It adds 14 binary edge cases and all 65,536 two-byte values to the string inputs. Python's `surrogateescape` preserves malformed bytes while computing the expected contents and starting offset. The test compares length, bytes and remaining capacity. The [byte example](../examples/trim-bytes.gown) also checks a cloned result and a buffer reset after the last read.

The [sparse trimming cases](../tests/trim.py) place each of the 25 space characters on both sides of a zero byte. Five more inputs include malformed encodings, control codes and a four-byte scalar. Every nested interval of these 30 buffers contributes a length, remaining capacity and all retained bytes. Both compiler paths reject a zero divisor at the same source position for each batch and accept an adjacent control. Calls with runtime bounds cover 864 windows and 2,922 outputs per optimization level. The 31 allocations have matching releases and no resizes.

The [byte snapshot generator](../tests/byte_sequences.py) independently edits a Python byte array, clones each subrange, changes the source and appends to both buffers. Three write positions, ten clone intervals and three values for each of the write and append give 270 programs. A sum of squared differences from the model must yield a known zero divisor at the same position for `check` and `emit-llvm`. Adding one to the sum must pass. Dynamic execution at O0 and O2 checks the 1,890 resulting bytes separately.

The [sparse search runner](../tests/sequence_results.py) selects all 15 intervals of each of the 16 four-byte combinations of zero and 255. The owner has a 255 guard on each side. The program clones a window, changes one byte of the owner to 17 and searches both windows for each of the three values in both directions. Each needle is also selected as a one-byte pattern from a second guarded buffer. Python computes 12 byte-search positions, 12 pattern-search positions and six non-overlapping counts for each case. Both compiler paths agree on the location of all 240 zero divisors, and adding one to the divisor passes. Calls with dynamic bytes and bounds return 7,200 results per optimization level.

[Trimming after sparse edits](../compiler/gownc/tests/byte_literals.rs) covers multibyte spaces, malformed subranges, capacity after removing a prefix, unknown bytes and an independent clone. The largest test examines just the edges of a buffer with 2⁶⁰ − 1 elements at compile time. A [three-byte window](../tests/fail/byte-sparse-trim.gown) becomes one byte after trimming. Index 1 fails in all four CLI paths and index 0 passes.

The [varint fixture](../tests/pass/go-varint.gown) adapts the pinned Go boundary cases, power-of-two shifts, both append forms, ten-byte input, overlong zero, partial input, reader position and overflow. The [compiler tests](../compiler/gownc/tests/varint.rs) check exact and undersized destinations, dynamic values, read results, moves and helper visibility. Require E104 on line 7 of [varint-short.gown](../tests/fail/varint-short.gown) and E204 on line 8 of [varint-moved.gown](../tests/fail/varint-moved.gown) before any output.

[Byte order tests](../compiler/gownc/tests/byte_order.rs) check the two 32-bit readers, aliases, mapped dependencies, last uses, exclusive conflicts, moved buffers, unsupported package members and short inputs. The [native example](../examples/byte-order.gown) reads both orders from a nonzero offset, edits the source and checks both saved words. All four CLI paths reject the [short buffer](../tests/fail/binary-short.gown) before invoking a backend.

[Decoded value cases](../compiler/gownc/tests/byte_order.rs) include all four bytes set to 255, a billion-byte sparse allocation checked without executing it, neighboring writes, branch joins and unknown input bytes. All CLI actions reject a [saved word used in division](../tests/fail/binary-value.gown) with the same call location and decoded value.

The [byte order runner](../tests/byte_order.py) checks 1,296 combinations of boundary bytes and all 256 byte values in each of four positions. Python's `int.from_bytes` predicts 4,640 unsigned results per build. The Gown program reads nested views at varying offsets, skips four guarded short views and uses a single allocation and release. Eight unguarded dynamic inputs trap after slicing successfully. Their static counterparts produce identical `E104` diagnostics during checking and emission. Four-byte controls pass.

The same runner computes 84 expected values across overlapping four-byte windows of literal, sparse and copied packets. Both compiler paths identify the decoding call and zero divisor. Adding one to the denominator makes the controls valid. Each native build checks the saved words and the quotients after mutation, with 112 allocations and releases.

The [word writer tests](../tests/byte_order.py) compare 2,560 stores with Python's `int.to_bytes`. Every native run checks 28,160 values including the untouched prefix and suffix and both readings after a little-endian write. In eight trap cases the [allocator probe](../tests/memory.c) prints the entire eight-byte allocation before exit. Each packet must match its original contents. The [borrow tests](../compiler/gownc/tests/byte_order.rs) check overlapping views, signed conversions, nested mutable destinations and the effect of the four stores on later reads.

[Partial literal tests](../compiler/gownc/tests/byte_literals.rs) cover dynamic indexed writes, appends to snapshots, known copies and trimmed subranges. The [word cases](../compiler/gownc/tests/byte_order.rs) check both neighboring bytes and each position of the four-byte destination through direct and nested views. All CLI paths reject [division using the unchanged suffix](../tests/fail/binary-neighbor.gown).

The [word append tests](../tests/byte_order.py) cover six prefix lengths, ten spare capacities, eight unsigned words and both initial byte orders. Each of 960 packets receives two words in opposite orders. Python predicts the complete buffer, length, capacity and two decoded values. Each optimization level checks 13,920 results, 1,056 resizes and 960 balanced allocations and releases. [Compiler regressions](../compiler/gownc/tests/byte_order.rs) exercise live loans, moved inputs, known and dynamic bytes, and the boundary between three and four spare slots at maximum capacity. Five append forms also check the boundary with a dynamic capacity. Fourteen impossible lengths fail with `E105` and five exact fits compile.

[Word cleanup cases](../tests/byte_order.py) cover an early return, a nested append, a discarded result and successive transfers on a cloned subrange. The four paths preserve the original bytes and balance nine allocations and releases with eight resizes. Four attempts to reuse the moved result fail with `E204` at the access and identify the move. The [test allocator](../tests/memory.c) can fail the initial growth of an empty buffer or any subsequent resize. For each order, an initial failure has no allocation. On later failures the provider checks one, three or seven initialized bytes just before release. The trap hook requires a balanced count and no live buffer. A successful control keeps all eight bytes and releases the owner once.

The [literal word checks](../tests/byte_order.py) combine two 12-byte packets, seven overlapping write positions and both byte orders. Each of 28 diagnostic cases sums the squared differences for the untouched bytes and an independent clone. A zero sum must cause a matching division error. The controls use two distinct runtime words, divide by changes in each written byte and compare the full packet and two snapshots. At O0 and O2 the runner checks 2,072 results and 168 releases per build.

The [branch tests](../tests/byte_order.py) merge six-byte clones taken from two different offsets. All 64 subsets of positions can differ between the branches. The 63 cases with at least one matching byte must reject a zero divisor computed from the known positions. Native controls use each differing value in a nonzero divisor and read the middle four bytes in both orders. Each optimization level covers 128 paths, 1,536 results and 384 releases.

The [mixed branch controls](../tests/byte_order.py) clone a six-byte window from a literal or a zero-filled allocation with individual edits. Each of the six positions can hold a dynamic byte. A second byte differs between the two inputs. Both orders of the branches and three pairs of backing offsets give 36 matching static rejections. Testing the literal path and two dynamic values per case yields 108 paths, 936 native results and 324 releases at each optimization level.

The [partial search checks](../tests/sequence_results.py) cover the 62 nonempty proper subsets of unknown positions in a six-byte literal. The first and last searches use scalar bytes and one-, two- and three-byte views. A proven match appears in 47 cases, which produce matching zero divisors and accepted controls. These cases include 64 multi-byte matches inside a known prefix or suffix. Four runtime values per case give 248 calls and 4,960 results per optimization level.

The [partial comparisons](../tests/sequence_results.py) combine literal and sparse storage with distinct positions for an unknown byte and a known difference. A known difference first determines both comparison signs in 24 pairs. Reversing the operands gives 48 matching diagnostics and controls. With the unknown byte first, a runtime value can reverse the order. The native programs exercise 144 calls and check 360 results per build.

[One-byte pattern checks](../compiler/gownc/tests/sequence_results.rs) combine literals, edited buffers and zero fills in either position. They cover aliases, nonzero offsets, a saved match count after later writes, unknown values and large implicit runs. The [count regression](../tests/fail/byte-pattern-count.gown) requires all four CLI paths to report both the zero divisor and the earlier search location.

[Sparse byte searches](../compiler/gownc/tests/byte_literals.rs) exercise both directions with duplicate values, implicit zeros, nested views, independent clones and unknown writes on either side of a match. The largest zero run is tested at compile time only. In the [missing byte example](../tests/fail/byte-sparse-search.gown) two matching neighbors are outside the selected interval. All four CLI actions report the negative index and identify the search that produced it.

[Sparse byte copy tests](../compiler/gownc/tests/byte_literals.rs) check known and unknown writes, subrange offsets, source changes and implicit zero runs as large as 2⁶⁰ − 1 bytes without executing those allocations. A [one-byte transfer](../tests/fail/byte-copy-neighbor.gown) through a child view leaves the next byte zero. The compiler rejects division by that neighbor while accepting division by the copied byte.

[Partial byte copy tests](../compiler/gownc/tests/byte_literals.rs) cover nested views, nonzero source and destination offsets, a truncated UTF-8 character, unchanged neighbors and earlier clones. The [search regression](../tests/fail/byte-copy-search.gown) identifies a zero divisor at the read and gives the new byte position at the search call. An unknown source or destination offset retains runtime checks.

[Literal append checks](../compiler/gownc/tests/byte_literals.rs) cover empty and nonempty cloned windows, saved search positions, malformed UTF-8 and an appended byte that completes a Unicode space. All four CLI paths diagnose the [new search position](../tests/fail/byte-append-search.gown) and the [invalid byte](../tests/fail/byte-append-range.gown) with the backend unavailable.

The [edited byte runner](../tests/sequence_results.py) changes one of three bytes in a view, copies a subrange and appends a new byte. Six possible replacements and six possible appended bytes include NUL, high bytes and both parts of a nonbreaking space. Python preserves malformed bytes individually while trimming. Each native build checks 1,296 results across the saved input, modified owner and extended copy. Both validation paths must reject the predicted zero divisor for each of the 108 combinations, and adding one to the sum must pass.

[Edited byte literals](../compiler/gownc/tests/byte_literals.rs) retain neighboring values during indexed writes. The tests use nested offsets, cloned subranges, NUL, 255 and a write that changes malformed input to a Unicode space. A [new search after a write](../tests/fail/byte-edit-search.gown) must locate the changed byte. Search results must remain dynamic if a write leaves the contents unknown.

The [byte literal regressions](../compiler/gownc/tests/byte_literals.rs) exercise nested offsets, malformed bytes, capacity, branch joins, invalid initializers and mixed expressions. A [native program](../tests/pass/trim-bytes-update.gown) checks three allocations and three releases while updating a subrange, reading an independent clone and copying into a formerly blank destination.

The [zero-count case](../tests/fail/zero-count-end.gown) requires an out-of-bounds error and a note at the count. Tests for [symbolic positions](../compiler/gownc/tests/sequence_results.rs) check views, independent clones, equal-length allocations, growth, replacement, byte writes and changes to the size variable.

The [zero-fill search check](../compiler/gownc/src/borrowck/search.rs) compares 255 binary inputs with zero runs of lengths zero through nine in both argument positions. The [compiler suite](../compiler/gownc/tests/sequence_results.rs) checks empty patterns, maximum buffer sizes and definite misses at unknown lengths. Two acceptance cases explicitly set the middle byte to 255 so that the pattern can match after initialization.

[Integer initialization](../compiler/gownc/tests/zero_int.rs) checks reads through element references, subranges and clones, including a maximum-size allocation checked without execution. The [native program](../tests/pass/zero-int.gown) updates the original through a mutable reference and a subrange call, checks spare capacity and reads the untouched clone. Both allocations are released.

[Byte append tests](../compiler/gownc/tests/byte_literals.rs) check spare capacity, growth, successive values taken from the source, maximum dimensions and zero-filled dynamic lengths. The [clone regression](../tests/fail/byte-append.gown) ensures a new slot replaces the byte beyond the copied range. An unknown appended byte hides that position and leaves the known prefix unchanged.

[Indexed byte writes](../compiler/gownc/tests/byte_literals.rs) check positions through nested writable slices, control-flow joins and independent clones. An unknown value at one position must leave adjacent zeros intact. Writing 256 fails with `E105`. Reading a known byte of value 255 and using it to index a two-byte buffer fails with `E104`. The [untouched divisor](../tests/fail/byte-neighbor.gown) fails with `E107` in every CLI action.

[Zero-filled storage](../compiler/gownc/tests/byte_literals.rs) covers dynamic sizes and indices, a maximum-size allocation checked without execution, nested slices, trimming, cloning, loops and write invalidation. The [native case](../tests/pass/zero-byte.gown) reads a zero, writes distinct nonzero values and checks a spare capacity of eight. The allocator reports two acquisitions and two releases.

[Unsigned byte reads](../tests/pass/byte-values.gown) cover values up to 255 and the UTF-8 bytes of `λ`. Source writes invalidate earlier contents while a previously read byte remains valid. Static checks reject invalid array and buffer indices, byte overflow, division and remainder by zero. The native probe checks three allocations and releases.

The [UTF-8 slice tests](../compiler/gownc/tests/text_slices.rs) check all 64 endpoint pairs of `xλ猫y` both locally and through a function call. A C function supplies dynamic endpoints for four invalid intervals and two UTF-8 splits. [File paths](../tests/pass/text-path.gown) probe a successful interior slice, a missing path, nested slices, empty ranges and ordinary terminated input. The memory check counts two owners and three temporary C paths. The [text example](../examples/text-slices.gown) needs three owners.

The [text result tests](../compiler/gownc/tests/text_views.rs) forward immutable UTF-8 through local imports, check static literal lengths and reject escapes, moves and conflicting updates. The [native example](../examples/text-views.gown) owns two successive strings, a clone, a record field and a byte buffer. The probe checks five allocations and five releases, with no extra allocation for a view or literal borrow.

The [switch tests](../compiler/gownc/tests/switch.rs) check parser locations, repeated constants, branch scopes, definite returns, loans and moves. The [evaluation trace](../examples/switch.gown) checks the order of calls and a default between two cases. The [cleanup probe](../tests/pass/switch-cleanup.gown) verifies 12 acquisitions and 12 releases across `continue`, `break`, normal completion and an early return.

In `make smoke`, the [generated switch tests](../tests/switch.py) compare 1,280 traces at O0 and O2. Six candidate calls are split into groups of two, one and three. All 64 patterns of hits and misses run for signed, unsigned, Boolean and omitted tags. Each runs without a default and with it at each of four positions. Python computes the first hit and required prefix of calls independently. A further 64 traces exercise nested switches in a range loop. Both compiler paths reject all 30 pairs of equal constants across the two integer widths and six placements of a consuming call. The test compares the primary and related locations.

The [Boolean tests](../compiler/gownc/tests/logic.rs) check precedence, constant errors, chain limits, conditional moves and bounds across nested call arguments. The [native example](../examples/short-circuit.gown) traces calls around empty buffers and zero divisors. The [cleanup case](../tests/pass/short-cleanup.gown) requires exactly three allocations and releases at O0 and O2.

The [predicate generator](../tests/predicates.py) in `make smoke` enumerates all 511 signatures with zero through eight integer inputs. Each position uses `int` or `uint32`. Distinct values exercise high bits and argument order. Direct and forwarded true and false calls produce 2,044 results per optimization level.

The generator adds 502 signatures covering every nonempty choice of Boolean positions through arity eight. The other inputs alternate between `int` and `uint32`. Each predicate checks the exact inputs, then receives the opposite flag values, both directly and through a forwarding function. These 2,008 results bring the total to 4,052 at each optimization level. Replacing a single flag with either integer width or making the opposite substitution gives another 144 matching `E102` diagnostics across `check` and `emit-llvm`.

The [word bridge](../tests/platform/word-bridge.c) in `make platform` checks 1,032 unsigned inputs, nine offsets and both byte orders. At each of O0 and O2 the original module makes 18,576 round trips and releases one allocation per call. C checks the input to the imported function, the result returned to the caller and every packet byte at release. A separate copy redirects only the trap target. Its 18 probes cover allocation failure, four short views and four out-of-range offsets in both orders. They require zero calls to the imported function and zero Gown releases. The probe checks any allocated packet for changes and frees it itself. Two profile errors and four short constant views must give matching diagnostics and no output from `check` and `emit-llvm` in library mode.

The [host callback runner](../tests/platform/callback_widths.py) in `make platform` checks calls in both directions between Gown and C. For each of five result cases, the 511 integer signatures run once per direction and 502 signatures with Boolean inputs run twice per direction with opposite flags. That gives 15,150 callback invocations at each optimization level. Both compiler entry points reject 36 width changes, 144 Boolean and integer substitutions and 54 result mismatches. The 180 input errors also identify the argument number and both types. Both compiler actions point back to the callback parameter. Host results are independent of Thumb execution.

The [compiler tests](../compiler/gownc/tests/callbacks.rs) flip each input width in isolation for 3,586 failures and replace each Boolean result with an integer for another 511. Both library entry points must return the same `E102` with the exact call site, declaration and help text. The CLI runner repeats 189 of these cases, including every signature through four inputs and both alternating patterns for each larger arity. Both commands must report identical diagnostics and leave standard output empty.

The [callback inference example](../examples/callback-inference.gown) selects all three scalar types and traces calls on either side of a callback. The trace must be `12`. [Library tests](../compiler/gownc/tests/callbacks.rs) compare inferred and explicit IR and check missing names, conflicting signatures and ambiguity. [Package tests](../compiler/gownc/tests/local_packages.rs) run both mapping orders and require the import location and caller's spelling in diagnostics.

The [callback diagnostics](../compiler/gownc/tests/callbacks.rs) compare functions and literals with identical mistakes in arity, scalar type, borrowing mode and result list. Both compiler paths must agree on the supplied signature and first difference. [Mapped functions](../compiler/gownc/tests/local_packages.rs) report the import in the caller’s file. The CLI also checks the declaration and help for [a width mismatch](../tests/fail/callback-width.gown) and [an incorrect result](../tests/fail/generic-predicate.gown).

The [Boolean argument example](../examples/boolean-callbacks.gown) tests direct and forwarded calls, noncapturing literals and a generic transformation. The [C harness](../tests/platform/callbacks.c) exercises Boolean inputs adjacent to both integer widths. A [mismatched generic callback](../tests/fail/generic-callback-input.gown) identifies the first differing position and the declaration at all four CLI entry points.

[Dependent callback cases](../compiler/gownc/tests/callbacks.rs) compare explicit and inferred IR, interleave dependent callbacks with fixed values and a mutable element, and check a live loan conflict. The [native transformation](../examples/generic-transform.gown) uses both integer widths and a Boolean result. [Mapped packages](../compiler/gownc/tests/local_packages.rs) exercise both input file orders.

[Generic predicates](../examples/generic-predicate.gown) check the trace `123`, a forwarded unsigned choice and a Boolean choice through a literal. [Imported calls](../compiler/gownc/tests/local_packages.rs) preserve callback permissions and the exclusive destination. A [wrong result](../tests/fail/generic-predicate.gown) is rejected at the callback argument.

[Explicit callback tests](../compiler/gownc/tests/callbacks.rs) compare the emitted IR with inference, forward the enclosing type, preserve array indexing and reject constraints, wrong widths and storage attempts. [Mapped packages](../compiler/gownc/tests/local_packages.rs) check aliases and imported constraint locations. The [native example](../examples/explicit-callbacks.gown) exercises unsigned wraparound and a signed predicate.

The [predicate example](../examples/predicates.gown) runs named, forwarded, literal and generic predicates at O0 and O2. [Signature tests](../compiler/gownc/tests/callbacks.rs) check 96 three- and four-input combinations of integer widths and result kinds in IR. They also check both C linkage directions and the source location of an integer result passed to a Boolean parameter. [Package tests](../compiler/gownc/tests/local_packages.rs) exercise predicates through an import alias.

[Generic callback traces](../tests/generics.py) cover the 120 orders of two callbacks, a mutable array element and two fixed integer expressions. Both integer widths run with an inferred outer call and explicit callback instances, then with the choices reversed. Each of 480 traces checks the old value, comparison result, fixed arguments, updated element, untouched neighbor and order of three side effects. All four CLI paths reject 36 input or result mismatches and 12 alias conflicts in addition to the scalar cases.

The [callback type-set matrix](../tests/generics.py) enumerates the seven nonempty subsets of `int`, `uint32` and `bool` for the enclosing function and two generic callbacks. Python intersects the sets independently. Of the 343 combinations, 147 have one choice, 22 need explicit selection, 84 fail at the first callback and 90 fail at the second. For every permitted choice the generator compares LLVM output with a version specifying all three type arguments. All 192 selections produce the expected pair of calls at O0 and O2. The four CLI actions agree on all 196 invalid or ambiguous calls without a backend or an output file.

The [generic call generator](../tests/generics.py) places a type parameter in each of three positions beside fixed `int` and `uint32` inputs. It varies all three permissions independently, uses each scalar type and tests both explicit and inferred calls. For each of the 486 calls it compares three return values and three final arguments with a Python model. Only exclusive inputs are cleared. Both O0 and O2 must match all 2,916 values. All four CLI actions reject 54 wrong fixed types and 36 overlapping borrows at the expected locations with the backend unavailable.

The [linked Cortex-M4 test](../tests/platform/core_calls.py) checks four unsigned tags and four flag combinations in each direction across the C boundary. Each of the 32 calls must reach its designated callback once, with the expected register words and stack argument, an eight-byte aligned stack and intact caller state on return. The [compiler tests](../compiler/gownc/tests/platform.rs) reject integer substitutions in either flag position before LLVM emission.

The [eight-input Thumb test](../tests/platform/core_calls.py) checks all 16 flag combinations in both directions with two Boolean arguments in registers and two on the stack. Before either image runs, 16 assembly checks exercise bit-field insertion and carry preservation. The [platform regressions](../compiler/gownc/tests/platform.rs) substitute an integer for each flag independently. Both compilation paths must reject every substitution with `E102`.

[Boolean bridge tests](../tests/platform/bridge.c) check imported and exported values and a C function invoked through a Gown predicate parameter. [Thumb checks](../tests/platform/core_calls.py) compare 40 direct results with 40 calls through C. The negative cases cover integer substitution, borrowed Booleans and multiple results.

The [C export tests](platform-abi.md#generic-helpers-behind-c-exports) use the same 75 input combinations on the host and in each linked Thumb image. The [platform suite](../compiler/gownc/tests/platform.rs) rejects generic exports, borrowed Boolean inputs and multiple results on the C boundary. It checks the permissions of the internal helper separately.

The [generic callback tests](../compiler/gownc/tests/callbacks.rs) check both widths, arity, results and the emitted instance set. An [imported callback test](../tests/local_packages.py) checks unsigned execution and requires a borrowed signature mismatch to point to the argument and import.

The [host record generator](../tests/platform/record_layouts.py) runs as part of `make platform`. At O0 and O2 it compares alignment, stride and 642 field offsets across 126 layouts against a C11 compiler. Each layout takes two call paths. A separate set of 12 `E301` and six `E201` inputs must produce identical diagnostics and no IR through `check` and `emit-llvm`.

The [freestanding C record test](platform-abi.md#freestanding-c-records) shares its C layout assertions with the host test. At each optimization level it checks four borrowed records, four stack-local records and two copies in the Thumb emulator.

The [Thumb record generator](../tests/platform/thumb_records.py) exercises all 126 field orders in the linked firmware, including four-byte alignment for all-`uint32` records. It checks 1,284 field updates per optimization level. [Shared rejection tests](../tests/platform/layout_cases.py) also cover six unsupported foreign imports in `core`, twelve layout failures and six alias conflicts before emission.

The [event callbacks](../tests/platform/events.gown) run under the [C caller](../tests/platform/callbacks.c) at O0 and O2. The host checks arguments and ordering for callbacks with zero through four inputs, with and without results. An [eight-input callback](../tests/platform/multi.gown) also checks alternating widths in both directions. The [Cortex-M4 probe](platform-abi.md#emulated-event-callbacks) also checks four three-call sequences per optimization level in the linked image.

The [switch probes](platform-abi.md#switch-dispatch) require nine matching results and four bounds traps at each optimization level on both the host and the linked Thumb image. A generated assembly test checks 9,216 comparisons before the firmware runs.

The [short-circuit array probes](platform-abi.md#emulated-array-access) verify four conditional writes and ten skipped accesses per optimization level on the host and in the linked Cortex-M4 image. The emulator separately requires traps for the same unguarded operation on four invalid inputs. Integer conditions and constant invalid indices fail before emission on both targets.

The [internal predicate probe](platform-abi.md#internal-predicates) checks five calls from host C and 20 calls in each emulated Cortex-M4 image. Inputs include the signed minimum and unsigned maximum. The successful and unsuccessful paths both return 64-bit values with nonzero high words.

The [stack argument probe](platform-abi.md#stack-arguments-in-callbacks) in `make embedded` checks five return values and two callback entries per value at O0 and O2. The assembly callbacks record the register and stack arguments in RAM for an independent byte comparison. The linked images also execute 15 calls with five, six or seven inputs. The emulator checks each live register and stack argument at callback entry. [Rust tests](../compiler/gownc/tests/callbacks.rs) reject incompatible final inputs on the host and Cortex-M4. A separate five calls to `wide_event` exercise two inputs in registers and six on the stack. The [decoder checks](platform-abi.md#thumb-decoder-checks) include twelve assembled immediate and carry cases and all 3,072 rotated immediates before execution.

The [C array harness](../tests/platform/arrays.c) in `make platform` checks signed and unsigned arrays, alignment, whole-array copies, adjacent rows and calls in both directions at O0 and O2. The runner separately checks the ARM object headers for both levels. The [emulator](../tests/platform/core_calls.py) calls the linked exports and checks four successful updates and four traps at each level.

The [division harness](../tests/platform/division.c) checks 156 signed and 56 unsigned input pairs at O0 and O2. The signed overflow pair has explicit expected results because C does not define those operations. Four zero divisors must reach the test trap. [Compiler tests](../compiler/gownc/tests/division.rs) check precedence, constant folding, invalid indices derived from arithmetic and source locations.

The [conversion harness](../tests/platform/conversions.c) checks five signed to unsigned round trips and four failures at O0 and O2. It observes failed checks through a test-only exit code. The [Thumb probe](platform-abi.md#emulated-integer-conversions) checks the same nine inputs in the linked firmware, including the trap instruction and both result registers. The [compiler tests](../compiler/gownc/tests/uint32.rs) also cover constant expressions, branches, indices and single evaluation.

The [string copy program](../examples/copy-string.gown) checks UTF-8 truncation at a byte boundary, a surviving sentinel byte, an owned field, an explicit clone, and both forms of empty text. The allocator observes four acquisitions, four releases and no resize. Only the destination, the named string, the field and the explicit clone allocate.

The [subrange clone example](../tests/pass/clone-subranges.gown) checks independent updates to both integer and byte buffers, exact capacities and empty copies. It defines `copy` in the entry package. Each library clone still calls the checked transfer for its element width. Two owners and two nonempty copies account for four allocations and four releases. [The first invalid index](../tests/fail/clone-subrange.gown) fails before emission.

[Copied values](../compiler/gownc/tests/copy.rs) cover complete and partial writes, unchanged fills, zero-length copies, dynamic sizes, nested views, independent mutations, and byte indexing after a UTF-8 prefix ends inside a code point. The [one-byte destination](../tests/fail/copy-byte-value.gown) gives a known zero divisor.

The [buffer copy tests](../compiler/gownc/tests/copy.rs) cover argument modes, disjoint storage, returned views, shadowing and the first invalid index. [The native program](../examples/copy.gown) checks shorter inputs in both positions, empty buffers and a high byte. The allocator records four acquisitions and four releases with no resize. [An overlapping view](../tests/fail/copy-alias.gown) fails in all four CLI paths before the backend runs.

The [bounds generator](../tests/bounds.py) enumerates lengths 0, 1, 2, 5 and 9 and distinct indices around both ends. Expected values come from Python lists and encoded UTF-8 bytes with an explicit nonnegative index check. Integer and byte clones use both owners with spare capacity and full views. The test changes one side of the copy, checks the other side's last element and rejects the first index beyond its end. String inputs cover direct literals and named owners replaced after the clone. When the initial length comes from a parameter, the test tries a saved end on the other owner before and after a length change. Allocations sized with saved lengths and capacities also exercise independent growth, replacement and spare space. Dynamic lengths with capacities 0, 1, 4 and 16 test the upper bound and subsequent growth. For a length supplied as an integer, the test checks the original parameter, copies before and after a write, references, moved owners and independent growth. For dynamic capacities the tests cover saved copies, moved buffers and the first append after filling a buffer. Capacities taken from another buffer cover both spare space and replacement of the source. Offset cases include both addition orders, zero, positive and maximum signed offsets, larger allocations and valid last-element reads. Cases with scalar offsets check the first two positions after an allocation before and after two appends. After independent allocation, tests compare a saved size with a fresh read after growth, replacement and transfer of the original buffer. The compiler must accept 534 generated functions. The runner executes each branch at O0 and O2, including paths that change the buffer length by appending or replacing the buffer. Each of 416 invalid programs must fail with `E104` at the exact line and column of the indexed access. The runner compares the full diagnostics from `check` and `emit-llvm` and requires empty standard output on failure.

[Dynamic copy counts](../compiler/gownc/tests/copy.rs) include clones, matching allocation arguments, differences in size and spare capacity. The generator rejects 48 accesses at the shorter input’s end. Thirty valid functions exercise longer destinations, growth and replacement in both element widths.

Bounds taken from another owner cover fixed arrays, buffers, full views and strings. The runner rejects 24 offsets at or above the target limit, including the largest signed offset. It also checks 40 reachable accesses, including a zero source length and a negative offset.

[Width changes](../tests/fail/wide-size.gown) cover 12 invalid indices across signed and unsigned sizes, lengths and capacities. The executable cases include a decrement, an append and unsigned arithmetic wrapping through zero.

The generator also checks 68 impossible allocations with `E105` anchored at `make`. Of these, 48 use a shared parameter or buffer bound with offsets that differ by one or two. The remaining 20 add offsets that exceed a known capacity or the element limit. Valid allocations exercise equal sizes, spare capacity, empty source buffers and negative signed inputs. Two wrapping cases produce a length of three and an index of one. Subtracting the two offsets would overflow, so both programs must retain runtime checks and execute successfully.

The [diagnostic tests](../compiler/gownc/tests/diagnostics.rs) require errors through fixed array copies, moves of records, field borrows, constant indices and agreeing branches. Separate cases verify that dynamic updates, opaque calls and loops preserve runtime checks. Saved length and capacity tests cover full views, distinct string fields, growth, replacement and control-flow joins. The [clone test](../tests/pass/clone-bounds.gown) checks spare capacity, independent growth, a buffer reset and UTF-8 byte indexing. The [invalid clone index](../tests/fail/clone-bounds.gown) must stop all four CLI actions before code generation.

## Adding a regression test

1. **Minimize the input.** Use `program` in the [language tests](../compiler/gownc/tests/language.rs) to wrap a function body. Use a full source file for multiple functions. Vary one rule between the accepted and rejected versions.
2. **Record the diagnostic.** Check that `check` and `emit_llvm` return the same code. Assert `span.line` and `span.column` when location matters. Check the cause, owner and last use without relying on unrelated wording.
3. **Register CLI fixtures.** Place valid cases in [tests/pass](../tests/pass/) or [examples](../examples/). Add exact output including newlines to `PASS`. Place invalid cases in [tests/fail](../tests/fail/) and add the file stem and `(line, code)` to `FAIL`. Dropping a file into a directory alone does not run it.
4. **Compare execution.** Compare `emit-llvm` compiled with Clang at `-O0` and `gown run` at `-O2` against the expected output independently. For errors, require the same source excerpt, caret, location and code from `check`, `emit-llvm`, `build` and `run`. Require empty standard output, exit code 1 and no executable.
5. **Protect files.** Confirm a new output path receives a working executable. Preserve existing files and leave no output on compilation failure.

The final command below deliberately produces `E201`.

```sh
cargo test -p gownc --offline --locked --test language conflict_spans
make build
./target/debug/gown check tests/pass/alias-end.gown
./target/debug/gown check tests/fail/alias.gown
```

## Design cases and implementation tests

`make api` checks all 25 original package sources with `--lib`. It supplies an entry point to `UserName`, `Register`, `FirstLine`, `DropBranch`, `ReadPartial`, `LoadUser`, `TwoFields`, `DeclaringStruct`, `SortedIDs`, `ViewLastUse`, `MapValue`, `ReadOnlyStillOwned` and `Snapshot`. A C harness calls the `NoAlloc` implementation through an export in the `core` profile. All fourteen positive cases run at O0 and O2. `MoveReuse`, `ConditionalMove`, `AppendWhileBorrowed`, `TwoMutable`, `HeapInCore`, `ViewAfterReset`, `ImmutableOutput`, `DeferredMove`, `NextScan`, `LocalEscape` and `WriterEscape` fail in both compiler entry points at the required source anchors. The [detached call tests](../compiler/gownc/tests/tasks.rs) also check related locations, aliases, temporaries and the synchronous fix.

The [record cleanup program](../tests/file-records.gown) runs with the [handle probe](../tests/handle_probe.c). [The file runner](../tests/files.py) requires seven cleanup calls and ten closes in order at each optimization level across moves, early return, failed acquisition of the second file, replacement and discarded results. At each cleanup call the C probe counts the active streams and compares the count with the record before field release. It injects a close failure and checks that the other file closes. [The scanner example](../examples/file-record.gown) also requires three allocations and releases without resizing.

[Cleanup tests](../compiler/gownc/tests/cleanup.rs) compare rejection diagnostics across both compiler entry points and check that integer-only owners emit no allocation calls in `core`. At O0 and O2, [control-flow tests](../tests/pass/drop-paths.gown) trace transfers, replacement, loop exits, zero initialization and reverse order. [The string-field case](../tests/pass/drop-fields.gown) reads each label during cleanup and must release all five allocations. It also runs under AddressSanitizer. The [imported struct program](../examples/local/records.gown) must release two strings, run two cleanup methods in order and preserve the full unsigned range. It runs under the allocation probe and AddressSanitizer.

[Fallible cleanup paths](../tests/pass/close-paths.gown) release six allocated strings at both optimization levels. [Deferred job cleanup](../examples/deferred-cleanup.gown) releases five strings across a field replacement, an early return and a normal return. The [double failure case](../tests/close-records.gown) checks the method error, the order of both file closes and the absence of duplicate cleanup after the first file close fails. It also interleaves two deferred methods with one deferred file close. The first method observes one active handle and the second observes none.

The [comparison cases](../tests/generics.py) use 64 signed and 25 unsigned pairs, including both extremes of each width. The runner checks `cmp.Compare` and `cmp.Less` directly and through typed callbacks at O0 and O2. [Package tests](../compiler/gownc/tests/local_packages.rs) require one definition of each instance across the importing module and its dependency in `core`.

The [callback tests](../compiler/gownc/tests/callbacks.rs) check all 504 width combinations for three through eight inputs with signed, unsigned, Boolean and absent results. The [native example](../examples/multi-callbacks.gown) checks four and eight successive mutations. An incompatible [fourth](../tests/fail/callback-fourth.gown) or [eighth](../tests/fail/callback-eighth.gown) input fails at the forwarding call with a note on the declaration. A [ninth input](../tests/fail/callback-ninth.gown) fails at its type token before any code is emitted.

[Callback order](../tests/pass/callback-order.gown) increments a shared counter in two successive arguments. A result of 12 and a final count of 2 require left-to-right, single evaluation. [Signature tests](../compiler/gownc/tests/callbacks.rs) check width mismatches, arity, result type, capture and escape before LLVM emission.

[Type set tests](../compiler/gownc/tests/packages.rs) count the permitted instances in IR and check that excluded instances are absent. They also check duplicate aliases, explicit and inferred calls, an unused invalid Boolean specialization, and indexed borrows evaluated once.

[Typed generic locals](../examples/generic-locals.gown) reset signed, unsigned and Boolean slots at O0 and O2. Tests cover nested branches and loops, a package type with the same spelling, a live loan during reassignment and an [invalid initializer](../tests/fail/generic-local.gown) in an unused instance. An imported body must identify both the initializer and its constraint in the dependency file.

[Generic results](../examples/generic-results.gown) cover named pairs, fixed and inferred widths, discards and conditional unpacking at O0 and O2. The Rust suite checks each position in a four-result signature, exact call counts, live borrow conflicts and an [invalid second result](../tests/fail/generic-result.gown) in an unused instance. Imported calls reject a caller with too many bindings before any output is written.

[Forwarded type arguments](../examples/generic-forward.gown) select the same replacement helper as inference on a borrowed input. A separate zero-literal case requires the explicit parameter to select the unsigned instance. The [rejection](../tests/fail/generic-forward.gown) reports both the callee’s constraint and the invalid enclosing instance. Imported calls retain the local alias.

[Mixed inputs](../examples/generic-inputs.gown) record the evaluation of a fixed Boolean input, an index and a replacement value. Both optimization levels must print `123` for that trace. The explicit and inferred calls emit the same IR. [Alias tests](../tests/fail/generic-input-alias.gown) require both conflicting arguments in the diagnostic. Local imports exercise selection of `At[uint32]` as a callback with a signed first input.

The [cleanup generator](../tests/result_cleanup.py) enumerates all eight subsets of three returned owners. Each has a path that returns early and a path that reaches the conditional join. Every run allocates three labels. Across 16 paths the allocator must count 48 acquisitions, 48 releases and zero resizes at each optimization level. The event trace distinguishes immediate discard, transfer into a consumer and release at the end of the conditional. Each of the 12 retained positions also supplies a moved-use case and a local-view escape. Both compiler commands must give the expected error on the offending line with a related location.

The [conditional initializer example](../examples/if-results.gown) checks scalar shadowing, map hits and misses and the insertion position on the false branch of a sorted search. The [handle test](../tests/if-files.gown) checks active counts on early return, failed acquisition, loop exits, the common join and an immediate discard.

The [discard example](../examples/discard-results.gown) prints the producer name once and the two discarded labels in reverse order. The allocator must observe four acquisitions, one resize and four releases. The [file fixture](../tests/discard-files.gown) checks the active handle count after each partial discard, including a failed open and a failed close.

The [nested sort tests](../tests/sequence_results.py) order every inner interval of a four-element signed list. The input contains the smallest signed integer, two copies of the largest one and a negative value. Replacing each position with zero in turn gives 280 cases. The zero moves in 26 cases. The two compiler paths reject a read as a divisor at the sorted position and accept a neighboring divisor. Each native build matches 3,136 expected elements, including an independent clone.

The [reversal runner](../tests/sequence_results.py) places one zero at each of four positions and enumerates every nested pair of intervals, including empty views. For each of the 280 cases Python reverses the absolute subrange of an independent list. Gown receives child offsets relative to the outer view. At O0 and O2 the runner compares 3,136 values across the child, parent, owner and an earlier clone. Both compiler paths reject division by the resulting zero. All 32 moved zeros leave a valid divisor at their old position.

The [binary search runner](../tests/binary_search.py) compares 128 sorted inputs and 12 keys against a linear count and membership check. Each O0 and O2 run sorts the inputs in reverse order and back. It checks 4,608 searches by ordinary value, reversed order and sign, including empty views, repeated keys and the two signed extremes. Each run also checks 256 pairs of index and membership results for positive and odd numbers. The [predicate search example](../examples/predicate-search.gown) prints the visited elements to verify early return and empty inputs. Both it and the [comparator example](../examples/comparator.gown) must acquire and release their input buffer exactly once.

The [sort runner](../tests/sort_inputs.py) links a [Gown wrapper](../tests/sort_inputs.gown) with a [C reference](../tests/sort_inputs.c). It compares 288 outputs with `qsort` per optimization level across twelve lengths, six input patterns and four modes. The patterns include ordered and reversed values, duplicates, a constant, alternating signed extremes and a deterministic mix. The modes cover default order, ascending and descending comparators and stable ascending order. A nonempty test allocates once and releases once. No sort resizes its input.

The uninstrumented run counts calls to the C comparator. A separate run inserts counters at buffer element stores in the library’s IR before optimization. These counters measure algorithmic writes, independent of the number of machine instructions. With `b` equal to the bit length of `n`, the runner caps comparisons at `3 × n × b` and applies the same cap to writes for ordinary sorts. Ordered inputs require no writes. For 4,097 reversed elements, the ordinary comparator sort used 82,231 comparisons and 52,738 element writes at both O0 and O2. Stable binary insertion made 8,394,752 writes on that input.

The same runner checks 508 minimum and maximum results over the 127 nonempty inputs, including first ties under comparison by sign. The [allocation probe](../tests/memory.py) checks one allocation and one release for the complete [example](../examples/extrema.gown). It substitutes an exit hook for the runtime trap to check all four operations with an empty input of statically unknown length at O0 and O2.

The binary search runner also sorts 128 descending sequences by sign. Python’s stable sort predicts each element in order, including distinct negative and positive values that compare equal. The [tagged example](../examples/stable-sort.gown) must acquire and release one buffer without resizing. [Borrow tests](../compiler/gownc/tests/imports.rs) reject a live view, incompatible callbacks, a moved owner and an index at the saved end.

The same runner compares all 16,384 ordered pairs of inputs. Python tuple order, element signs and the first differing pair supply independent expectations for `Compare`, `Equal`, `EqualFunc` and `CompareFunc`. The [pairwise example](../examples/compare-func.gown) checks callback order, short-circuit evaluation, overlapping views and two balanced allocations. A user function named `ascending` tests that the package's private comparator still handles the default order. The [allocation probe](../tests/memory.py) checks that the single input buffer in the [example](../examples/binary-search.gown) is the only acquisition.

The [import example](../examples/imports.gown) allocates one buffer and the [slice tests](../tests/pass/slices.gown) allocate two. Indexing, searching, comparison, order checks and reversal add no allocations. The probes require one and two releases respectively at both optimization levels.

`UserName` uses a Gown driver that checks the exact query and bound ID. The [example](../examples/sql.gown) allocates and releases three strings. [Row tests](../tests/pass/sql-rows.gown) check seven allocations and releases across replacement, transfer, unused results, failed queries and a missing driver.

`Register` must serve `GET /users/42` with status 200, Content-Type `text/plain` and body `42`. A second ID and a different method check that the result depends on the request. The [routing fixture](../tests/pass/http-routes.gown) covers a second pattern, a UTF-8 path and failed matches. It allocates and releases fourteen blocks, compared with five for the single request.

The [handle probe](../tests/handle_probe.c) records each close and the number of bytes attempted. `FirstLine` covers LF, CRLF, empty, unterminated, invalid and missing files. `DropBranch` tests transfer, early return, open failure, an injected close error and reverse registration order. `ReadPartial` uses a Gown implementation of `Read` returning three bytes and `io.EOF` together.

[File checks](../tests/files.py) use project-local empty, binary and missing files under both optimization levels. A [test adapter](../tests/file_probe.c) injects a partial read failure or a close error. It verifies one close per successful open and release of partial buffers. A separate [file example](../examples/read-file.gown) reads [answer.json](../tests/data/answer.json), decodes `42` and prints the original path.

The `LoadUser` harness reads a valid file, malformed JSON and a missing file. It verifies the name after the source buffer is released, the reported context and the preserved `os.ErrNotExist` cause. [JSON object checks](../tests/json_objects.py) run 13 valid and 49 invalid inputs with the external allocator at each optimization level. Invalid data must leave all four original fields intact. Every process must return with balanced allocations.

[JSON integer checks](../tests/json_integers.py) also run under `make api`. At each optimization level they check 37 inputs against both signed and unsigned destinations. Twelve inputs fit `int` and six fit `uint32`. The other 56 decoding attempts must return an error. The expected result includes the original length and, for invalid input, the unchanged destination.

[go-api.json](../tests/contracts/go-api.json) defines 14 expected accepts and 11 expected rejections. `make contracts` validates unique IDs, stages, profiles, source, contracts and the diagnostic `anchor` on the expected line. For six Go comparisons, it reverses the listed declaration and call changes, compares the result with the [archived Go files](history/work/reference/audit/) and checks the order of all 22 `.Name(` occurrences. This comparison is textual. It executes neither Go nor Gown.

| Result | Criterion for a future executable test |
|---|---|
| `accept` | Compile under the specified profile and verify the result, cleanup or linking requirements in `contract`. |
| `reject` | Check the intended diagnostic category, `primary_line` and `anchor`. |
| Unsupported | Missing syntax, modules, libraries or targets. An earlier parser error cannot establish a borrow rejection. |
| New contract | Update the case, [classification](roadmap.md), expected counts and checker together. Preserve reference sources. |

## Memory checks and fuzzing

The [compiler’s map tests](../compiler/gownc/tests/maps.rs) check static indices, byte values, sizes and divisors through borrows, transfers, snapshots and control-flow joins. Both compiler entry points must agree on every rejection. The [native fixture](../tests/pass/map-bounds.gown) runs both branches, a loop and an external write through an exclusive borrow.

The [branch tests](../compiler/gownc/tests/maps.rs) pair all eight subsets of three keys. For each pair, the index at the smaller count is invalid on both paths. Adding a slot admits at least one path. Subtracting the smaller count from the actual length proves a zero divisor on both paths for exactly 20 of the 64 pairs. The [executable example](../tests/pass/map-join.gown) changes and merges the two maps after a join.

The [minimum length example](../tests/pass/map-min.gown) writes one key twice and removes a second key. At O0 and O2, an extra key supplied by the caller changes the valid index from 1 to 2 and the allocation length from 3 to 4. The [Rust tests](../compiler/gownc/tests/maps.rs) exercise lower bounds from known keys with unknown values, snapshots, merges and both signs of offset.

The [map length example](../tests/pass/map-end.gown) reads the last buffer element after deleting a key from a snapshot and again after changing the original. Appending makes the saved end valid. The [rejection](../tests/fail/map-end.gown) reads at the unchanged end. All four CLI actions must report `E104` before calling the backend.

For partially known maps the [native fixture](../tests/pass/map-partial.gown) reads a caller-supplied key and checks two different lengths. [Compiler tests](../compiler/gownc/tests/maps.rs) distinguish absent keys, keys with unknown values and keys of unknown presence. They cover shared snapshots, exclusive calls, branches, loops and both directions of a merge.

The [compile-time merge test](../compiler/gownc/tests/maps.rs) models two keys with three states each in both maps. For each of 81 input pairs it predicts the length and two lookup results with a Rust dictionary. Using each result as an index into a buffer of exactly that length must fail with `E104`. Increasing the length by one must succeed. The 243 rejected and 243 accepted programs are compiler checks.

The [map runner](../tests/maps.py) builds 125 dictionaries from three literal keys and five states per key. The states cover absence, zero, a positive value and both signed limits. At O0 and O2, the Gown program constructs the left and right inputs in opposite orders. The runner checks all 15,625 comparisons against Python dictionary equality and checks each snapshot against its source. The [equality example](../examples/map-equal.gown) exercises deletion and reinsertion. Only the two input maps allocate storage.

Each pair also goes through `maps.EqualFunc` with the generic `cmp.Less` predicate and a noncapturing function literal that compares negativity. The runner checks 31,250 Boolean results against Python. The [predicate example](../examples/map-predicate.gown) prints arguments to verify left and right order, missing keys, shared aliases and early termination.

For every pair, the runner also compares `maps.Copy` against Python’s dictionary `update`. It checks the resulting size, the presence and value of all three keys and the original source after all 125 destinations. The [merge example](../examples/map-copy.gown) allocates and releases two maps. Four resizes build the inputs and the fifth grows the destination during the merge. The allocator probe fails that specific request in a second run and expects one release of the destination before the trap hook. The unrelated source does not unwind.

The [map snapshot example](../examples/map-clone.gown) exercises an empty map before and after deletion, a stored zero, a non-ASCII key, updates, a move and a discarded result. The allocation probe expects three acquisitions, three resizes and three releases. In the failure run the original map grows through two resizes before the first nonempty clone requests zeroed storage. Refusing that request traps without unwinding.

The [mutation test](../compiler/gownc/tests/mutations.rs) compares both compiler entry points on 4,096 deterministic edits and four long expressions. This fixed set runs under `make test`.

Run `env -u CARGO_MANIFEST_DIR make fuzz` on a Unix host after changing the source registry. The driver builds the library with rustc directly. All standard sources must still be available. [Run 271](https://github.com/tsmvision/gown/actions/runs/53200041969) exposed a dependency on Cargo build variables that normal workspace tests did not exercise.

`make fuzz` builds the compiler library with LLVM SanitizerCoverage and links a [guard recorder](../tests/fuzz/guards.c) into a separate [driver](../tests/fuzz/driver.rs). It requires a rustc LLVM backend supporting the `sancov-module` pass and trace-pc-guard options. The default run starts with 256 single-file fixtures, seven accepted local import graphs and ten rejected graphs. It generates 512 mutations. Each mutation edits one file. Every fourth candidate beginning with the second alternates between a mapped dependency and its entry file. A candidate enters the working corpus when it reaches a previously unobserved guard. Every fourth mutation targets a value or operator in accepted source to exercise later compiler passes. Guard IDs are specific to a build. Hash table iteration and compiler versions can affect which candidates enter the corpus. Counts describe observed execution paths and do not measure the percentage of supported syntax.

The driver checks the same sources in both entry points without executing generated programs. Rejections must match in full, including the source index, related locations and help. Every reported location must lie on a UTF-8 character boundary in the selected source. Byte lengths frame each source independently of its contents.

For every graph with dependencies the driver repeats both checks through an in-memory `PackageLoader`. It enforces unique requests, identical request order and the same acceptance decision as explicit mappings. Source indices and symbol names depend on discovery order, so the driver reorders explicit mappings as needed before comparing full diagnostics or IR. Missing and invalid paths must produce `E101` during discovery. With explicit mappings the checker can encounter a different error first.

Fixed cases cover a missing mutation marker, missing direct and transitive packages, an incomplete declaration, a duplicate import, an invalid path and a cycle. A reversed mapping order tests remapping. The [directory example](../examples/local/discovery.gown) exercises a bundled import inside a discovered package.

A timeout, abnormal exit, inconsistent result or missing instrumentation saves `input.gown`, the ordered import names in `paths.json`, the corresponding `package-N.gown` files and `stderr.txt` in a fresh directory under `target/fuzz/`. Use `python3 tests/fuzz/run.py --replay DIRECTORY` with the reported directory to run the same inputs again. This preserves CRLF, multibyte characters and mapping order. To extend a run, use `python3 tests/fuzz/run.py --seed 2741 --cases 4096`. Add a minimized regression to the fixed suite for each confirmed defect.

Use `make sanitize` with an AddressSanitizer-capable Clang. The runner adds the LLVM `sanitize_address` function attribute, verifies emitted access checks and compares 74 native outputs at O0. Use `make memory` for release counts independently of the sanitizer.

The [test allocator](../tests/memory.c) counts acquisitions, releases and resizes using the same generated IR at both optimization levels. The [cleanup fixture](../tests/pass/cleanup.gown) expects eight acquisitions and eight releases across normal and early returns, transfers, replacement, discarded results and loop exits. The [growth fixture](../examples/buffers.gown) expects one acquisition, one resize and one release. The [byte snapshot](../examples/views.gown) expects two acquisitions, one resize and two releases. The [map fixture](../tests/pass/map-keys.gown) expects two acquisitions, four resizes and two releases. The [JSON example](../examples/json.gown) needs one allocation for its input. The [named result example](../examples/named-results.gown) expects four allocations and four releases across returned, replaced and discarded buffers. The [multiple-result fixture](../tests/pass/results.gown) expects six allocations and six releases across success, error and discard paths. The file example expects two allocations and two releases. [FirstLine](../examples/first-line.gown) expects two of each. The [scanner fixture](../tests/pass/scanner.gown) expects four of each. The [owned record fixture](../tests/pass/owned-record.gown) expects seven of each across field replacement, record replacement, movement and discarded results. Inject a failed first allocation and verify zero acquisitions and releases. A test trap hook exits with code 77 to make that failure observable.

- Mutate line endings, escapes, non-ASCII input, long expressions and nested parentheses. Expect valid output or a located diagnostic. Record aborts and timeouts separately and minimize failures.
- Cross identical and distinct owners with uses before and after mutation, simultaneous and successive calls, branch joins and loops.
- Extend failure injection to file doubles. Count opens and closes by path. Retain independent results from memory error detectors on supported hosts.

## Cross-language benchmarks

`make bench` compares the same two-million-step signed 64-bit recurrence `x = 3*x + i` with wrapping arithmetic. A common native timer calls separately compiled Gown, C, C++ and Rust functions in randomized order at O2. The runner checks every result against Python integer arithmetic modulo 2⁶⁴. Three warmups per implementation precede 15 recorded runs. Each run starts at 42 and returns `2861036538996454506`. The timed loop has no allocation or I/O.

[Reference observations](../tests/bench/reference.json) include all 60 samples and tool versions from a macOS arm64 run. Local reruns write `target/benchmark.json`. The second workload [sorts 10,000 arrays](../tests/bench/sort.gown) of 32 signed integers using insertion sort. All four kernels generate the same sequence in each batch, carry the previous input state into the next batch and accumulate a sum weighted by sorted position. Input generation and checksum computation are part of each timed kernel. No kernel allocates on the heap. Python independently uses `sorted` and checks signed wrapping. Before timing each workload the runner compares all four implementations on zero iterations, one iteration, a negative seed and a large positive seed.

The [sorting observations](../tests/bench/sort-reference.json) record all 60 timed samples, order and versions. The checksum is `684431162646172940`. Local reruns write `target/benchmark-sort.json`. On this macOS arm64 run the median times were 3.108 ms for Gown, 3.106 ms for C, 3.110 ms for C++ and 2.896 ms for Rust. The respective Gown differences were +0.06%, −0.06% and +7.32%. These figures describe this workload and host only.

The [matrix kernel](../tests/bench/matrix.gown) multiplies 5,000 pairs of 8×8 matrices using signed 64-bit wrapping arithmetic and row-major storage. Each output cell contributes its value times its one-based row-major index to the checksum. The timer includes input generation and accumulation. The independent Python calculation transposes the second matrix, computes exact dot products and reduces the final weighted sum to a signed 64-bit value. For seed 42 all implementations returned `-4053430605867311104`.

[Matrix observations](../tests/bench/matrix-reference.json) from one macOS arm64 host include 15 measured samples per implementation after three warmups. The runner writes new samples to `target/benchmark-matrix.json`. `make contracts` checks the input, checksum and run orders and recomputes timing statistics for all ten workloads.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 1.139 | 0.040 | — |
| C | 1.130 | 0.030 | +0.80% |
| C++ | 1.126 | 0.027 | +1.15% |
| Rust | 1.252 | 0.079 | −9.03% |

The three absolute differences fall within the proposed 10% target for this run. Measurements on other hosts remain open. The emitted Gown module must have no allocator references. The optimized IR retained the input loop and integer products.

### Sorted lookup

The [lookup kernel](../tests/bench/lookup.gown) searches a fixed array containing four copies of each integer from −16 to 15. It derives 250,000 keys by taking the signed remainder of the wrapping recurrence modulo 19. Each search contributes twice the first possible insertion index plus one for a match, including the first position in each run of duplicates. The checksum multiplies the previous value by three before adding the contribution. Python counts smaller elements and tests membership independently. All four implementations returned `-475944711392454273` for seed 42.

The [recorded samples](../tests/bench/lookup-reference.json) include array initialization and key generation. Local runs write `target/benchmark-lookup.json`. The optimized Gown IR retained the search loop, loads and bounds check. The Rust midpoint uses a checked lookup with a failure sentinel because the C timer links without the Rust panic runtime.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 2.534 | 0.014 | — |
| C | 2.880 | 0.009 | −12.01% |
| C++ | 2.881 | 0.020 | −12.04% |
| Rust | 2.551 | 0.006 | −0.67% |

On this macOS arm64 host Gown took less time than both C and C++. Both absolute differences exceeded the proposed 10% limit. The difference from Rust was within the limit. These timings cover the fixed-array algorithm only.

### Fixed-array sum

The common timer fills a 4,096-element array with the wrapping recurrence before starting the clock. Each of 4,096 calls to the [sum kernel](../tests/bench/sum.gown) borrows that array and returns its signed 64-bit wrapping sum. The timer accumulates the results with `-fwrapv`. The Python reference sums the array once with exact integers, multiplies by the number of calls and reduces the product to 64 bits. All implementations returned `-7981377345502052352` for seed 42.

[Recorded samples](../tests/bench/sum-reference.json) cover a repeated traversal of the same 32 KiB input on one macOS arm64 host. Local runs write `target/benchmark-sum.json`.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 1.287 | 0.053 | — |
| C | 1.292 | 0.091 | −0.39% |
| C++ | 1.289 | 0.041 | −0.16% |
| Rust | 2.516 | 0.167 | −48.85% |

The absolute differences from C and C++ were within 10%. The difference from Rust exceeded that limit. The optimized assembly retained the array loads in each kernel. Apple Clang 21 processed eight elements per loop iteration in Gown, C and C++. Rust 1.68 with LLVM 15 processed four. The comparison depends on this host and the selected toolchains.

### UTF-8 search

The [text kernel](../tests/bench/text.gown) searches for `λab` in a 90-byte UTF-8 literal. The four implementations check successive byte windows, stopping at the first mismatch within each window. The wrapping recurrence selects a start between zero and the byte length, inclusive. The first match at or after the start contributes its byte offset to the checksum. A miss contributes −1. The preflight checks all 91 start positions against Python `bytes.find`, including partial matches and starts within multibyte characters. The possible results are 22, 61 and −1.

Gown passes the literals by shared reference to a function in the `alloc` profile. The runner checks the optimized module for allocator references because the unoptimized module also contains unused runtime helpers. On this host the optimized code retained the input-dependent search and byte loads. All implementations returned `8858151659821770334` for 100,000 searches with seed 42.

[Recorded samples](../tests/bench/text-reference.json) come from one macOS arm64 host. Local runs write `target/benchmark-text.json`.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 2.278 | 0.009 | — |
| C | 2.219 | 0.008 | +2.66% |
| C++ | 2.227 | 0.018 | +2.29% |
| Rust | 2.242 | 0.007 | +1.61% |

All three absolute differences fell within the 10% target for this run. This test measures byte search over static literals. It excludes string construction and Unicode normalization.

### Buffer allocation and release

Each iteration of the [allocation kernel](../tests/bench/allocate.gown) acquires 128 zeroed signed integers, writes a value at an input-dependent index, reads at the loop index modulo 128, then releases the buffer. The independent Python calculation compares the indices to decide whether the read sees the stored value or zero. All implementations returned `-41085871570218318` for seed 42 after 100,000 iterations.

The [probe](../tests/bench/count.c) runs separately from the timer. The runner inserts counters before zeroed allocation and release calls in a copy of each optimized LLVM module. It checks alternating calls, totals and checksums at zero, one and 100,000 iterations. Each implementation made 100,000 allocation and 100,000 release calls in the full probe. The timed binaries use the original objects. Rust links a static library for its `Vec` runtime. A toolchain that changes the allocator symbols or eliminates the calls will fail the probe and needs separate inspection.

[Recorded samples](../tests/bench/allocate-reference.json) cover one macOS arm64 host. Local runs write `target/benchmark-allocate.json`.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 2.880 | 0.007 | — |
| C | 2.890 | 0.009 | −0.35% |
| C++ | 2.885 | 0.012 | −0.17% |
| Rust | 2.934 | 0.010 | −1.84% |

All three absolute differences fell within 10% for this run. These counts describe calls to the allocators. The operating system can reuse memory across calls.

### Borrowed C records

The [record kernel](../tests/bench/record.gown) reads the three fields of a shared `Packet`. The [C header](../tests/platform/mixed.h) checks offsets 0, 8 and 16 and a 24-byte stride. Before timing, the common caller constructs 256 records from signed recurrence values. Each record stores the low 32 bits, the whole signed value and the high 32 bits. The caller cycles through these records for one million calls across a C ABI boundary.

The kernel multiplies the first field by three and adds the last, wrapping at 32 bits. It widens the unsigned result before adding the signed middle field. The optimized Gown IR retained three loads and a zero extension. Python derives the fields by division and checks the ordered accumulation. The preflight includes negative values, unsigned carry and a pass across the end of the record array. All implementations returned `-6810760605019663011` for seed 42.

[Recorded samples](../tests/bench/record-reference.json) cover the caller loop, individual calls and checksum on one macOS arm64 host. Local runs write `target/benchmark-record.json`.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 1.078 | 0.006 | — |
| C | 1.076 | 0.003 | +0.19% |
| C++ | 1.077 | 0.004 | +0.09% |
| Rust | 1.077 | 0.005 | +0.09% |

All three absolute differences were within the 10% target on this host. The inputs remain owned by the C caller throughout the run.

### Guarded writes

The [counter kernel](../tests/bench/guard.gown) takes the signed remainder modulo 97 before each step of the wrapping recurrence. Two range checks guard a read from a 64-element array. Each counter can reach 4,096. Only a successful increment adds the updated count to the rolling checksum. The optimized Gown IR retains the remainder, conditional load and conditional store.

The preflight exercises all 193 possible initial indices and a sequence starting at the signed minimum. Python counts occurrences of every key without a cap, then credits only the first 4,096 visits to each valid index. For seed 42 all implementations returned `9132153006560513886` over one million steps.

[Recorded samples](../tests/bench/guard-reference.json) include array initialization and input generation on one macOS arm64 host. Local runs write `target/benchmark-guard.json`.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 4.069 | 0.053 | — |
| C | 4.095 | 0.089 | −0.63% |
| C++ | 4.136 | 0.047 | −1.62% |
| Rust | 4.054 | 0.036 | +0.37% |

All three absolute differences were within the 10% target for this workload on this host.

### Subrange copies

The [Gown kernel](../tests/bench/window.gown) allocates two zeroed arrays of 512 signed integers and initializes every other source element from the seed. Each of 250,000 iterations selects a source offset and a width between 0 and 256 from the wrapping recurrence. The destination offset cycles from 0 through 256. The checksum includes the transfer count, a destination element that may retain an earlier value and the entire final destination. Python uses slice assignment and exact arithmetic with explicit wrapping. Extra cases cover an empty copy, a full copy ending at the last source element, both signs and a pass across the destination wrap.

[The C and C++ kernels](../tests/bench/window.c) call `memcpy` and the [Rust kernel](../tests/bench/window.rs) uses `copy_from_slice`. Optimized Gown IR contains a variable-length `llvm.memcpy`. In a separate instrumented build [the counter](../tests/bench/count.c) observed two acquisitions before either release and exactly two releases per invocation for every implementation at 0, 1 and 250,000 transfers. Each buffer occupies 4,096 bytes. The Gown [compiler test](../compiler/gownc/tests/copy.rs) also rejects an overlapping source and destination before emission.

All four checksums were `-5135931415858928417` for seed 42. [Timings](../tests/bench/window-reference.json) include allocation, initialization and final cleanup on one macOS arm64 host. Each median uses 15 measured samples after three warmups. Local runs write `target/benchmark-window.json`.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 5.349 | 0.104 | — |
| C | 5.325 | 0.051 | +0.45% |
| C++ | 5.338 | 0.042 | +0.21% |
| Rust | 5.361 | 0.067 | −0.22% |

All absolute differences were within the 10% target for this workload on this host. The differences were smaller than the interquartile ranges.

### Word encoding and decoding

The [Gown workload](../tests/bench/words.gown) writes a 32-bit word to a 512-byte packet in alternating byte orders. It reads a word in the opposite order at an independently advancing offset. The 509 legal starting positions include unaligned offsets, partial overlaps and the final four bytes. Each implementation includes every byte of the final packet in its checksum. The [C and C++ implementations](../tests/bench/words.c) use byte shifts and the [Rust implementation](../tests/bench/words.rs) uses native byte conversions.

The [runner](../tests/bench/run.py) compares all outputs against Python's `to_bytes` and `from_bytes`. Preflight cases cover both ends of the signed range, the high bit of the word, offset 508 and a complete pass through the packet. For zero, one and 250,000 iterations the separate allocation probe observed one acquisition and one release per call in all four languages. At seed 42 and 250,000 iterations the checksum is `-7359342544536105044`.

The [recorded measurements](../tests/bench/words-reference.json) include allocation, encoding, decoding, the checksum and cleanup. Medians use 15 runs after three warmups on one macOS arm64 host. Local reruns write `target/benchmark-words.json`.

| Implementation | Median (ms) | Interquartile range (ms) | Gown time relative to baseline |
|---|---:|---:|---:|
| Gown | 0.505 | 0.007 | — |
| C | 0.514 | 0.003 | −1.75% |
| C++ | 0.515 | 0.005 | −1.94% |
| Rust | 0.482 | 0.003 | +4.77% |

All three absolute differences were within 10% for this workload on this host.

### Peak resident memory

On macOS and Linux, `make bench` measures peak resident set size in five fresh processes for each implementation and workload. Each process runs one variant and checks its result through the Python runner. The [native harness](../tests/bench/measure.c) rejects multiple variants with `--peak-rss`, reads `getrusage(RUSAGE_SELF)` after execution and reports bytes. It uses the macOS value directly and multiplies the Linux value by 1,024. Timing samples come from separate runs.

The [220 observations](../tests/bench/rss-reference.json) on one macOS arm64 host include process startup, linked code, the harness and inputs. The median peaks below are in KiB. These process totals cannot isolate the cost of an individual allocation. The [buffer probe](#buffer-allocation-and-release) measures allocation calls separately.

| Workload | Gown | C | C++ | Rust |
|---|---:|---:|---:|---:|
| Arithmetic | 1,408 | 1,408 | 1,408 | 1,408 |
| Sorting | 1,392 | 1,392 | 1,392 | 1,392 |
| Matrix | 1,408 | 1,408 | 1,408 | 1,408 |
| Lookup | 1,408 | 1,408 | 1,408 | 1,408 |
| Array sum | 1,408 | 1,408 | 1,408 | 1,408 |
| Text | 1,408 | 1,408 | 1,408 | 1,408 |
| Allocation | 1,456 | 1,456 | 1,456 | 1,472 |
| Record | 1,408 | 1,408 | 1,408 | 1,408 |
| Guarded writes | 1,408 | 1,408 | 1,408 | 1,408 |
| Subrange copies | 1,456 | 1,440 | 1,440 | 1,488 |
| 32-bit byte order | 1,408 | 1,408 | 1,408 | 1,424 |

Local reruns write `target/benchmark-rss.json` on supported hosts. `make contracts` checks each recorded input, checksum, sample count and median. Linux measurements and an independent second host remain open.

## Benchmark plan

The small examples check correctness. Avoid timing constant expressions or console output as a language comparison.

1. Match algorithms, widths, sizes, initial data and errors with C, C++ and Rust. Keep Go as a separate reference.
2. Compare results or checksums first. Exclude setup, output and compilation from the timed work. Check generated code for constant folding that removes the workload.
3. Record the host, OS, compiler versions, optimization levels, CPU options, linking and repetition count. Warm up, vary run order and repeat. Record medians, dispersion, peak memory and allocations separately.
4. Report `100 × (Gown median / baseline median − 1)` for each baseline. A positive value means Gown took longer. Judge the proposed 10% goal by absolute differences per workload and baseline. Preserve signed values and raw data even for faster runs.

Suggested columns are workload, size, language, toolchain, options, environment, runs, median, interquartile range, allocations, checksum and relative change. Collect other workload results separately.

## Dynamic map checks

The [record ownership probe](../tests/pass/map-records.gown) allocates a path and a byte buffer for each of three records. The dynamic key and the table bring the total to eight. Taking a record and reinserting it under a literal key must reuse both of its allocations.

[File input](../examples/names.gown) counts three distinct names and groups six buffers. Verify totals and individual names independently of iteration order. The [growth case](../tests/pass/map-growth.gown) gives 65 different integer keys the same fingerprint. Check replacement, deletion twice, last-slot relocation, removal, reuse and a failed expansion. The [record case](../tests/pass/map-records.gown) discards an owning result. Run the [key copy](../tests/pass/map-owned-key.gown), [Go copy case](../tests/pass/go-map-copy.gown) and [scalar keys](../tests/pass/map-numeric.gown) at O0 and O2. Check balanced acquisition and release with the external allocator. [Compiler cases](../compiler/gownc/tests/dynamic_maps.rs) require matching errors before emission.

## Generic records and methods

Run [queue cases](../compiler/gownc/tests/generic_records.rs) with both dependency orders and an import alias. Verify one method definition per argument. Check the upstream integer rotations with lengths 1, 2, 3, 5, 8, 13 and 21. [The buffer queue](../examples/queue.gown) removes three entries, wraps, grows from eight to sixteen and leaves one buffer queued for cleanup. Check the sum of 3 through 11 and the missing result. At O0 and O2 require 16 balanced allocations for this case, 11 for the integer rotations and 11 for [nested clones](../examples/generic-records.gown). Add the queue graph to mapped fuzz inputs.

## Interface and stream checks

The [compiler tests](../compiler/gownc/tests/interfaces.rs) compare method permissions, aliases, returned loans and private methods across packages. The [shared label](../examples/interfaces.gown) has one allocation. The [two stream implementations](../examples/streams.gown) and [upstream cases](../tests/pass/go-copy-buffer.gown) each require two strings and a scratch buffer. Count all releases at O0 and O2. The two streams deliver bytes 65, 66 and 67. Expect a total of 198 even when the last read also reports an error. Check each failure through all four CLI commands before generating executable output.

## Reproducible local modules

[Module tests](../tests/modules.py) copy the [same sources](../examples/shop/gown.mod) to two clean paths. Check byte-identical IR, native execution, build output, shared initialization and an unpinned override on every desktop host. Reject malformed manifests, differing requirements, duplicate declarations, cycles, invalid paths and escaped borrows on all four commands. Unix jobs also reject a source symlink. Verify that no failed command emits IR or invokes the linker. The [compiler tests](../compiler/gownc/tests/modules.rs) cover separate EOF markers, shared generic domains, duplicate methods and initializer order.

The [installation suite](../tests/installed.py) starts from the packaged shop at two paths with spaces. An invalid unversioned file competes with the required price source. Compare IR exactly, check one price initializer and run the native program at both paths. Run `gown test examples/shop` to serve [a quote](../examples/shop/quote_test.gown) on an ephemeral loopback port. The parsed extra charge of 16 and the two items priced at 13 must produce 42. Require a completed shutdown with zero active requests. Remove the pin and then introduce a cycle. For each, compare the first source location across `check`, `emit-llvm`, `run`, `build` and `test`. Preserve the previous executable byte for byte, leave a new destination absent and reproduce the original IR after repair.

## Formatter and test runner

[Tool checks](../tests/tooling.py) copy the multi-file shop into a disposable directory. Compare IR and program output before and after formatting. Require a byte-identical second pass and reject malformed source before replacing any file. Run the [worker and collection tests](../examples/checks/check_test.gown) together and select the worker alone. Verify failure coordinates, time out a blocked case and still run the next case. Include invalid signatures, moved values and an escaping test state. [Compiler tests](../compiler/gownc/tests/tooling.rs) exercise token boundaries and test discovery. See the [CLI examples](language.md#formatting-and-testing).

## File output and path checks

[Stream tests](../tests/streams.py) run the [copy program](../examples/copy-file.gown) in a disposable directory. Use a binary fixture exceeding two copy buffers, UTF-8 text and an empty file in sequence. Check truncation, literal bytes, spaces in filenames, missing files and invalid permissions. The [write probe](../tests/write_probe.c) observes actual writes, injects short writes and close errors and counts exactly three closes for three acquired streams at O0 and O2. Seven rejected programs must fail all four commands with matching diagnostics and no output. Run the [path table](../tests/data/streams/path_test.gown) through the native Gown test command.

## Structured JSON checks

[Validation](../tests/structured.py) compiles the [two-package converter](../examples/convert/main.gown) and distinguishes missing and invalid fields through wrapped errors. Check the exact bytes of nested records, minimum and maximum integers, escaped text and sorted map keys. Require typed failures to preserve the old destination and an unrelated error to leave a previously matched target intact. Reject eleven invalid programs on four commands. At O0 and O2 run every truncated prefix of the record through the [allocation harness](../tests/memory.c) and check the unchanged original bytes and balanced releases.

## TCP checks

The [TCP suite](../tests/tcp.py) uses only an ephemeral IPv4 loopback port. Run the framed exchange, [deadline and cancellation cases](../tests/data/net/deadlines.gown), [131089-byte transfer](../tests/data/net/large.gown) and [repeated worker transfers](../tests/data/net/close.gown) three times each with native tasks and a single pooled worker. Check all bytes, read EOF, deadline clearing, cancellation and bounded completion. Force 73-byte sends for the counted fixture and require [matching opens and closes](../tests/net_probe.c) at O0 and O2. The large transfer owns three descriptors. The 24 serial exchanges own 49, including the listener. The live set must end empty after explicit, deferred and implicit cleanup. The OS may reuse previously closed numbers. Use a dedicated function for deferred close. Check twelve invalid programs, including a nested cleanup declaration, under all four compiler actions without a linker or output artifact.

## HTTP services

[Service checks](../tests/service.py) compare a recorder and an ephemeral loopback GET, then exercise concurrent requests, malformed headers, a full header buffer, a response beyond the body limit, cancellation during a pending client read and shutdown during two incomplete requests. Run both programs three times in each task mode with one pooled worker. The [counting probe](../tests/http_probe.c) waits for every worker to exit. Check a split five-byte reply and an otherwise identical reply cut off after two bytes. Require `io.ErrUnexpectedEOF` with no status, type or partial body for the latter. Require 20 tasks completed, 42 successful handles closed and zero live external allocations at O0 and O2. The rejection suite covers five additional programs on four commands. The shared suite rejects an [escaping writer](../tests/fail/writer-escape.gown) and a [request captured beyond the handler](../tests/fail/request-escape.gown) with `E207`.

## Generated header checks

The [desktop suite](../tests/desktop.py) compares declarations from a package directory and a single source file, then runs the [C11 caller](../examples/native/caller.c) and the [C++17 caller](../examples/native/caller.cpp) through the same generated header and LLVM module. The latter includes the header twice. Repeat both caller builds from the [installed archive](../tests/installed.py) with no checkout. Verify both directions, offsets, adjacent records, callbacks, arrays and exact allocator pairing at O0 and O2. Five rejection cases cover record visibility, narrowing, callback escape, an overlapping field loan and an escaping raw pointer. Compare the complete diagnostics of check, emit-header, emit-llvm, build and run before linking. The [Rust tests](../compiler/gownc/tests/header.rs) also cover integer widths, visibility, keywords and unsupported by-value layouts.

## Diagnostic and debug checks

[The bundled source regression](../tests/bundled_diagnostics.py) runs under `make smoke`. In an isolated copy under `target`, rebuild the driver offline after placing a syntax, type or borrow error in the second embed fragment. Expect E002 on line 2, E102 on line 4 and E201 on line 5, with the borrow and last use on lines 4 and 6. Require the original toolchain path in text and JSON across check, emit-llvm, build and run. Each action must fail with empty standard output and leave no executable. Repeat with an error in `os/env.gown` imported through `io/ioutil`, a borrow conflict inside `bufio/writer.gown` and both load-on-demand HTTP sources. All seven failures must identify the original library file in both formats on all four actions. The HTTP calls only trigger compilation. [Local package tests](../compiler/gownc/tests/local_packages.rs) also check that an invalid argument and a profile rejection retain the caller’s loader index. [Catalog unit tests](../compiler/gownc/src/stdlib.rs) cover UTF-8, the inserted newline, a missing final newline and profile-specific fragments.

Use the [desktop test](../tests/desktop.py) to compare a UTF-8 move diagnostic in a second CRLF file with output from check, emit-llvm, emit-header, doc, build and run. Require identical JSON locations, message, help and transfer note, with no build output. Inspect a valid package with public and private members, run the debug executable and trace the native call to `AddOne` through the assembly file and line directives. Verify that the source is `caller.gown` line 3. The [compiler tests](../compiler/gownc/tests/developer.rs) check declaration filtering, path escaping, source origins and the common rejection path.

## Release workload

The [desktop job](../.github/workflows/desktop.yml) checks out the tagged 0.21.0 compiler under its own workspace and builds it offline with the same Rust toolchain as the candidate. Both compilers emit pooled code from the same [Gown source](../tests/stress/load.gown) with the external allocator. Clang uses O2 and the matching socket and task implementations. The [probe](../tests/stress/probe.c) and application inputs stay fixed.

The [runner](../tests/desktop.py) starts a fresh process with one pooled worker per trial. It alternates build order, discards one warmup for each build, and prints all raw samples plus the median of three measured trials. The four median columns are process CPU time in microseconds, peak resident memory in bytes, successful fresh allocations and executable bytes. Windows uses peak working set and process times. Unix uses getrusage with the appropriate resident set units. The measurements include the probe. Executable size includes its code. Compare revisions on the same host. A short Windows measurement can round down to zero CPU time.

1. Seed 713 chooses one of two waiting workers for each of 4096 channel round trips. The driver records the index, worker and value after each reply. Compare every line with the generated schedule. This trace records observable rendezvous order. It cannot reconstruct kernel thread timing.
2. Read a canonical JSON file containing the integers 0 through 199999. Decode, encode and write a new file. Check exact output bytes.
3. Serve 64 loopback requests and observe 64 canceled client operations. Shut down, wait for all tasks and require equal successful acquisition and release totals. Each attempt to resize an existing allocation counts toward attempts only.
4. In separate processes inject the first allocation failure in each phase. Only the expected allocation trap after injection may exit with status 77. A timeout, signal, incorrect stage, stale output, unbalanced ownership or diagnostic disagreement fails the job.

### Stored samples

The archive's `manifest.json` includes a `workload` section. The [probe](../tests/stress/probe.c) checks that fresh allocation and release totals agree before leaving each of the channel, JSON and HTTP phases. Each sample records their allocation counts, attempts, releases, process CPU, peak resident memory, threads and executable size. Each output must match the reference bytes before its digest is recorded. The [validator](../scripts/workload.py) checks the baseline revision, target, candidate revision, alternating order, both warmups, six measured samples, output digests and all three failure stages. The packager and the independent archive check both require the report. The latter recomputes medians for `evidence.json`. [Archive tests](../tests/release_archive.py) corrupt ten individual properties and require rejection even with a fresh archive checksum.

### Initial observations on the three hosts

[Run 206](https://github.com/tsmvision/gown/actions/runs/53085396758) compared `70eb4d2` with [Gown v0.21.0](https://github.com/tsmvision/gown/commit/c213a35a38c0050dbd76e58ee3b7999b692fc3ec). These are medians of three trials after warmup, before adding phase counts. Each pair shows baseline followed by candidate. All measured allocations were released. The two Unix jobs each passed 182 AddressSanitizer cases.

| Desktop log and compiler | CPU (µs) | Peak memory (bytes) | Fresh allocations | Executable (bytes) |
|---|---|---|---|---|
| [Windows x64](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164384485823), Clang 20.1.8 | 78,125 → 109,375 | 9,539,584 → 9,547,776 | 1,170 → 1,234 | 206,848 → 214,528 |
| [Ubuntu x64](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164384486152), Clang 18.1.3 | 70,886 → 70,337 | 29,966,336 → 29,966,336 | 1,170 → 1,234 | 71,752 → 79,984 |
| [macOS arm64](https://github.com/tsmvision/gown/actions/runs/53085396758/job/164384486086), Apple Clang 21.0.0 | 145,678 → 116,757 | 6,455,296 → 6,422,528 | 1,173 → 1,235 | 89,640 → 90,536 |

The Windows median increased by two ticks of 15,625 µs. The candidate allocated more on every host. In [run 214 on Windows](https://github.com/tsmvision/gown/actions/runs/53088264972/job/164393614164), the first measured trial used 5 allocations for channels and 3 for JSON on both builds. HTTP used 1,162 on the baseline and 1,226 on the candidate. Each of 64 successful responses created an owned status string. [Response assembly](../src/net/http/transport.gown) now borrows the fixed `OK` phrase for 200, retaining the existing status lookup for other general responses. Compare the phase counts on the release revision. Require the same wire bytes for the successful file, redirects and error responses. Runner load, timer resolution and process peak accounting limit comparisons. A three-sample observation cannot establish general performance parity.

The fuzz driver also compares header generation and debug emission with the normal checker on each input. Valid main programs exercise the documentation reader. Seeds include sockets, HTTP, file copying, structured data and the combined workload. Preserve a failing seed and reduce it before accepting a release.

## Clean installation

On the release push [packaging](../scripts/package.py) builds the release binary from a clean revision, writes a machine-readable manifest, and saves a tar archive and SHA-256 checksum. Each [installation job](../tests/installed.py) uses an independent workspace without a repository checkout. The checker and the earlier 0.21.0 compiler travel beside the archive as CI fixtures. Distribute only the archive and checksum.

Check the digest, architecture, version, revision, offline links, runtime and Go notices. Compare the [CLI contract](cli.md) with Go 1.27.5. Require `gown version` to include the host and work without Clang. Require global `-v`, `-V` and `--version` to report an unknown flag and usage on standard error, leave standard output empty and exit with status 2. Check the help and usage of every command in the source tree and each installed bundle. Compare the archive name, manifest, `VERSION`, manual, library stamp and the [standard package inventory](standard-library.md). Reject a changed prefix, added component, dropped component, extra whitespace and an unexpected argument to `version`. The package selection flag `--package-version` still uses local package versions. Run formatting, Gown tests, a native build and its output with spaces in all paths. Start with the tagged 0.21.0 compiler, install alongside it, reject an incomplete or inconsistent second extraction and retest both the first extraction and the older compiler. Require distinct errors for missing Clang, an unresolved native symbol and incompatible packages. Main can reuse release results only after all three desktop checks and all three installation jobs pass on the same SHA.

## Compatibility cases

The [matrix](compatibility.md) names a program and a rejection for each topic. The [Rust test](../compiler/gownc/tests/compatibility.rs) checks the published grammar against the manual, requires an example group for every production, and compares the error index with the stable diagnostic list. Each positive example passes validation and emits IR. Its negative partner must return the listed diagnostic with identical details from validation and emission. The desktop CLI suite independently checks that a failure never creates an executable.

## Installed consumers

Verify the six [earlier consumers](migration.md#earlier-consumers) on all three fresh runners. Each source must match the SHA-256 of its tagged version after converting CRLF to LF. Compile the archived Gown examples with the installed CLI and run the resulting binaries independently. Recreate the C header before compiling the original C caller. Exercise both successful conversion and rejection of a missing required field without changing the previous output. A mismatch blocks a release.

For the [1.0.0 consumer](../examples/channel-transfer.gown), the installed CLI must build an unmodified sender and worker. Require `65` followed by `0` on separate lines. Run [the invalid sender](../tests/fail/channel-moved.gown) with `--diagnostics json` through `check`, `emit-llvm`, `build` and `run`. Require the same E204 at line 7, column 10, a related location on the send at line 6 and a nonempty suggestion. Supply a missing native linker and verify that compilation stops first. Check for no standard output or executable.

The [archive regression](../tests/release_archive.py) builds three synthetic archives inside the project. The test calls the real preparation and verification functions and requires seven files and matching notes. It rejects a changed upstream commit, old stamp, empty compiler, stale manuals or examples, mismatched measurement, changed run ID, edited notes and invalid checksum. The placeholders never execute. The hosted jobs verify the actual installations separately.

## Distribution checks

Each clean runner rejects a truncated archive before extraction and confirms that earlier programs still run. The [qualification job](../.github/workflows/desktop.yml) starts after all six build and installation jobs pass. The [release tool](../scripts/release.py) checks all three archived manifests, matching version, Gown source revision, upstream Go source manifest, CPU, OS and SHA-256 digests. It compares both manual formats, the consumer list, the C++ caller and the shop test with the checkout, normalizing CRLF to LF. Every compiler must be present and nonempty. It retains the three original archive files, three checksum files, an evidence report and the generated notes together. The report names the Gown revision, upstream commit and tree, exact workflow run, host toolchains, raw samples and medians. Reuse requires successful qualification as well as the six host jobs.

[Offline documentation](../scripts/package.py) keeps links to included files local. Rebase the copy of `INSTALL.md` at the archive root. Link source-only references to the exact Gown commit. Reject missing files, references outside the repository and stale development labels. The [installation check](../tests/installed.py) follows local links throughout the included Markdown and HTML manuals and runs the [migration examples](migration.md#from-gown-100-to-go1275).

Only the final [version tag workflow](../.github/workflows/publish.yml) may publish. [Publication tests](../tests/ci_reuse.py) require `tsmvision/gown`, `refs/tags/go1.27.5` and an annotated tag whose direct target matches `main` and the tested commit. Reject a lightweight tag, nested tag, stale revision, incorrect repository or version, a release branch push and a main push. The publisher repeats the reference checks after download and requires the complete release branch run on that revision. It regenerates the notes, including absolute links to files in the tagged tree, and compares their full contents. It downloads the exact qualified files, compares manifests and digests again, and publishes seven assets with the generated notes. It checks the digests on GitHub after upload. Earlier tags remain annotated source milestones.
