# Reusing Go code in Gown

Apply this policy to current work through [1.0.0](release-plan.md) and to any subsequently authorized release. The [later language plan](go-language-plan.md) remains a proposal. Reuse applies to implementation, fixtures, tables, tests and tools. A reused test is evidence about that case only.

## Choose the source

For a release with an official Go counterpart, use its [exact source revision](go-release-index.md). Read the release notes first. Check the changed code and tests when the description is incomplete. For earlier Gown versions, choose a suitable stable Go revision and record it with the change. Keep existing Gown release numbers and earlier passing behavior.

Start with the narrowest working unit. Inspect its imports, generated inputs, initialization, target assumptions, memory model, build tags and license. Compare it with the smallest example required by Gown. Record the source path and commit before editing. Do not fetch from a moving branch during a build.

| Reuse option, in preferred order | Example | What to preserve |
|---|---|---|
| Use the upstream file or data unchanged | A channel regression, parsing cases, test vectors or a lookup table | Exact bytes, upstream path, commit, applicable notices and expected results |
| Adapt at the boundary | Supply fixed input to an upstream test or translate a test runner's assertions | Original operation, order, edge cases and failure conditions |
| Port the relevant code | Carry over a parser rule or algorithm into Rust, Gown or a runtime helper | Original logic, invariants, attribution and independent comparison cases |
| Replace only incompatible parts | Ownership transfer, loan checking, LLVM lowering, task stack management or host ABI | Document the incompatibility, the changed behavior and its regression test |

Use an existing implementation when it fits. Add missing checks, remove dependencies that conflict with the target and modify the smallest necessary surface. Avoid a parallel implementation when an existing Gown component already supplies the required behavior. Preserve upstream originals separately from adaptations so the next patch can be reviewed against the same base.

## Boundaries that affect reuse

- **Ownership.** Copying a reference in Go can preserve aliases. In native Gown, preserve the declared ownership and borrowing contract. Reject invalid moves and escaping loans before emitting code. Never hide a copy to make a port pass.
- **Compiler.** Keep Rust safety guarantees, typed MIR, source locations and the common validation path. A Go front-end rule can supply cases and logic even when the surrounding AST is different.
- **Runtime.** Check access to Go runtime internals, collector barriers, stack maps, goroutine state and assembly before porting. The [Go scheduler](https://go.dev/src/runtime/proc.go) depends on [runtime structures](https://go.dev/src/runtime/HACKING.md). Reuse its applicable algorithms and tests. Adapt scheduling and cleanup where the native stack and ownership model differ.
- **Build.** Preserve offline builds, native host linking and the `core`, `alloc` and `std` boundaries. Keep any reference compiler isolated from ordinary Gown builds. Reusing source does not automatically add Go package resolution or require linking the Go runtime.
- **Validation.** Run applicable upstream examples and the matching Gown tests. Record expected outputs, rejects and deliberate differences. Verify source locations, cleanup paths, optimization levels and [host results](testing.md#desktop-acceptance). Distinguish an unchanged upstream run, a ported case and an independently written regression.

## Provenance and updates

For each imported unit, record the upstream repository, path, tag, full commit, local path, modifications and verification method. Keep the applicable copyright headers, license, notices and any separate file terms. Review the [Go license](https://go.dev/LICENSE), [patent grant](https://go.dev/PATENTS) and the selected files at that revision. Vendored third-party sources and generated inputs can carry different terms. Preserve required notices in distributed sources and include applicable license text and disclaimers in binary release materials. Avoid implying endorsement.

On an upgrade, compare the old pinned source with the new tag. Reapply documented differences and run the original and adapted tests where supported. If the change has no effect on Gown, explain why in the release evidence. Keep existing public Gown behavior unless the release contract explicitly permits a change.
