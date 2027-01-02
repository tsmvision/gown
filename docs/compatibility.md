# Gown support and compatibility

The [language specification](language.md), [ownership rules](memory-model.md), [English manual](gown-one-page.md) and [installation guide](install.md) define the supported subset. A production admits a syntactic shape. The checker still enforces types, package access, ownership, profile and target rules. The compatibility claim applies to Gown programs. Go is an implementation source and a guide for familiar spellings.

## Supported behavior in go1.27.5

Items in the [work list](go-implementation-plan.md) refer to the pinned [Go source](go-language-plan.md#source-verification). The links in the first column identify a starting point for comparison. The following examples cover a specific behavior within an item. They do not establish completion of the whole item. See the [live record](go-release-progress.md) for the latest verified revision and pending jobs.

**Supported** denotes existing Gown behavior covered by the published contract. **Adapted** identifies Gown-specific behavior or a change to an upstream implementation. **Deferred** means there is no support claim in this release. The [desktop suite](../tests/desktop.py) must run and build each positive case and reject its counterpart through four commands. The [matrix test](../tests/support_matrix.py) compares paths, diagnostic codes and first error lines to the executable suite. Separate checks cover [installed applications](testing.md#reproducible-local-modules), [C and C++](testing.md#generated-header-checks), [workload measurements](testing.md#stored-samples) and [publication](testing.md#distribution-checks).

| Item | Status | Observable behavior | Desktop program | Rejection | First error |
|---|---|---|---|---|---|
| [03](https://github.com/golang/go/blob/go1.27.5/src/io/multi.go) | Adapted | Return the final byte with EOF and retain each input loan | [go-multi](../tests/pass/go-multi.gown) | [multi-source](../tests/fail/multi-source.gown) | E201 at 9 |
| [06](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/internal/escape/expr.go) | Supported | Read through a shared loan, mutate after last use and preserve element views | [borrowing](../examples/borrowing.gown) | [view](../tests/fail/view.gown) | E201 at 5 |
| [08](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/internal/walk/stmt.go) | Adapted | Run deferred work in reverse order and prevent an invalid owner reuse | [defer](../examples/defer.gown) | [defer-owner](../tests/fail/defer-owner.gown) | E204 at 8 |
| [09](https://github.com/golang/go/blob/go1.27.5/src/unsafe/unsafe.go) | Adapted | Read and update bounded integer storage inside an unsafe block | [raw-word](../tests/pass/raw-word.gown) | [raw-outside](../tests/fail/raw-outside.gown) | E304 at 8 |
| [10](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/internal/walk/convert.go) | Supported | Preserve integer widths and reject static narrowing overflow | [widths](../examples/widths.gown) | [signed-width](../tests/fail/signed-width.gown) | E105 at 5 |
| [11](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/internal/types/size.go) | Adapted | Query a native layout and respect private fields | [native-layout](../tests/pass/native-layout.gown) | [native-layout-private](../tests/fail/native-layout-private.gown) | E301 at 7 |
| [13](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/internal/syntax/scanner.go) | Adapted | Check decimal separators and line endings | [go-tokens](../tests/pass/go-tokens.gown) | [number-separator](../tests/fail/number-separator.gown) | E001 at 4 |
| [14](https://github.com/golang/go/blob/go1.27.5/src/internal/types/testdata/spec/structLits.go) | Adapted | Initialize a promoted field without overwriting its parent | [promoted](../tests/pass/promoted.gown) | [promoted-parent](../tests/fail/promoted-parent.gown) | E101 at 7 |
| [15](https://github.com/golang/go/blob/go1.27.5/src/internal/types/testdata/spec/methods.go) | Adapted | Apply a constrained method and enforce the receiver loan | [generic-method](../tests/pass/generic-method.gown) | [method-borrow](../tests/fail/method-borrow.gown) | E203 at 9 |
| [16](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/internal/types2/call.go) | Adapted | Call a borrowed interface receiver and reject an overlapping mutable use | [interfaces](../examples/interfaces.gown) | [interface-overlap](../tests/fail/interface-overlap.gown) | E201 at 9 |
| [17](https://github.com/golang/go/blob/go1.27.5/src/runtime/chan.go) | Adapted | Move an owned buffer through a channel and reject a read by its old owner | [channel-transfer](../examples/channel-transfer.gown) | [channel-moved](../tests/fail/channel-moved.gown) | E204 at 7 |
| [18](https://github.com/golang/go/blob/go1.27.5/src/runtime/select.go) | Adapted | Track a possible send across a select join | [select](../examples/select.gown) | [select-moved](../tests/fail/select-moved.gown) | E204 at 11 |
| [19](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/internal/escape/escape.go) | Adapted | Transfer an owner to a worker and reject capture of a borrow | [joined-capture](../tests/pass/joined-capture.gown) | [capture-borrow](../tests/fail/capture-borrow.gown) | E207 at 6 |
| [21](https://github.com/golang/go/blob/go1.27.5/src/unicode/tables.go) | Adapted | Use existing Unicode predicates on valid inputs with the current Gown types | [go-unicode](../tests/pass/go-unicode.gown) | [unicode-string](../tests/fail/unicode-string.gown) | E102 at 6 |
| [22](https://github.com/golang/go/blob/go1.27.5/src/runtime/slice.go) | Adapted | Move owners into initialized collection slots and reject a vacant read | [owners](../examples/owners.gown) | [owner-hole](../tests/fail/owner-hole.gown) | E209 at 8 |
| [23](https://github.com/golang/go/blob/go1.27.5/src/io/io.go) | Adapted | Preserve byte counts and prevent writes through a live source loan | [go-io-readers](../tests/pass/go-io-readers.gown) | [io-read-all](../tests/fail/io-read-all.gown) | E201 at 8 |
| [24](https://github.com/golang/go/blob/go1.27.5/src/os/file.go) | Supported | Distinguish permission and missing-file errors including wrapped causes | [go-os-errors](../tests/pass/go-os-errors.gown) | [os-permission](../tests/fail/os-permission.gown) | E102 at 6 |
| [25](https://github.com/golang/go/blob/go1.27.5/src/internal/strconv/atoi.go) | Adapted | Check [integer formatting](https://github.com/golang/go/blob/go1.27.5/src/internal/strconv/itoa.go) and reject reuse of the moved variadic slice | [go-fmt](../tests/pass/go-fmt.gown) | [fmt-moved](../tests/fail/fmt-moved.gown) | E204 at 8 |
| [26](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/decode.go) | Adapted | Read [nested multipart data](https://github.com/golang/go/blob/go1.27.5/src/mime/multipart/multipart.go) and reject reuse of a moved reader | [go-multipart](../tests/pass/go-multipart.gown) | [multipart-moved](../tests/fail/multipart-moved.gown) | E204 at 8 |
| [27](https://github.com/golang/go/blob/go1.27.5/src/net/http/server.go) | Adapted | Read a route parameter inside the handler and reject request capture | [http](../examples/http.gown) | [request-escape](../tests/fail/request-escape.gown) | E207 at 6 |

### Language boundaries

Generic methods and field selectors in composite literals have [pinned method](https://github.com/golang/go/blob/go1.27.5/src/internal/types/testdata/spec/methods.go) and [literal cases](https://github.com/golang/go/blob/go1.27.5/src/internal/types/testdata/spec/structLits.go). [Item 14](../tests/pass/promoted.gown) tests promoted keys. [Item 15](../tests/pass/generic-method.gown) tests scalar type arguments on concrete methods. [Item 09](language.md#scoped-raw-access) allows immediate dereferencing of integer storage inside a local safety boundary. [Item 10](language.md#raw-byte-offsets) checks an aligned element inside fixed storage. [Item 11](language.md#native-layout-queries) compares native sizes and offsets with C. Allocator integration has separate checks in item 12. An existing generic function, a nested value or a C import alone demonstrates none of these new cases.

### Go 1.27 package changes

The [Go 1.27 API file](https://github.com/golang/go/blob/go1.27.5/api/go1.27.txt) contains 317 lines in 24 package paths. Rows can describe several aspects of one declaration. These totals measure the review input. Acceptance is based on executed Gown behavior. Check [patch changes](https://go.dev/doc/devel/release#go1.27.0) separately because a behavior fix may leave the API unchanged.

| Go packages | API lines | Review or deferral |
|---|---|---|
| `bytes` `strings` | 2 | Review `CutLast` in item 21. Define the ownership of both results before exposing this operation. |
| `unicode` | 16 | Review Unicode 17.0.0 and its new tables in item 21. The existing character cases use earlier data. |
| `encoding/json` `encoding/json/jsontext` `encoding/json/v2` | 179 | Test Gown decoding in item 26. The new JSON option sets, streaming tokens and v2 API remain deferred. |
| `net/http` `net/http/httptest` `net/url` | 7 | Review header limits and cancellation in item 27. Broader server settings, test servers and URL clone operations remain deferred. |
| `database/sql` `database/sql/driver` | 8 | The test driver remains experimental. Column scanner and conversion APIs are deferred. |
| `go/constant` `go/scanner` `go/token` `go/types` | 12 | Use compiler behavior as a reference for items 13–16. The exported Go analysis packages are deferred. |
| `hash/maphash` `math/big` `math/rand/v2` | 16 | Review collection behavior in item 22. Public hasher interfaces, extended rounding and the generic random method are deferred. |
| `testing/synctest` `uuid` | 14 | Use the Gown scheduler tests in item 20. Virtual sleep and a public UUID package are deferred. |
| `crypto` `crypto/mldsa` `crypto/tls` `crypto/x509` | 63 | No support claim for these API changes. These packages are outside the current native application and loopback workload. |

### Reproduce the first stage

Run the [source checks](testing.md#stable-go-source-verification) and `python3 -B tests/support_matrix.py`. Inspect [the installed consumer](testing.md#installed-consumers) on all three hosts. It prints `65` and `0`. Its invalid counterpart reports E204 at 7:10 and the send on line 6. [The multi-reader](testing.md#current-multireader-eof-behavior) must print `ok` with single-call counts and exact EOF behavior. Compare the final results with the published baseline and record the hosted SHA before accepting the stage.

## Published Gown 1.0 baseline

The rest of this document describes the 1.0 feature freeze.

## Support decisions

| Area | Supported for go1.27.5 | Experimental or deferred |
|---|---|---|
| Files and packages | Package declarations, grouped imports, aliases, uppercase exports, dependency-first initialization, exact local requirements and explicit mappings | Deferred remote fetching, global caches, workspace overrides, broad version selection and general package variables |
| Values | Fixed-width integers, real scalars, Booleans, UTF-8 source, byte strings, constants, named records, arrays, buffers, maps and supported field tags | Deferred float fields, arbitrary recursive types, inferred untyped globals, arbitrary nested collections and new primitive types |
| Control flow | [Compound assignment](testing.md#go-101-compound-assignments), checked expressions, loops, range, switch, multiple results, named results and cleanup on return | Deferred goto, fallthrough, general short redeclarations, arbitrary expression statements and panic recovery |
| Types and calls | Signatures infer shared and mutable borrowing, receivers, constrained functions, records, methods, synchronous bound methods and callbacks, borrowed interfaces and checked result origins | Deferred explicit lifetime parameters, unconstrained dynamic values, unrestricted generic bodies, standalone function prototypes outside C and general escaping closures |
| Ownership | Moves, read and exclusive loans, last use, owner slots, explicit copies, deferred calls and deterministic cleanup | Deferred implicit aliasing of owners, user-defined copy hooks and general destructuring |
| Concurrency | Transferable messages, directions, range, select, grouped workers, task literals with checked captures, cancellation and deadlines | Experimental scheduler tuning and native worker comparison. Deferred task priorities, general captures and a fairness guarantee |
| Packages | Documented subsets of the packages below, including files, typed JSON, ordered keys and loopback HTTP/1.1 GET | Experimental in-memory SQL fixture. Deferred databases, public HTTP service deployment, TLS, general reflection and unrestricted error downcasts |
| Native programs | Windows x86-64, Ubuntu x86-64 and macOS arm64 as listed in the installation guide. C layout, scoped raw integer access, checked offsets, synchronous imports and exports, external allocation, C headers and C++ consumers through C linkage | Experimental Thumb and core cross-target probes. Deferred boards, hardware interrupts, free-standing raw pointers, unchecked casts, direct C++ ABI, volatile access, custom symbol renaming, inline assembly, SIMD and GPU work |
| Tooling | Offline archives, documented CLI, stable error codes, byte locations and related diagnostics | Experimental native line tables. IR spelling, compiler internals, exact wording, allocator counts, timing, scheduler order and debug metadata are outside the compatibility contract |

Proposals in the manual are design fragments. This includes hypothetical `io/fs`, generalized `errors.As` beyond `json.DecodeError`, arenas, atomics, arbitrary pointers, unions, pinning, anonymous records beyond the empty signal and per-expression allocator selection. They carry no 1.0 guarantee. The post-1.0 plan remains separate.

## Checked language cases

The [contract test](../compiler/gownc/tests/compatibility.rs) reads the following rows directly. Rows marked `go1.27.5` extend the published 1.0 matrix for this release. Each row pairs a working program with a related failure. All grammar production names occur in the second column. Every stable compiler diagnostic is exercised at least once. The broader regression suite checks combinations and boundary conditions. The C example uses library mode. The profile rejection uses core mode.

| Area | Productions | Accepted | Rejected | Code |
|---|---|---|---|---|
| Files and imports | File Import Package | [imports](../examples/imports.gown) | [alias-import](../tests/fail/alias-import.gown) | E101 |
| Constants | Constant ConstSpec | [constant-groups](../examples/constant-groups.gown) | [const-cycle](../tests/fail/const-cycle.gown) | E101 |
| C records and calls | External Prototype Annotation | [native/native](../examples/native/native.gown) | [abi-private](../tests/fail/abi-private.gown) | E301 |
| Interface dispatch | Interface Method | [interfaces](../examples/interfaces.gown) | [interface-missing](../tests/fail/interface-missing.gown) | E102 |
| Variadic arguments | Group Arguments | [variadic](../examples/variadic.gown) | [variadic-moved](../tests/fail/variadic-moved.gown) | E204 |
| Arguments and result names | Signature Results ResultDecl Names | [named-results](../examples/named-results.gown) | [result-duplicate](../tests/fail/result-duplicate.gown) | E101 |
| Generic records | Record Fields Domain Term Concrete RecordName | [generic-records](../examples/generic-records.gown) | [record-args](../tests/fail/record-args.gown) | E102 |
| JSON tags | Tag | [load-user](../examples/load-user.gown) | [json-record](../tests/fail/json-record.gown) | E201 |
| Functions and generic constraints | Function Constraint Scalar Group | [type-sets](../examples/type-sets.gown) | [generic-alias](../tests/fail/generic-alias.gown) | E201 |
| Borrowed byte callbacks | Callback ByteSlice | [regexp replacement](../tests/pass/go-regexp-replace.gown) | [mutable argument](../tests/fail/rerep-exclusive.gown) | E102 |
| Callback signatures | Callback InputType Inputs OneToFour | [callbacks](../examples/callbacks.gown) | [callback-ninth](../tests/fail/callback-ninth.gown) | E002 |
| Access modes and paths | Mode Type Path | [borrowing](../examples/borrowing.gown) | [readonly](../tests/fail/readonly.gown) | E202 |
| Channel direction and signals | Channel Message Signal | [cancel](../examples/cancel.gown) | [channel-direction](../tests/fail/channel-direction.gown) | E102 |
| Maps | Map MapKey MapValue | [maps](../examples/maps.gown) | [map-value](../tests/fail/map-value.gown) | E202 |
| Integer ranges | Signed Integer | [widths](../examples/widths.gown) | [byte-width](../tests/fail/byte-width.gown) | E102 |
| Floating point | Float Real Exponent | [floats](../examples/floats.gown) | [float-mask](../tests/fail/float-mask.gown) | E102 |
| Array and slice owners | OwnerItem Buffer Array | [owners](../examples/owners.gown) | [owner-hole](../tests/fail/owner-hole.gown) | E209 |
| Blocks and deferred statements | Block Stmt | [defer](../examples/defer.gown) | [defer-loan](../tests/fail/defer-loan.gown) | E201 |
| Conditionals | If HeaderInit | [if-results](../examples/if-results.gown) | [if-result-scope](../tests/fail/if-result-scope.gown) | E101 |
| Select send evaluation (go1.27.5) | Select CommClause | [select-evaluation](../tests/pass/select-evaluation.gown) | [select-moved](../tests/fail/select-moved.gown) | E204 |
| Select and receive | Select CommClause Receive | [select](../examples/select.gown) | [select-default](../tests/fail/select-default.gown) | E002 |
| Switch | Switch Clause | [switch](../examples/switch.gown) | [switch-case](../tests/fail/switch-case.gown) | E102 |
| Iteration | For Range | [range](../examples/range.gown) | [range-loan](../tests/fail/range-loan.gown) | E201 |
| Compound assignment | AssignOp | [bits](../examples/bits.gown) | [assign-shared](../tests/fail/assign-shared.gown) | E202 |
| Assignment | Simple Binding | [discard-results](../examples/discard-results.gown) | [discard-all](../tests/fail/discard-all.gown) | E101 |
| Boolean operations | Expr AndExpr Comparison | [short-circuit](../examples/short-circuit.gown) | [compare-constraint](../tests/fail/compare-constraint.gown) | E102 |
| Arithmetic and bits | Sum Product Prefix | [bits](../examples/bits.gown) | [negative-shift](../tests/fail/negative-shift.gown) | E108 |
| Calls and specialization | Call TypeArg Arguments | [generic-callbacks](../examples/generic-callbacks.gown) | [explicit-callback](../tests/fail/explicit-callback.gown) | E102 |
| Composite literals | Item | [fields](../examples/fields.gown) | [record-moved](../tests/fail/record-moved.gown) | E204 |
| Task captures | — | [closure](../examples/closure.gown) | [capture-borrow](../tests/fail/capture-borrow.gown) | E207 |
| Borrowed results | — | [views](../examples/views.gown) | [escape](../tests/fail/escape.gown) | E205 |
| Cleanup | — | [cleanup](../examples/cleanup.gown) | [drop-direct](../tests/fail/drop-direct.gown) | E206 |
| HTTP | — | [service](../examples/service.gown) | [http-header](../tests/fail/http-header.gown) | E201 |
| TCP | — | [tcp](../examples/tcp.gown) | [tcp-closed](../tests/fail/tcp-closed.gown) | E204 |
| Buffered channel transfer (go1.27.5) | Channel Message | [channel-buffered](../tests/pass/channel-buffered.gown) | [channel-borrowed](../tests/fail/channel-borrowed.gown) | E205 |
| Joined worker capture (go1.27.5) | Stmt Call | [joined-capture](../tests/pass/joined-capture.gown) | [capture-interface](../tests/fail/capture-interface.gown) | E207 |
| Channel transfer | — | [channel-transfer](../examples/channel-transfer.gown) | [channel-loan](../tests/fail/channel-loan.gown) | E201 |
| Worker groups | — | [wait-group](../examples/wait-group.gown) | [group-copy](../tests/fail/group-copy.gown) | E205 |
| Streams | — | [copy-file](../examples/copy-file.gown) | [close-moved](../tests/fail/close-moved.gown) | E204 |
| Strings | — | [string-search](../examples/string-search.gown) | [text-view-loan](../tests/fail/text-view-loan.gown) | E201 |
| Database fixture | — | [sql](../examples/sql.gown) | [sql-moved](../tests/fail/sql-moved.gown) | E204 |
| Lexical errors | — | [hello](../examples/hello.gown) | [lexical](../tests/fail/lexical.gown) | E001 |
| Return paths | — | [if-results](../examples/if-results.gown) | [switch-return](../tests/fail/switch-return.gown) | E103 |
| Index bounds | — | [arrays](../examples/arrays.gown) | [array-index](../tests/fail/array-index.gown) | E104 |
| Conversion limits | — | [conversions](../examples/conversions.gown) | [signed-width](../tests/fail/signed-width.gown) | E105 |
| Constant overflow | — | [arithmetic](../examples/arithmetic.gown) | [overflow](../tests/fail/overflow.gown) | E106 |
| Zero divisors | — | [division](../examples/division.gown) | [divide-zero](../tests/fail/divide-zero.gown) | E107 |
| Mutable parameters | — | [counter](../examples/counter.gown) | [missing-mut](../tests/fail/missing-mut.gown) | E203 |
| Close protocol | — | [channels](../examples/channels.gown) | [channel-closed](../tests/fail/channel-closed.gown) | E208 |
| Lock state | — | [locks](../tests/pass/go-locks.gown) | [locks-unlocked](../tests/fail/locks-unlocked.gown) | E210 |
| Profile limits | — | [hello](../examples/hello.gown) | [core-host](../tests/fail/core-host.gown) | E302 |
| Detached calls | — | [cancel](../examples/cancel.gown) | [go-cancel](../tests/fail/go-cancel.gown) | E303 |
| Scoped raw access (go1.27.5) | UnsafeBlock RawAddress | [raw-word](../tests/pass/raw-word.gown) | [raw-outside](../tests/fail/raw-outside.gown) | E304 |
| Raw byte offsets (go1.27.5) | Argument Pointer | [raw-offset](../tests/pass/raw-offset.gown) | [raw-misaligned](../tests/fail/raw-misaligned.gown) | E304 |
| Native layout (go1.27.5) | LayoutQuery | [native-layout](../tests/pass/native-layout.gown) | [native-layout-private](../tests/fail/native-layout-private.gown) | E301 |
| Decimal tokens (go1.27.5) | Decimal | [go-tokens](../tests/pass/go-tokens.gown) | [number-separator](../tests/fail/number-separator.gown) | E001 |
| Promoted literal keys (go1.27.5) | Fields Item | [promoted](../tests/pass/promoted.gown) | [promoted-parent](../tests/fail/promoted-parent.gown) | E101 |
| Promoted owner transfer (go1.27.5) | Item | [promoted](../tests/pass/promoted.gown) | [promoted-moved](../tests/fail/promoted-moved.gown) | E204 |
| Generic methods (go1.27.5) | Function Constraint TypeArg | [generic-method](../tests/pass/generic-method.gown) | [method-constraint](../tests/fail/method-constraint.gown) | E102 |
| Generic receiver loans (go1.27.5) | Mode Call | [generic-method](../tests/pass/generic-method.gown) | [method-borrow](../tests/fail/method-borrow.gown) | E203 |
| Bound methods (go1.27.5) | Path Call Callback | [method-value](../tests/pass/method-value.gown) | [method-retained](../tests/fail/method-retained.gown) | E201 |
| Interface projection (go1.27.5) | Interface Method | [method-value](../tests/pass/method-value.gown) | [method-projection](../tests/fail/method-projection.gown) | E102 |

## Package and CLI coverage

- Collections and conversions include `bytes`, `cmp`, `maps`, `slices`, `strconv`, `strings` and `encoding/binary`. The stable behavior is the set of operations and input types documented in the manual.
- Files and data include `io`, `bufio`, `os`, `path`, `fmt`, `errors` and `encoding/json`. Keep readers borrowed across each call. The receiving owner releases each opened handle.
- Workers and network programs use `context`, `sync`, `time`, `net`, `net/http` and `net/http/httptest`. The [concurrency checks](testing.md) include cancellation, shutdown and limits. The `database/sql` fixture remains experimental.
- The [module tests](../tests/modules.py) cover multi-file initialization, package roots, version pinning and inaccessible paths. The [test harness](../tests/tooling.py) covers formatting, `testing` entry points and timeouts.
- The [host tests](../tests/desktop.py) check the CLI and C boundary. See the [CLI contract](cli.md) for commands and flags. Usage errors return two. Success returns zero. Compiler errors return one, leave the output path untouched and identify the cause. A launched program can return its own status. JSON diagnostics use one-based UTF-8 byte locations.

## Public interface freeze

The [migration guide](migration.md) documents the transition from 0.1. The 1.x source contract published with 1.0.0 covers the documented Gown syntax, value and lifetime rules, cleanup, supported package signatures, module lookup, CLI flags and status, diagnostic codes and JSON fields, and documented C interoperability on each supported host. Existing applications may require a rebuild. A fix can reject previously accepted unsafe programs. Each such fix needs a reproducer and migration example. Experimental options have separate release notes.

This matrix describes Gown `go1.27.5`. The [published 1.0.0 contract](https://github.com/tsmvision/gown/blob/v1.0.0/docs/compatibility.md) remains available. See [migration](migration.md#from-gown-100-to-go1275) for source changes and [release notes](release-notes.md#known-limitations) for exclusions. A Go package outside these documented subsets has no support claim.
