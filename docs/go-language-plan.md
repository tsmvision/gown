# Gown after 1.0.0 follows each Go release

**Use the exact Go release identifier and feature set.** After Gown 1.0.0, copy each official Go release name verbatim, including the lowercase `go` prefix, every digit and every dot. For example, the Gown release for `go1.1` is `go1.1`. It must provide the functionality of Go 1.1. Adapt the tagged source to Gown's ownership, borrowing, deterministic cleanup and native interfaces. Exclude features introduced in later releases. Apply this rule to every entry in the [release index](go-release-index.md).

**Current status.** Gown [1.0.0](release-plan.md#final-distribution) shipped at [`ca03753`](https://github.com/tsmvision/gown/commit/ca03753518510f85020ad01f94372dd147bbca83). The [26 milestones](roadmap.md#how-to-continue) are complete. The owner activated [implementation](go-release-progress.md) on 2026-12-31. The following procedure applies continuously to every official stable Go release, including each patch.

[Individual plans](go-implementation-plan.md) · [Resume record](go-release-progress.md) · [Workflow](#release-workflow) · [Numbering](#version-policy) · [Source changes](#adapting-a-source-change) · [First patches](#first-three-patches) · [Go 1.1 example](#gown-11-from-go-11) · [Language changes](#language-work-by-release) · [Release checks](#release-checks) · [Coverage](#measuring-100-percent)

## Release workflow

1. **Select the next Go release.** Check the [official history](https://go.dev/doc/devel/release) against the [index](go-release-index.md). Use the first unfinished release in publication order. Copy its [exact identifier](#version-policy) and match its feature set. Correct a stale index from the official record before choosing a target. Never skip, combine, reorder or invent releases.
2. **Read the notes and source.** Open the release notes or patch entry, resolve both Go tags to commits and compare their full trees. Include tests, API records and fixes omitted from the notes. For the first port, also check the [inherited Go 1 behavior](#inherited-work).
3. **Adapt the Go changes.** On the [Gown release branch](../CONTRIBUTING.md#release-branches), reuse the tagged Go implementation and tests. Keep working ports. [Create, update or remove code](#adapting-a-source-change) only where the upstream changes, gaps in inherited behavior or Gown's safety and native interfaces require it. Preserve attribution and explain any code that must be written separately.
4. **Verify the complete release.** Check for missing features and features introduced too early. Run [Desktop checks on GitHub Actions](../.github/workflows/desktop.yml) for the final commit on Windows, Linux (Ubuntu) and macOS. Complete the [release checks](#release-checks) before advancing.
5. **Finish and continue immediately.** Confirm integration on remote `main`, the annotated tag and branch cleanup. Save the Go and Gown commits, test results and next version. Start the next official release in the same run without another approval or a scheduled wake-up. Respect an explicit pause or version limit. When caught up, check the official history before adding any new target.

For example, after completing `go1.0.3`, open `release/go1.1` and review the [Go 1.1 changes](#gown-11-from-go-11). If its macOS check is pending, stay on `release/go1.1`. Once all checks, integration, tagging and cleanup are complete, continue with [`go1.1.1`](go-release-index.md#2013).

## Version policy

**The official Go tag is the Gown release identifier and annotated Git tag.** Copy it directly from the [Go release history](https://go.dev/doc/devel/release) and check it against the [upstream tags](https://github.com/golang/go/tags). Use the identical string in the [release index](go-release-index.md), release title, CLI version field, release notes, manuals, distribution filenames, manifests, library stamp and CI lookup. The work branch adds only the path `release/` before that identifier. Keep the existing Gown tags through `v1.0.0`. The [first stable Go release](https://go.dev/doc/go1) was `go1` and serves as the source baseline.

The first entries are `go1.0.1` → `go1.0.2` → `go1.0.3` → `go1.1` → `go1.1.1` → `go1.1.2` → `go1.2`. Split work across commits within a release. Never invent an intermediate release, combine patches, renumber a fix or reserve a number ahead of Go.

| Official Go tag | Gown release ID | Work branch | Gown Git tag |
|---|---|---|---|
| `go1.0.1` | `go1.0.1` | `release/go1.0.1` | `go1.0.1` |
| `go1.1` | `go1.1` | `release/go1.1` | `go1.1` |
| `go1.1.1` | `go1.1.1` | `release/go1.1.1` | `go1.1.1` |
| `go1.20` | `go1.20` | `release/go1.20` | `go1.20` |
| `go1.20.14` | `go1.20.14` | `release/go1.20.14` | `go1.20.14` |
| `go1.21.0` | `go1.21.0` | `release/go1.21.0` | `go1.21.0` |
| `go1.27.5` | `go1.27.5` | `release/go1.27.5` | `go1.27.5` |

Check [Go's spelling](https://go.dev/doc/toolchain#version) by exact string equality. Initial releases from `go1.1` through `go1.20` have two numeric components. Starting with `go1.21.0`, keep the final `.0`. Preserve every patch number. Never change the prefix, pad a version, drop a component or generate the next identifier with version arithmetic.

Resolve the two tags in their respective repositories. The tag in `golang/go` identifies the Go source. The identically named tag in `tsmvision/gown` identifies the verified Gown commit. Record both repository names and commit hashes. Keep the upstream checkout separate to avoid importing Go tags into the Gown repository.

### Release order

Follow official publication dates. Keep simultaneous releases separate. For example, [go1.5 → go1.5.1 → go1.4.3 → go1.5.2](go-release-index.md#2015) preserves the older series' patch. Follow [go1.7.1 with go1.7.3](go-release-index.md#2016) in that series because Go never completed go1.7.2. A repository tag, preview or release candidate alone does not qualify.

## Adapting a source change

The **complete tagged source** defines the required functionality. The **difference from the preceding source** defines what to edit. Read the [individual implementation plan](go-implementation-plan.md#review-the-complete-change), [release notes](https://go.dev/doc/devel/release), tagged specification, implementation and tests together. Notes often omit fixes. Check both endpoints of the comparison in the [index](go-release-index.md), including the test changes. An initial release compares with the preceding current release, a patch with the previous confirmed release in its own series.

| Go change | Action in Gown | Evidence |
|---|---|---|
| Unchanged behavior | **Read and retain** the existing port after comparing it with the target. | Replay its regression cases. An inherited gap still blocks a parity claim. |
| Added operation | **Create** the missing operation by adapting the added Go code and tests. Reuse an existing equivalent when it already meets the contract. | A working Gown case, a boundary case and the first official version exposing the operation. |
| Changed behavior or fix | **Update** the corresponding port with the relevant edit. Preserve unrelated code and existing safety checks. | Before and after results for the same input, including the first failure location where applicable. |
| Removed or replaced behavior | **Delete** only what the tagged change removes or supersedes. Check renames and moves before deleting anything. | Verify the replacement, affected callers, resource cleanup and any required migration. |
| Implementation-only change | Review its observable effects. Adapt affected paths only. | Record the upstream files and why the Gown implementation needs a change or already satisfies the rule. |

Start with [the matching Go code](go-reuse.md#choose-the-source), including its tests and notices. Keep a record of both Go commits, source path and symbol, Gown destination, change, reason for each adaptation and results. Never backport a later feature into an earlier public version. An existing newer implementation may remain internal only if its observable behavior matches the target.

### Inherited work

Before the first aligned release, compare the complete [`go1` source](https://github.com/golang/go/tree/6174b5e21e73714c63061e66efdbe180e1c5491d) with the [Gown 1.0.0 support matrix](compatibility.md#support-decisions). Use `go1` as a reference without creating another release. Establish its inherited functionality together with the `go1.0.1` changes, then check the result against the complete `go1.0.1` tree. Later releases carry that baseline forward and apply only their own changes.

- **Missing in Gown.** The current subset of [map keys](language.md#owned-maps) and [borrowed interfaces](language.md#borrowed-interfaces) cannot establish full Go 1 support. Implement the required operations from the matching tag before claiming parity. Moving a missing operation to an arbitrary later version would leave the earlier release incomplete.
- **Present too early.** Gown 1.0.0 already accepts [binding-free range](../examples/range.gown) and [generic declarations](../examples/generic-records.gown). The aligned releases must expose those features only from Go 1.4 and 1.18 respectively. Keep `v1.0.0` available for existing users. Document source migrations and any break from the [original 1.x promise](release-plan.md#compatibility-after-100) before switching lines.
- **Different safety rules.** Match the useful operation with the minimum Gown changes. For example, a channel can transfer a buffer while [rejecting sender reuse](../tests/fail/channel-moved.gown). Refusing all buffer transfers would leave the operation missing. Keep ownership checks active in every version.

The comparison covers the language, built-ins, runtime behavior, standard packages and developer tools on the supported [desktop hosts](testing.md#desktop-acceptance). Track each area separately. The language-only metric excludes package breadth and performance. Matching features does not imply identical Go source, GC, compiler internals, binary layout, timing or direct Go ABI compatibility.

### First three patches

These examples use the [2012 comparisons](go-release-index.md#2012). Each is a starting point for the complete patch review.

| Release ID | Tagged Go change | Gown acceptance case |
|---|---|---|
| `go1.0.1` | Trace captured locals through [escape analysis](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/esc.c) and [escape2.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/escape2.go), including `foo125` and `foo132`. | Preserve an [owned worker capture](../examples/closure.gown). Reject [capturing a local loan](../tests/fail/capture-borrow.gown) at the launch on line 6 (`E207`) and [returning a local view](../tests/fail/escape.gown) on line 8 (`E205`). Release the transferred payload once. |
| `go1.0.2` | Trace the struct and array map key fixes through [key validity](https://github.com/golang/go/blob/cb6c6570b73a1c4d19cad94570ed277f7dae55ac/test/map1.go) and [different key sizes](https://github.com/golang/go/blob/cb6c6570b73a1c4d19cad94570ed277f7dae55ac/test/bigmap.go). | Overwrite an equal composite key without growing the map. Retrieve distinct keys after growth. Reject a key with a noncomparable field. Scalar key tests alone cannot qualify this patch. |
| `go1.0.3` | Inspect [switch comparison rules](https://github.com/golang/go/blob/30be9b4313622c2077539e68826194cb1028c691/src/cmd/gc/swt.c) and [switch3.go](https://github.com/golang/go/blob/30be9b4313622c2077539e68826194cb1028c691/test/switch3.go) alongside the other compiler and runtime changes. | Preserve [single evaluation of the tag](../compiler/gownc/tests/switch.rs). Check compatible interface cases and reject incompatible comparisons. A syntax error for all interfaces would leave the case open. |

### Gown 1.1 from Go 1.1

Use [Go 1.1 release notes](https://go.dev/doc/go1.1), [`go1.0.3..go1.1`](https://github.com/golang/go/compare/go1.0.3..go1.1) and [the full Go 1.1 tree](https://github.com/golang/go/tree/205f850ceacfc39d1e9d76a9569416284594ce8c). Review the following examples in addition to inherited behavior. These examples do not exhaust the release.

| Change | Go 1.1 source or test | Gown adaptation |
|---|---|---|
| Method values | [`typecheckpartialcall` and `walkpartialcall`](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/src/cmd/gc/closure.c), [receiver cases](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/test/method5.go) | Evaluate the receiver once when binding `f := x.M`. Preserve its value, move or loan until the last use of `f`. Reject a method value that outlives borrowed storage. |
| Termination and constants | [Return paths](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/test/return.go), [zero division](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/test/zerodivide.go), [lexer](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/src/cmd/gc/lex.c) | Preserve termination checks for both branches, infinite loops and reachable breaks. Reject integer division by a constant zero and invalid Unicode surrogate escapes before emission. |
| Standard packages | [Scanner](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/src/pkg/bufio/scan.go) and [scanner tests](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/src/pkg/bufio/scan_test.go) | Adapt the tagged split functions and error behavior. The [current line scanner](language.md#files-readers-and-deferred-cleanup) covers only part of the API. Tie borrowed bytes to the scanner and prevent use after advancement. |
| Runtime and tools | [Race instrumentation](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/src/pkg/runtime/race.go) and [test command](https://github.com/golang/go/blob/205f850ceacfc39d1e9d76a9569416284594ce8c/src/cmd/go/test.go) | Check the observable detection and profiling behavior where supported. Record absent tooling as a gap. Borrow checking alone cannot establish equivalent dynamic detection. |
| Later features | [Go 1.2](https://go.dev/doc/go1.2), [Go 1.4](https://go.dev/doc/go1.4) and [Go 1.18](https://go.dev/doc/go1.18) | Reject three-index slicing, binding-free range and generic declarations in Gown 1.1. Accept their earlier alternatives where Go 1.1 does. |

## Language work by release

The following highlights cover **language changes only**. For every version, also inspect its package, runtime and tool changes in the [full index](go-release-index.md). A release without a grammar change can still require substantial work. Keep unchanged behavior from the preceding port.

| Release ID | Upstream change and Gown adaptation | Acceptance example |
|---|---|---|
| [`go1.1`](https://go.dev/doc/go1.1) | Add method values and check termination and Unicode escapes. Retain the existing zero-divisor check. | Bind a receiver once. Accept a terminating branch. Reject an escaping receiver, a surrogate escape and a known zero divisor (`E107`). |
| [`go1.2`](https://go.dev/doc/go1.2) | Extend bounded views to three-index slicing. Guard nil indirection wherever nullable storage is supported. | For `a[1:3:4]` require length 2 and capacity 3. Reject inverted bounds or proven nil access before emission. Guard dynamic failures before accessing memory. |
| [`go1.3`](https://go.dev/doc/go1.3) | Check [buffered-channel ordering](https://go.dev/ref/mem#chan) in the scheduler. | With capacity `C`, receive `k` precedes completion of send `k+C`. Exercise a semaphore with one and several workers, including visibility of the preceding write. |
| [`go1.4`](https://go.dev/doc/go1.4) | Enable [binding-free range](../examples/range.gown). Check the implicit dereference limit for method calls. | Count iterations over empty and populated inputs. Reject a call needing two implicit dereferences or extra write permission. |
| [`go1.5`](https://go.dev/doc/go1.5) | Allow elided composite types in map literal keys after validating the key domain. | Explicit and elided record keys find the same value. Reject a field of the wrong type. |
| [`go1.6`](https://go.dev/doc/go1.6) | No new Go syntax. | Replay 1.5 literals and compare scoping and token positions with the tagged scanner. |
| [`go1.7`](https://go.dev/doc/go1.7) | Clarify termination using the final nonempty statement. | Accept a return followed by empty statements. Reject a reachable path with no result. |
| [`go1.8`](https://go.dev/doc/go1.8) | Ignore tags for eligible explicit struct conversions. Review the revised minimum exponent range for floating constants. | Keep distinct type identity. Reject incompatible layouts. Document exponent limits and retain checked rounding. |
| [`go1.9`](https://go.dev/doc/go1.9) | Add type aliases. Evaluate permitted floating-point fusion against Gown's per-operation rounding. | An alias preserves identity and ownership. A multiply followed by addition retains the documented rounding at both optimization levels. |
| [`go1.10`](https://go.dev/doc/go1.10) | Apply untyped shift rules to index expressions and allow general receiver types for method expressions. | Check an integer-valued shifted constant as an index and a promoted method on an anonymous record. |
| [`go1.11`](https://go.dev/doc/go1.11) | No new Go syntax. | Replay alias, method expression and initialization fixtures. Exclude module distribution from the language count. |
| [`go1.12`](https://go.dev/doc/go1.12) | No new Go syntax. | Recheck constant evaluation, argument evaluation order and channel operations on all hosts. |
| [`go1.13`](https://go.dev/doc/go1.13) | Add binary and explicit octal integers, separators, hexadecimal floats and extended imaginary literals. Allow signed shift counts. | Reject misplaced separators and [known negative shifts](../tests/fail/negative-shift.gown) (`E108`). Check a dynamic negative shift at runtime. |
| [`go1.14`](https://go.dev/doc/go1.14) | Permit identical methods inherited through embedded interfaces. | Accept the same signature via two paths. Reject incompatible permissions, conflicting signatures and duplicate explicit names. |
| [`go1.15`](https://go.dev/doc/go1.15) | No new Go syntax. | Rerun interface method sets and comparisons. Check tagged compiler corrections. |
| [`go1.16`](https://go.dev/doc/go1.16) | No new Go syntax. | Recheck declarations and initialization across local packages. |
| [`go1.17`](https://go.dev/doc/go1.17) | Adapt slice-to-array-pointer conversion as a bounded loan. Review `unsafe.Add` and `unsafe.Slice` separately. | Test zero length and short input. Reject a conflicting write, an escaping view and raw access in safe code. |
| [`go1.18`](https://go.dev/doc/go1.18) | Introduce generic functions and types, type sets, `~T`, unions, `any`, `comparable` and inference. Reuse [Gown's specialization logic](architecture.md#record-specialization) where applicable. | Instantiate multiple parameters across files. Reject unsatisfied constraints and an overflowing rune. Diagnose an unused variable written only in a closure. |
| [`go1.19`](https://go.dev/doc/go1.19) | Correct receiver type parameter scope and review the revised memory model. | Check receiver shadowing, name visibility and a synchronized read across tasks. |
| [`go1.20`](https://go.dev/doc/go1.20) | Adapt slice-to-array values, comparison order and `comparable` satisfaction. Review `SliceData`, `String` and `StringData` against owner lifetimes. | Distinguish a copied array from a loan. Stop at the first unequal field. Exercise an interface with a noncomparable dynamic value. |
| [`go1.21.0`](https://go.dev/doc/go1.21) | Cover `min`, `max`, `clear`, inference, initialization order and recovery from `panic(nil)`. | Clear a map and a slice without leaking owners. Infer a generic argument from a method. Order ready packages by import path. Direct recovery from `panic(nil)` must return a non-nil value. |
| [`go1.22.0`](https://go.dev/doc/go1.22) | Give declared loop variables per-iteration identity and support integer ranges. | Capture successive values, distinguish assignment to a preexisting variable and check zero and negative bounds. |
| [`go1.23.0`](https://go.dev/doc/go1.23) | Range over iterator functions with zero, one or two yielded values. | Check break, return, deferred calls and a yield after stopping. Reject a loan that outlives its yielded owner. |
| [`go1.24.0`](https://go.dev/doc/go1.24) | Apply generic aliases across local package boundaries. | Check identity after substitution. Reject invalid constraints and alias cycles. |
| [`go1.25.0`](https://go.dev/doc/go1.25) | Review type operations after removal of core type terminology. | Recheck indexing, slicing, channel operations and range over type sets without changing accepted syntax. |
| [`go1.26.0`](https://go.dev/doc/go1.26) | Adapt `new(expr)` to return an owner. Allow self-referential constraints. | Compare zero and explicit initialization, single evaluation and one release. Distinguish a valid constraint from a cyclic value layout. |
| [`go1.27.0`](https://go.dev/doc/go1.27) | Add method-specific type parameters, field selector keys and broader function inference. | Reject generic interface methods and satisfaction through a generic method. Reject overlapping field keys. Infer a function during assignment and conversion. |

## Release checks

Apply these checks to every release, including patches. An unsuccessful or incomplete check keeps the current version open. Fix failures on its branch and verify the resulting commit before continuing.

1. **Compare the full target.** Check the exact release number, commit, [tagged specification](https://github.com/golang/go/blob/go1.1/doc/go_spec.html), release notes, changed source and tests. Use the tagged API records where available, including [Go 1](https://github.com/golang/go/blob/go1.1/api/go1.txt), [Go 1.1 additions](https://github.com/golang/go/blob/go1.1/api/go1.1.txt) and [exceptions](https://github.com/golang/go/blob/go1.1/api/except.txt). Verify the prior version's features, this version's changes and absence of later features.
2. **Check the Gown adaptation.** Compare observable results, side effects, evaluation order, failure paths and cleanup at O0 and O2. For shared and exclusive loans, verify the owner, lifetime, byte range, alignment and invalidation rules. Check native layouts against independent [C fixtures](platform-abi.md). Keep raw access out of safe code and preserve `#![forbid(unsafe_code)]` in Rust.
3. **Reject proven violations before code generation.** Require the same first diagnostic, cause, location and relevant earlier use from `check`, `emit-llvm`, `build` and `run`. Create no IR or executable and preserve existing outputs. Verify a dynamic guard separately when the value depends on external input.
4. **Qualify the exact revision.** Update the specification and both English manuals for syntax changes. Require GitHub Actions to pass [desktop checks](testing.md#desktop-acceptance) and [clean installs](testing.md#clean-installation) on Windows, Ubuntu and macOS. Ubuntu and macOS must also pass `make verify`, `make sanitize` and `make fuzz`. Confirm that the [archive check](testing.md#distribution-checks) validates all three bundles. Record the SHA and job links. Repeat if the tested revision changes.
5. **Integrate and tag.** Use one [release branch](../CONTRIBUTING.md#release-branches) per official number. For the current series, fast-forward `main` to its tested revision. Verify remote `main` and the annotated tag's target before removing matching, merged release branches. Binary publication is a separate decision.

### Maintenance on an older series

For [go1.4.3](go-release-index.md#2015), branch from the Gown tag `go1.4.2` while `main` remains on `go1.5.1`. Qualify the patch against the upstream `go1.4.3` source. Integrate its history on a separate branch from `main`, retaining the newer version and its feature set. Only carry a fix into the newer line when it matches that line's tagged behavior. Verify that integration independently before advancing `main` by fast-forward.

Confirm that remote `main` contains the tested maintenance commit. Tag that commit as `go1.4.3` in the Gown repository. The integration commit keeps the newer version. Never downgrade `main` or move an existing tag. Record both SHAs, their checks and the remote tag before cleaning up merged branches.

### Release tooling prerequisites

| When | Current constraint | Acceptance condition |
|---|---|---|
| Before the first later binary publication | The [publish workflow](../.github/workflows/publish.yml) and [publication check](../scripts/release.py) are pinned to `v1.0.0`. | Keep publication restricted to an explicitly selected tag. Require the tagged SHA to match the qualified archives and confirm its integration on remote `main`. Reject a different tag, run or digest. Leave the published 1.0.0 assets intact. |
| During go1.0.1 | The [CLI](../cmd/gown/src/main.rs), [package stamp](../cmd/gown/src/distribution.rs), [archive builder](../scripts/package.py), [qualification tool](../scripts/release.py) and [CI lookup](../scripts/verified_release.py) read [VERSION](../VERSION). The first branch tests this transition. | Read one exact Go release ID. Keep [Cargo's three components](https://doc.rust-lang.org/cargo/reference/manifest.html#the-version-field) private to both crates and the lockfile. Require `release/go1.0.1`, tag `go1.0.1` and CLI output `gown go1.0.1`. Reject a mismatched installation or verification run. Keep `--package-version` syntax unchanged. |
| At go1.1 and go1.21.0 | Initial releases have different numbers of components across the two eras. | Compare `go1.1`, `go1.20`, `go1.20.14` and `go1.21.0` byte for byte with the official tags. Test that changing the prefix, adding a zero or dropping a component fails verification. |

## Measuring 100 percent

**Coverage is unmeasured.** The [296 indexed releases](go-release-index.md) identify source changes. They do not measure feature coverage. Report each version against its own full Go tag. A later Go release cannot change the pass criteria for Gown 1.1.

1. Build an inventory for the exact target from the tagged specification, source, tests, API records and release notes. The [language version appendix](https://go.dev/ref/spec#Language_versions) helps locate introductions. Use each version's notes for additions such as [initialized allocation](https://go.dev/doc/go1.26).
2. Give each operation a stable ID, introduction or removal version, upstream paths and revision, Gown equivalent, safety differences, valid example, rejection or boundary case and host evidence. Record source reuse separately from verification status.
3. Compare both directions. Every required operation needs a working Gown equivalent. Every exposed language, package or tool feature must belong to that release or be a documented Gown mechanism for ownership, borrowing, cleanup or native access.
4. Report `100 × verified required operations / all required operations` for each area. Count an operation once even if several patch releases touch it. Keep missing, unsupported, blocked and unverified operations in the denominator. Report unexpected features separately. Keep earlier [1.0.0 progress](roadmap.md#how-to-continue) and the [original API cases](../tests/contracts/go-api.json) separate.
5. Require **zero missing operations, zero unexpected features and all release checks passing** on the tagged revision before claiming parity. No percentage can excuse an extra feature. A language-only pass cannot establish full release parity.
6. To claim coverage of the latest Go release, recheck the official history and publish the exact reference version, date, source SHAs, job links and documented differences.
