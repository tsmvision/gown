# Go language compatibility after Gown 1.0.0

**Status — planning only.** Development ends with the [verified Gown 1.0.0 release](release-plan.md#stabilization). The project owner will decide whether to start this plan. Until then, leave subsequent branches, implementation, test jobs and tags unstarted. The [26 active milestones](roadmap.md#how-to-continue) keep their current scope and progress.

## Version policy

Keep Gown's existing sequence through `1.0.0`, including its prereleases. The [early Go releases](https://go.dev/doc/devel/pre_go1) used other names. The [first stable Go release](https://go.dev/doc/go1) was `go1`. There is no official `go1.0.0` counterpart. Preserve Gown's names, history and acceptance criteria.

From **1.0.1**, the first matching official number after this boundary, follow the [Go release history](https://go.dev/doc/devel/release). The [release index](go-release-index.md) maps every confirmed stable number to its source revision and work. At the 2026-12-30 snapshot it covers 27 initial releases and 269 patches through **1.27.5**. These 296 entries describe upstream versions. They are outside active progress. The Go dates are historical reference dates.

| Official release | Public Gown number | Future branch and annotated tag | Cargo version |
|---|---|---|---|
| No exact counterpart (`go1` is a reference) | Existing `1.0.0` baseline | `release/1.0.0` and `v1.0.0` | `1.0.0` |
| `go1.0.1` | `1.0.1` | `release/1.0.1` and `v1.0.1` | `1.0.1` |
| `go1.1` through `go1.20` | `1.1` through `1.20` | For example, `release/1.20` and `v1.20` | `1.20.0` for that example |
| `go1.20.14` | `1.20.14` | `release/1.20.14` and `v1.20.14` | `1.20.14` |
| `go1.21.0` onward | Keep all three components | For example, `release/1.27.5` and `v1.27.5` | `1.27.5` for that example |

Use the [official release spelling](https://go.dev/doc/toolchain#version) without the `go` prefix for public Gown version strings, archives, release branches and tag numbers. The language version of `1.27.5` is `1.27`. Record both. [Cargo requires three numbers](https://doc.rust-lang.org/cargo/reference/manifest.html#the-version-field). For a two-component release, normalize only the internal workspace and lockfile version. Before publishing `1.1`, check that `gown --version`, the manuals, archive and tag show `1.1` and that both crates use `1.1.0`. Keep the independent version syntax of local dependencies. Never create two public tags for one release.

### How to follow a release

1. Confirm the exact stable identifier in the [official history](https://go.dev/doc/devel/release) and resolve the corresponding [Go repository tag](https://github.com/golang/go/tags). Include all official patches. Preserve gaps such as `1.7.2`, which Go tagged but did not fully release. A tag alone is insufficient. For an unknown later number, wait for the published record before assigning work. Avoid speculative versions.
2. Read that release's notes and the corresponding specification. When the notes omit behavior, inspect the tagged compiler, runtime and upstream tests. Compare each patch with the previous confirmed release in its series. For `1.0.1`, compare with `go1`. Record exact paths, commits and a minimal reproduction. Resolve a conflict between reference behavior and the specification before crediting coverage.
3. [Reuse the tagged Go implementation and tests](go-reuse.md) wherever they fit. Preserve applicable algorithms and cases when adapting a boundary. Add, modify, remove or replace only the parts that cannot satisfy Gown's contracts. Record the reason and check behavior against the original. Do not reintroduce historical memory bugs, port unrelated library changes or count an optimization as syntax.
4. Divide large changes into independently checked commits on the same release branch. Reserve the official number for the complete release. On a patch with no applicable change, record which areas were reviewed and rerun the previous language tests. Keep the number and evidence without inventing a feature.
5. Follow [desktop verification and tagging](../CONTRIBUTING.md#release-branches) for each accepted release. Older series sometimes received fixes after a newer release. Base a maintenance branch on its own last verified tag. Port any applicable fix to the current line and verify that integration separately. Never roll `main` back to an older version or retag an existing commit.

## Scope and the first language baseline

The goal is full coverage of the [Go language specification](https://go.dev/ref/spec) and [memory model](https://go.dev/ref/mem) at the latest confirmed stable release. It includes syntax, static rules, built-ins and defined behavior. Test source-level package clauses, imports, visibility and initialization with local fixtures. Exclude standard library coverage, package management and distribution, performance parity, cgo and Go binary compatibility. Include compiler intrinsics defined by the specification under [system considerations](https://go.dev/ref/spec#System_considerations) in a separately isolated low-level boundary.

Gown 1.0.0 has its own contract. Its release number alone cannot establish conformance to Go 1. A Go slice assignment can share changes across aliases. A Gown move or deep copy would change that program. A Go closure may also outlive its caller. The proposed approach is an explicitly selected Go language mode for a whole compilation graph. Preserve Gown's default borrowing rules, no mandatory garbage collection, compile-time ownership errors and [1.x compatibility](release-plan.md#compatibility-after-100). Separate the two modes' types, caches and storage. Reject implicit crossings.

The following are internal work units for the first feature release, `1.1`, only if work beyond 1.0.0 is authorized. They close inherited gaps before counting the Go 1.1 additions. Keep the `1.0.x` patches limited to compatible fixes. Record any case that first needs the compatibility mode as pending and replay it at `1.1`. Never label these prerequisites as upstream language changes.

| Unit | Inherited Go 1 behavior to check or supply | Independent acceptance case |
|---|---|---|
| Source | Unicode identifiers, comments, semicolons, tokens, rune and string forms, literals and operators | Compare line breaks around comments and reject malformed escapes at their source. |
| Constants and values | Exact constants, default types, representability, `iota`, primitive types including complex values, conversions, comparisons and zero values | Evaluate a large intermediate, reject a narrowing constant and check runtime arithmetic separately. |
| Declarations | Scope, predeclared names, blank identifiers, shadowing, named types, recursion, visibility and initialization | Accept a legal shadow and reject a size cycle or a short declaration without a new name. |
| Storage | Pointer identity, escaping locals, aliasing, reachable cycles and reclamation, including suspended frames | Return a local address, share a slice mutation, keep a cycle reachable and then release it. Native Gown must still diagnose invalid escapes. |
| Aggregates | Arrays, slices, maps, struct tags, keyed and unkeyed literals, selectors and embedded fields | Compare overlapping copies, nil maps, comparable keys, promoted fields and an ambiguous selector. |
| Calls | Function types, closures, variadic calls, multiple results, methods, method expressions and evaluation order | Check captured updates, argument expansion, receiver evaluation and invalid arity. |
| Dynamic types | Implicit interfaces, method sets, typed nil, equality, type assertions and type switches | Distinguish a typed nil from a nil interface. Check a failed assertion with one and two results. |
| Control flow | Assignments, labels, jumps, loops, range, switches, fallthrough and returns | Check parallel assignment, string iteration and a jump over a declaration. |
| Failure and cleanup | Built-ins, `defer`, `panic`, `recover` and specified runtime errors | Evaluate deferred arguments once, unwind in reverse and distinguish direct recovery from an indirect call. |
| Communication | Goroutines, directional channels, selection, close, blocking and happens-before rules | Check publication, unbuffered communication, disabled select cases, closed sends and a nil-channel wait. |
| Program and layout | Source files, initialization, execution, termination, size, alignment and language-defined low-level operations | Check initializer dependencies, main return and host-specific field offsets. Isolate unsafe cases. |

If shared lifetimes cannot be supported under the selected storage policy, those cases stay open. A syntax-only result or an intentionally stricter rejection cannot establish full compatibility.

## Language work by release

Each initial release owns its documented changes. The last column proposes a Gown test for the rule. Rows without a new language feature preserve the previous grammar. Test corrections against that version's code. The [full index](go-release-index.md) includes every maintenance release, including those published alongside a newer series.

| Go and proposed Gown version | Language work | Acceptance example |
|---|---|---|
| [1.1](https://go.dev/doc/go1.1) | Bring up the Go 1 baseline above, then cover method values, termination checks, constant zero divisors and invalid surrogate escapes. | Bind a receiver once, accept a terminating branch and reject both invalid constants. |
| [1.2](https://go.dev/doc/go1.2) | Add full three-index slicing and the specified nil pointer panic rules. | Limit a subslice's capacity, reject an inverted bound and isolate a nil dereference. |
| [1.3](https://go.dev/doc/go1.3) | Apply the buffered-channel memory ordering clarification. | Check bounded semaphore handoff and the visibility of writes across a receive and a later send. |
| [1.4](https://go.dev/doc/go1.4) | Accept range loops without bindings. Enforce the implicit dereference limit on method calls. | Count iterations with no binding and reject a call requiring two implicit dereferences. |
| [1.5](https://go.dev/doc/go1.5) | Allow elided composite types in map literal keys. | Compare explicit and elided keys and reject a missing required field type match. |
| [1.6](https://go.dev/doc/go1.6) | Keep the language surface stable. | Replay 1.5 literals, scoping and closure behavior. Check any compiler corrections against the tag. |
| [1.7](https://go.dev/doc/go1.7) | Determine termination using the last nonempty statement. | Accept a final return followed by empty statements. Reject a path that can fall through. |
| [1.8](https://go.dev/doc/go1.8) | Ignore differing struct tags for the specified explicit conversions. | Allow tag-only conversion, retain distinct identity and reject incompatible layouts. |
| [1.9](https://go.dev/doc/go1.9) | Add type aliases and the floating-point fusion rules. | Test alias identity and force an intermediate rounding with a conversion. |
| [1.10](https://go.dev/doc/go1.10) | Apply untyped shift rules in index expressions and allow general receiver type expressions for method expressions. | Use a shifted integer-valued constant as an index and a method promoted through an anonymous struct. |
| [1.11](https://go.dev/doc/go1.11) | Keep the language rules stable. | Replay earlier alias, method expression and initialization fixtures. Separate module changes from language evidence. |
| [1.12](https://go.dev/doc/go1.12) | Keep the language rules stable. | Recheck constant evaluation, evaluation order and channel operations on all hosts. |
| [1.13](https://go.dev/doc/go1.13) | Support binary and explicit octal integers, separators, hexadecimal floats, imaginary forms and signed shift counts. | Reject misplaced separators and a negative constant shift. Check dynamic negative shifts at runtime. |
| [1.14](https://go.dev/doc/go1.14) | Permit matching methods inherited through multiple embedded interfaces. | Accept identical signatures, reject conflicting embeddings and duplicate explicit names. |
| [1.15](https://go.dev/doc/go1.15) | Keep the language rules stable. | Rerun interface method sets and comparison cases. Check the tagged front end for corrections. |
| [1.16](https://go.dev/doc/go1.16) | Keep the language rules stable. | Recheck source-level declarations and initialization using local fixtures. Keep distribution features separate. |
| [1.17](https://go.dev/doc/go1.17) | Support slice-to-array-pointer conversions and the specified `unsafe.Add` and `unsafe.Slice` intrinsics. | Observe aliasing through the array pointer, check a short slice panic and cover zero length. |
| [1.18](https://go.dev/doc/go1.18) | Implement generics in units covering syntax, type sets, underlying types, unions, `any`, `comparable`, inference, instantiation and code generation. Include corrected unused-variable and rune overflow diagnostics. | Instantiate a generic type and function across local files. Reject an unsatisfied constraint, a write-only capture and an overflowing rune. |
| [1.19](https://go.dev/doc/go1.19) | Correct the scope of receiver type parameters. Review the updated memory model for compiler and runtime obligations. | Check receiver name visibility, shadowing and a synchronized read across tasks. |
| [1.20](https://go.dev/doc/go1.20) | Add array-value conversion from a slice, ordered comparisons, revised `comparable` satisfaction and the `unsafe.SliceData`, `unsafe.String` and `unsafe.StringData` intrinsics. | Distinguish copies from aliases. Stop on an early mismatch before a later field could panic. Check interface comparison failures. |
| [1.21.0](https://go.dev/doc/go1.21) | Cover `min`, `max`, `clear`, expanded inference, initialization order and recovery from `panic(nil)`. | Infer a function argument, clear a map and a slice, compare initialization order and verify a non-nil recovery value. |
| [1.22.0](https://go.dev/doc/go1.22) | Give declared loop variables per-iteration identity and support integer ranges. | Capture successive iteration values, distinguish an existing assigned variable and check an empty integer range. |
| [1.23.0](https://go.dev/doc/go1.23) | Range over iterator functions with zero, one or two yielded values. | Exercise break, return, deferred calls and a yield attempted after a stop. |
| [1.24.0](https://go.dev/doc/go1.24) | Support generic aliases, including aliases across fixture files. | Check alias identity after substitution, reject invalid constraints and detect alias cycles. |
| [1.25.0](https://go.dev/doc/go1.25) | Audit type operations against the specification after removal of the core type terminology. | Recheck indexing, slicing, channel operations and range over type sets without introducing new syntax. |
| [1.26.0](https://go.dev/doc/go1.26) | Extend `new` to initial values and allow self-reference in the specified type parameter constraints. | Distinguish `new(int)` from `new(42)`, reject `new(nil)` and test a recursive constraint. |
| [1.27.0](https://go.dev/doc/go1.27) | Support method-specific type parameters, field selector keys in struct literals and general function inference in assignments and conversions. | Test a generic method, reject type parameters on interface methods, reject overlapping promoted keys and infer a function during conversion. |

### Maintenance examples

The first three patches follow the [original Go 1 maintenance record](https://go.dev/doc/devel/release). Use the [source comparisons](go-release-index.md#2012) to identify the actual tests.

| Version | Work and evidence |
|---|---|
| 1.0.1 | Review escaping storage against the upstream fix. Keep eligible storage alive in Go mode. Require the native compiler to diagnose an invalid escape before emission. |
| 1.0.2 | Check struct and array map keys against the upstream cases for equal and distinct keys. Preserve any unsupported cases in the first feature release's baseline. |
| 1.0.3 | Trace the small fixes to their affected paths and retain source and diagnostic regressions for relevant cases. |

A later example is [1.27.3](go-release-index.md#2026). Its published change concerns a library outside this plan. Review the diff and preserve the preceding language evidence. The [1.27.5 compiler and runtime](https://github.com/golang/go/tree/go1.27.5/src) require a fresh review of applicable behavior. The same rule applies to each numbered patch.

## Measuring 100 percent

Use the [language version appendix](https://go.dev/ref/spec#Language_versions), release notes, normative specification sections, predeclared identifiers, built-ins and memory model together. The appendix alone misses changes such as [initial values for new](https://go.dev/doc/go1.26) and [promoted field keys](https://go.dev/doc/go1.27).

1. At a future start, record one stable ID per in-scope rule, with the earliest version, upstream path and revision, valid input, invalid input or documented reason it cannot apply, expected type or result, and native-mode differences. Audit the inventory against each section and production. Track inherited and changed rules separately.
2. Check parsing, static semantics, rejection and runtime behavior separately. A rule passes only after every applicable check passes on the same revision on Windows, Ubuntu and macOS. Compare allowed outcomes for unspecified order. Never require a particular scheduler trace or map order. Compare error causes and locations without requiring identical wording.
3. Count `100 × fully verified rules / all in-scope rules` for the named language version. Unimplemented, partially covered, blocked, skipped and failing rules remain in the denominator. Report a missing inventory as unmeasured. Keep the [25 historical API cases](../tests/contracts/go-api.json), the number of upstream versions and the active milestone count separate.
4. Require zero unresolved differences for all in-scope rules. Run representative programs unchanged, malformed inputs, failure paths, lifetime checks, repeated schedules and previous native Gown programs. Verify that rejected input produces neither executable nor IR. Check both optimization levels and include the [hosted evidence](testing.md#desktop-acceptance).
5. At each release review, compare the pinned reference with the newest stable release. Add newly confirmed numbers in the same order, review code and notes, and reopen affected cases. Before claiming full latest-version coverage, recheck the official history, toolchain patch, inventory, unsupported list and exact passing revisions. Publish the tested version and date. Matching a version number does not by itself establish coverage.
