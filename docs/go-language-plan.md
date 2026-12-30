# Adapting Go releases to Gown after 1.0.0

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

Use the [official release spelling](https://go.dev/doc/toolchain#version) without the `go` prefix for public Gown version strings, archives, release branches and tag numbers. For upstream `1.27.5`, record `1.27` as the Go language reference. Gown retains its own language rules. [Cargo requires three numbers](https://doc.rust-lang.org/cargo/reference/manifest.html#the-version-field). For a two-component release, normalize only the internal workspace and lockfile version. Before publishing `1.1`, check that `gown --version`, the manuals, archive and tag show `1.1` and that both crates use `1.1.0`. Keep the independent version syntax of local dependencies. Never create two public tags for one release.

### How to follow a release

1. Confirm the exact stable identifier in the [official history](https://go.dev/doc/devel/release) and resolve the corresponding [Go repository tag](https://github.com/golang/go/tags). Include all official patches. Preserve gaps such as `1.7.2`, which Go tagged but did not fully release. A tag alone is insufficient. For an unknown later number, wait for the published record before assigning work. Avoid speculative versions.
2. Read that release's notes and the corresponding specification. When the notes omit behavior, inspect the tagged compiler, runtime and upstream tests. Compare each patch with the previous confirmed release in its series. For `1.0.1`, compare with `go1`. Record exact paths, commits and a minimal reproduction. Resolve a conflict between reference behavior and the specification before crediting coverage.
3. [Reuse the tagged Go implementation and tests](go-reuse.md) wherever they fit. Preserve applicable algorithms and cases when adapting a boundary. Add, modify, remove or replace only the parts that cannot satisfy Gown's contracts. Record the reason and check behavior against the original. Do not reintroduce historical memory bugs, port unrelated library changes or count an optimization as syntax.
4. Divide large changes into independently checked commits on the same release branch. Reserve the official number for the complete release. On a patch with no applicable change, record which areas were reviewed and rerun the previous language tests. Keep the number and evidence without inventing a feature.
5. Follow [desktop verification and tagging](../CONTRIBUTING.md#release-branches) for each accepted release. Older series sometimes received fixes after a newer release. Base a maintenance branch on its own last verified tag. Port any applicable fix to the current line and verify that integration separately. Never roll `main` back to an older version or retag an existing commit.

## What Gown takes from Go

**Go is the source of code to adapt. Gown defines the language that runs.** A Gown version number identifies the upstream release to inspect. It makes no claim that a Go source file compiles under Gown. The compiler has one Gown ownership model. Source compatibility, a separate Go execution mode, Go package compatibility and the Go runtime ABI are outside the goal.

Start with the corresponding Go implementation and its tests. Preserve useful logic and familiar syntax. Change declarations, layout, control flow, error handling and cleanup where needed for [Rust-style ownership and borrowing](memory-model.md) and [low-level programming](go-reuse.md#systems-programming). Record the reason for each material difference. An upstream runtime failure that Gown can prove statically must produce a compile-time diagnostic. No compatibility switch may bypass the checker.

Use the [Go specification](https://go.dev/ref/spec), [memory model](https://go.dev/ref/mem) and tagged code as a feature inventory. Scope includes language constructs, built-ins, synchronization and source-level initialization with local fixtures. Standard library breadth, distribution, package resolution, performance parity and direct C++ interoperability are separate questions.

### Inherited work

After authorization, check these units against the Gown 1.0.0 baseline. Keep `1.0.x` focused on corresponding fixes. Prepare any missing capabilities for `1.1` as separate changes on that feature branch. Preserve the [Gown 1.x contract](release-plan.md#compatibility-after-100). These are Gown adaptations of earlier Go code. They do not describe new features in the Go 1.1 release.

| Unit | Adaptation | Required Gown evidence |
|---|---|---|
| Source and declarations | Reuse scanning, literal, scoping and constant logic with Gown tokens and permissions. | Check Unicode, comments, grouping, `iota`, shadowing, range limits and diagnostic spans. |
| Values and layout | Adapt numeric operations, conversions, zero values and aggregate layout. | Check fixed-width arithmetic, alignment, padding, offsets and out-of-range constants. |
| Storage | Replace implicit shared mutation and escaping stack addresses with an owner, a shared borrow or an exclusive borrow. | Reject use after move, conflicting views and a returned reference to a dead local. Transfer or explicitly clone when independence is needed. |
| Aggregates | Adapt array, slice, map, struct, selector and embedding logic to element ownership. | Check element replacement, overlapping transfers and exactly one release of each initialized element. |
| Calls | Port methods, closures, variadic calls, multiple results and evaluation order. | Evaluate each argument once. Reject an escaping capture of borrowed storage. |
| Dynamic types | Adapt interface dispatch, assertions, typed nil and type switches. | Track receiver and result lifetimes. Reject a call that needs write access through a shared receiver. |
| Control flow | Reuse loops, labels, assignments, jumps and switch logic where suitable. | Verify cleanup on every outgoing edge. Reject jumps that bypass initialization. |
| Failure and cleanup | Adapt `defer` and review `panic` and `recover` against deterministic cleanup. | Require exactly one cleanup on each supported path. Keep any unsafe unwinding behavior open. |
| Communication | Reuse channel, selection and scheduling code with explicit payload transfer. | A successful send moves an owner. Reject sender reuse. Keep an unselected owner's storage available. |
| Program and system access | Port initialization order and language-defined low-level operations to the Gown ABI. | Check byte order, layout, bounds and C calls against independent host fixtures. Isolate raw operations. |

## Language work by release

Each initial release owns the Gown adaptations of the documented Go changes. Apply the storage, layout and borrowing rules above to every row. The last column proposes a Gown test for the rule. Rows without a new language feature preserve the previous grammar. Test corrections against that version's code. The [full index](go-release-index.md) includes every maintenance release, including those published alongside a newer series.

| Go and proposed Gown version | Language work | Acceptance example |
|---|---|---|
| [1.1](https://go.dev/doc/go1.1) | Bring up the Go 1 baseline above, then cover method values, termination checks, constant zero divisors and invalid surrogate escapes. | Bind a receiver once, accept a terminating branch and reject both invalid constants. |
| [1.2](https://go.dev/doc/go1.2) | Adapt three-index slicing and nil pointer checks to bounded views. | Limit a subslice's capacity, reject an inverted bound and reject a provably invalid dereference. |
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
| [1.17](https://go.dev/doc/go1.17) | Adapt slice-to-array-pointer conversions to bounded borrows. Isolate raw address arithmetic and slice construction. | Check the loan lifetime, a short slice and zero length. Reject a conflicting write. |
| [1.18](https://go.dev/doc/go1.18) | Implement generics in units covering syntax, type sets, underlying types, unions, `any`, `comparable`, inference, instantiation and code generation. Include corrected unused-variable and rune overflow diagnostics. | Instantiate a generic type and function across local files. Reject an unsatisfied constraint, a write-only capture and an overflowing rune. |
| [1.19](https://go.dev/doc/go1.19) | Correct the scope of receiver type parameters. Review the updated memory model for compiler and runtime obligations. | Check receiver name visibility, shadowing and a synchronized read across tasks. |
| [1.20](https://go.dev/doc/go1.20) | Port array-value conversions, ordered comparisons and comparability. Tie raw slice and string access to the owner's lifetime. | Distinguish copies, moves and borrows. Stop on an early mismatch before a later field could panic. Check interface comparison failures. |
| [1.21.0](https://go.dev/doc/go1.21) | Cover `min`, `max`, `clear`, expanded inference, initialization order and recovery from `panic(nil)`. | Infer a function argument, clear a map and a slice, compare initialization order and verify a non-nil recovery value. |
| [1.22.0](https://go.dev/doc/go1.22) | Give declared loop variables per-iteration identity and support integer ranges. | Capture successive iteration values, distinguish an existing assigned variable and check an empty integer range. |
| [1.23.0](https://go.dev/doc/go1.23) | Range over iterator functions with zero, one or two yielded values. | Exercise break, return, deferred calls and a yield attempted after a stop. |
| [1.24.0](https://go.dev/doc/go1.24) | Support generic aliases, including aliases across fixture files. | Check alias identity after substitution, reject invalid constraints and detect alias cycles. |
| [1.25.0](https://go.dev/doc/go1.25) | Audit type operations against the specification after removal of the core type terminology. | Recheck indexing, slicing, channel operations and range over type sets without introducing new syntax. |
| [1.26.0](https://go.dev/doc/go1.26) | Adapt initialized allocation to return an owner and support self-referential type constraints. | Compare zero and explicit initialization, check one release and test a recursive constraint. |
| [1.27.0](https://go.dev/doc/go1.27) | Support method-specific type parameters, field selector keys in struct literals and general function inference in assignments and conversions. | Test a generic method, reject type parameters on interface methods, reject overlapping promoted keys and infer a function during conversion. |

### Maintenance examples

The first three patches follow the [original Go 1 maintenance record](https://go.dev/doc/devel/release). Use the [source comparisons](go-release-index.md#2012) to identify the actual tests.

| Version | Work and evidence |
|---|---|
| 1.0.1 | Review escaping storage against the upstream fix. Preserve a returned owner, release it once and reject a reference that outlives a local before emission. |
| 1.0.2 | Check struct and array map keys against the upstream cases for equal and distinct keys. Carry unimplemented keys into the next feature release with their ownership checks. |
| 1.0.3 | Trace the small fixes to their affected paths and retain source and diagnostic regressions for relevant cases. |

A later example is [1.27.3](go-release-index.md#2026). Its published change concerns a library outside this plan. Review the diff and preserve the preceding language evidence. The [1.27.5 compiler and runtime](https://github.com/golang/go/tree/go1.27.5/src) require a fresh review of applicable behavior. The same rule applies to each numbered patch.

## Measuring 100 percent

The goal is verified Gown implementations of the requested capabilities. The percentage measures **functional coverage in Gown**. It cannot be used to predict how many Go programs compile unchanged.

1. Inventory the latest stable release using the [version appendix](https://go.dev/ref/spec#Language_versions), full specification, release notes and exact source. Include changes described only in the notes, such as [initialized allocation](https://go.dev/doc/go1.26) and [promoted field keys](https://go.dev/doc/go1.27).
2. Give each capability a stable ID, upstream paths, revision, useful operation, corresponding Gown contract, safety differences, valid example and rejection or boundary case. Classify each as reused, adapted, replaced, open or deliberately omitted. Record code removed from the port separately from functionality lost.
3. Credit an adaptation only if it supplies the operation safely. For example, a channel can transfer a buffer while rejecting later sender reuse. Rejecting every buffer send would leave the capability open. An omitted feature without an equivalent remains in the denominator. Record deliberately incompatible syntax without turning it into a failed Go compilation metric.
4. Compute `100 × verified capabilities / all in-scope capabilities`. Keep incomplete, unsupported, blocked and unverified capabilities visible. Report an absent inventory as unmeasured. Separate this number from [1.0.0 progress](roadmap.md#how-to-continue), the release count and the [historical API cases](../tests/contracts/go-api.json).
5. Require positive behavior, compile-time rejection of provable violations, no output after failed validation, cleanup and host evidence. Compare only behavior intended to agree with Go. Verify ownership, lifetime, ABI and failure differences against Gown's own specification. Repeat at O0 and O2 and follow [desktop acceptance](testing.md#desktop-acceptance).
6. Before reporting 100 percent, check for newer stable releases, add confirmed entries, and verify every applicable capability on the final revision. Publish the named reference version, date, tested revisions and differences. Never infer support from a matching tag.
