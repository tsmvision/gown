# Gown 1.0 feature freeze

The [language specification](language.md), [ownership rules](memory-model.md), [English manual](gown-one-page.md) and [installation guide](install.md) define the supported subset. A production admits a syntactic shape. The checker still enforces types, package access, ownership, profile and target rules. The compatibility claim applies to Gown programs. Go is an implementation source and a guide for familiar spellings.

## Support decisions

| Area | Supported for 1.0 | Experimental or deferred |
|---|---|---|
| Files and packages | Package declarations, grouped imports, aliases, uppercase exports, dependency-first initialization, exact local requirements and explicit mappings | Deferred remote fetching, global caches, workspace overrides, broad version selection and general package variables |
| Values | Fixed-width integers, real scalars, Booleans, UTF-8 source, byte strings, constants, named records, arrays, buffers, maps and supported field tags | Deferred float fields, arbitrary recursive types, inferred untyped globals, arbitrary nested collections and new primitive types |
| Control flow | Checked statements and expressions below, loops, range, switch, multiple results, named results and cleanup on return | Compound assignment was deferred in 1.0.0 and is [under test in go1.0.1](testing.md#go-101-compound-assignments). Deferred goto, fallthrough, general short redeclarations, arbitrary expression statements and panic recovery |
| Types and calls | Signatures infer shared and mutable borrowing, receivers, constrained functions and records, synchronous callbacks, borrowed interfaces and checked result origins | Deferred explicit lifetime parameters, unconstrained dynamic values, unrestricted generic bodies, standalone function prototypes outside C and general escaping closures |
| Ownership | Moves, read and exclusive loans, last use, owner slots, explicit copies, deferred calls and deterministic cleanup | Deferred implicit aliasing of owners, user-defined copy hooks and general destructuring |
| Concurrency | Transferable messages, directions, range, select, grouped workers, task literals with checked captures, cancellation and deadlines | Experimental scheduler tuning and native worker comparison. Deferred task priorities, general captures and a fairness guarantee |
| Packages | Documented subsets of the packages below, including files, typed JSON, ordered keys and loopback HTTP/1.1 GET | Experimental in-memory SQL fixture. Deferred databases, public HTTP service deployment, TLS, general reflection and unrestricted error downcasts |
| Native programs | Windows x86-64, Ubuntu x86-64 and macOS arm64 as listed in the installation guide. C layout, synchronous imports and exports, external allocation, C headers and C++ consumers through C linkage | Experimental Thumb and core cross-target probes. Deferred boards, hardware interrupts, raw pointers, unsafe blocks, direct C++ ABI, volatile access, custom symbol renaming, inline assembly, SIMD and GPU work |
| Tooling | Offline archives, documented CLI, stable error codes, byte locations and related diagnostics | Experimental native line tables. IR spelling, compiler internals, exact wording, allocator counts, timing, scheduler order and debug metadata are outside the compatibility contract |

Proposals in the manual are design fragments. This includes hypothetical `io/fs`, generalized `errors.As` beyond `json.DecodeError`, arenas, atomics, arbitrary pointers, unions, pinning, anonymous records beyond the empty signal and per-expression allocator selection. They carry no 1.0 guarantee. The post-1.0 plan remains separate.

## Checked language cases

The [contract test](../compiler/gownc/tests/compatibility.rs) reads the following rows directly. Each row pairs a working program with a related failure. All grammar production names occur in the second column. Every stable compiler diagnostic is exercised at least once. The broader regression suite checks combinations and boundary conditions. The C example uses library mode. The profile rejection uses core mode.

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
| Callback signatures | Callback InputType Inputs OneToFour | [callbacks](../examples/callbacks.gown) | [callback-ninth](../tests/fail/callback-ninth.gown) | E002 |
| Access modes and paths | Mode Type Path | [borrowing](../examples/borrowing.gown) | [readonly](../tests/fail/readonly.gown) | E202 |
| Channel direction and signals | Channel Message Signal | [cancel](../examples/cancel.gown) | [channel-direction](../tests/fail/channel-direction.gown) | E102 |
| Maps | Map MapKey MapValue | [maps](../examples/maps.gown) | [map-value](../tests/fail/map-value.gown) | E202 |
| Integer ranges | Signed Integer | [widths](../examples/widths.gown) | [byte-width](../tests/fail/byte-width.gown) | E102 |
| Floating point | Float Real Exponent | [floats](../examples/floats.gown) | [float-mask](../tests/fail/float-mask.gown) | E102 |
| Array and slice owners | OwnerItem Buffer Array | [owners](../examples/owners.gown) | [owner-hole](../tests/fail/owner-hole.gown) | E209 |
| Blocks and deferred statements | Block Stmt | [defer](../examples/defer.gown) | [defer-loan](../tests/fail/defer-loan.gown) | E201 |
| Conditionals | If HeaderInit | [if-results](../examples/if-results.gown) | [if-result-scope](../tests/fail/if-result-scope.gown) | E101 |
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
| Profile limits | — | [hello](../examples/hello.gown) | [core-host](../tests/fail/core-host.gown) | E302 |
| Detached calls | — | [cancel](../examples/cancel.gown) | [go-cancel](../tests/fail/go-cancel.gown) | E303 |

## Package and CLI coverage

- Collections and conversions include `bytes`, `cmp`, `maps`, `slices`, `strconv`, `strings` and `encoding/binary`. The stable behavior is the set of operations and input types documented in the manual.
- Files and data include `io`, `bufio`, `os`, `path`, `fmt`, `errors` and `encoding/json`. Keep readers borrowed across each call. The receiving owner releases each opened handle.
- Workers and network programs use `context`, `sync`, `time`, `net`, `net/http` and `net/http/httptest`. The [concurrency checks](testing.md) include cancellation, shutdown and limits. The `database/sql` fixture remains experimental.
- The [module tests](../tests/modules.py) cover multi-file initialization, package roots, version pinning and inaccessible paths. The [test harness](../tests/tooling.py) covers formatting, `testing` entry points and timeouts.
- The [host tests](../tests/desktop.py) check the CLI and C boundary. The command surface comprises `check`, `emit-llvm`, `emit-header`, `doc`, `build`, `run`, `fmt`, `test`, `--help` and `--version`. Success returns zero. Compiler errors return one, leave the output path untouched and identify the cause. A launched program can return its own status. JSON diagnostics use one-based UTF-8 byte locations.

## Public interface freeze

The [migration guide](migration.md) documents the transition from 0.1. The 1.x source contract published with 1.0.0 covers the documented Gown syntax, value and lifetime rules, cleanup, supported package signatures, module lookup, CLI flags and status, diagnostic codes and JSON fields, and documented C interoperability on each supported host. Existing applications may require a rebuild. A fix can reject previously accepted unsafe programs. Each such fix needs a reproducer and migration example. Experimental options have separate release notes.

This matrix records 1.0.0. The [plan for later versions](release-plan.md#compatibility-after-100) identifies where matching a historical Go release would require existing Gown applications to migrate. For example, Gown 1.0.0 supports generic declarations that would first appear in the aligned series at 1.18.
