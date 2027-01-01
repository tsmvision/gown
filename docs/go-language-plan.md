# Gown from the current stable Go source

[32 work items](go-implementation-plan.md) · [Current checkpoint](go-release-progress.md) · [Compiler](architecture.md) · [Memory model](memory-model.md) · [Native interfaces](platform-abi.md)

The owner changed direction on 2026-12-31. Build Gown from the latest stable Go source, with Rust-style ownership and borrowing and C/C++-style control over memory and native code. Preserve Go-style declarations, packages, error handling, `go`, `chan`, `select` and ordinary calls. Gown has one safety model and runs without a garbage collector. Go source compatibility and rebuilding every historical release are outside the goal.

## Release workflow

1. Confirm the [stable downloads](https://go.dev/dl/), [release history](https://go.dev/doc/devel/release#go1.27.0) and [release notes](https://go.dev/doc/go1.27). The latest stable release at selection was **go1.27.5**, released on 2026-12-08. A preview or moving development branch cannot supply a reproducible baseline.
2. Use [the pinned source](https://github.com/golang/go/tree/f5502b774a978526436e7e00b1ddcdd37467d183) at commit `f5502b774a978526436e7e00b1ddcdd37467d183`. Reuse existing implementations and tests. Record what was copied, adapted or written for Gown, and why. The [work list](go-implementation-plan.md) orders implementation by dependency. The [old index](go-release-index.md) is a historical lookup.
3. Follow the eight review stages on `release/go1.27.5`. Each item has a positive case and a boundary. Review every four items, save progress and continue. A review is an opportunity to inspect the work. It requires no additional permission.
4. Check [the exact revision](testing.md#desktop-acceptance) on GitHub Actions. Preserve useful work even if an upstream feature has no safe equivalent. Describe the difference, the diagnostic and an alternative for users.
5. After all acceptance steps, publish according to the [branch procedure](../CONTRIBUTING.md#release-branches). Recheck the latest stable source before planning the next update. Review newly released fixes against the affected Gown code. Document any change of pin and rerun affected checks. Keep the current tag and evidence immutable.

## Version policy

The release ID is `go1.27.5`. Keep the exact Go spelling in the branch suffix, `VERSION`, CLI, library stamp, archive and annotated Gown tag. Read only the first line of the upstream `VERSION` file. Its second line is a build timestamp. The version identifies the source baseline. Gown's [support matrix](compatibility.md) and [manual](gown-one-page.md) describe the actual language and library contracts. A matching number conveys no promise of source, API, binary or performance equivalence.

[Gown v1.0.0](release-plan.md#final-distribution) is the preceding release. Preserve `release/go1.0.1` at [2d4b48d](https://github.com/tsmvision/gown/commit/2d4b48d77d5abc4c3d1e72e6242424c1cfb90b31) as the unmerged starting point of this transition. It has no Gown release tag. Do not publish intermediate Go versions or hide working features for historical fidelity.

## Source verification

The [manifest](../upstream/go1.27.5/source.json) maps each item to its upstream file and includes related source, regression fixtures and notices. A complete mirror stays inside the project. A shallow fetch of the selected tag is sufficient. Reuse an existing `target/go` mirror. Create it only if absent.

```sh
git init --bare target/go
git -C target/go fetch --depth=1 --no-tags https://github.com/golang/go.git refs/tags/go1.27.5:refs/tags/go1.27.5
python3 -B scripts/go_source.py --mirror target/go
python3 -B tests/source_plan.py
python3 -B tests/support_matrix.py
python3 -B scripts/check-project.py
python3 -B scripts/render-manual.py --check
```

The [checker](../scripts/go_source.py) verifies the tag, commit, tree, version, notices, file identities, API line counts by package and work-item mapping. The [support check](../tests/support_matrix.py) verifies that each active row cites an executed program and a tested rejection. GitHub Actions also checks the official source on Ubuntu. A fresh checkout can check plan structure and the manifest offline without a mirror. Regenerate the manifest with `--mirror target/go --write` only when intentionally revising the reviewed source list or pin. Review the diff and the negative tests before committing. Retain upstream notices with reused code. The [license](../library/slices/LICENSE) and [patent grant](../library/slices/PATENTS) match the selected tree. Keep prior notices for older code.

## Adapting a source change

| Area | Reuse and adaptation | Evidence |
|---|---|---|
| Syntax and types | Read the [compiler front end](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/README.md), `syntax` and `types2` alongside the spec. Translate behavior and fixtures into the current Rust frontend. Preserve Gown borrow modes, explicit transfers and source spans. | A small accepted program and first rejected token or type mismatch |
| Ownership | Go [escape analysis](https://github.com/golang/go/blob/go1.27.5/src/cmd/compile/internal/escape/escape.go) helps identify flow across calls. Use the [Rust MIR borrow checker](https://rustc-dev-guide.rust-lang.org/borrow-check.html) as the design reference for move paths, last uses and exclusivity. A heap allocation cannot repair a forbidden escape. | A rejected move or overlap has a cause, a source span, a related use and no executable |
| Native operations | Retain checked MIR, LLVM, integer widths and the C ABI. Design raw pointers and unchecked operations behind a Gown safety boundary. Keep `#![forbid(unsafe_code)]` in the Rust compiler. Specify provenance, alignment, bounds, lifetime and deallocation duties for foreign memory. | Header, layout and callback probes with native callers at both optimization levels |
| Concurrency | Adapt channel, select and scheduler behavior. Transfer an owned value once, track every pending message and release cancelled work. | Single-worker, multi-worker and cancelled execution plus rejected capture and sender reuse |
| Libraries | Reuse tagged implementations, data and tests. Retain an existing Gown adaptation when it satisfies the modern contract. Replace GC-dependent aliases with a stated borrowing or ownership contract. | Pinned cases, byte counts, error identity, allocation counts and cleanup |
| Tools | Preserve Gown CLI and package resolution. Adapt relevant release and build behavior from the pinned tools. | Reproducible installation, correct source diagnostics and no partial output on rejection |

### Inherited work

The [original Go 1 comparison](go1-baseline.md) and [prior implementation log](go1-port-log.md) provide useful examples. Their package counts and dates carry no progress credit. For example, read [the current multi-reader](https://github.com/golang/go/blob/go1.27.5/src/io/multi.go) before carrying forward its earlier EOF behavior. Use the modern `io` and `os` entry points for the [functionality moved out of ioutil](https://go.dev/doc/go1.16#ioutil).

## Release checks

The [32 work items](go-implementation-plan.md) define the acceptance scope. Require matching source and behavior, negative cases, English documentation, hosted evidence and explicit limitations. A Gown safety error that can be established at compile time must fail validation. Dynamic errors such as host I/O failure use the documented error result. Retain runtime guards where a bound depends on input. Test both paths separately.

### Release tooling prerequisites

Check CLI version, archive identity, installed examples, version-mismatch rejection and release evidence. Use only the tested commit for the fast-forward, tag and archives. An upstream source tag and a published Gown tag belong to different repositories.

The [publication workflow](../.github/workflows/publish.yml) and [publisher](../scripts/release.py) accept only `refs/tags/go1.27.5` in `tsmvision/gown`. They require an annotated tag pointing directly to the tested commit on `main`. [Guard tests](../tests/ci_reuse.py) cover stale or malformed references. Item 32 confirms the actual remote tag, assets, main and branch cleanup. A development push cannot publish a release.

## Measuring 100 percent

Follow the [progress rules](roadmap.md#hourly-report). Completion means all 32 items and verified release evidence. Keep the old 26 milestones separate. Broad library coverage, performance parity and arbitrary Go source compatibility require separate evidence.

## Historical references

The sections below retain links from archived plans. None selects the next development task.

### Language work by release

Use the [historical index](go-release-index.md) for prior changes. The [current plan](go-implementation-plan.md) takes precedence.

### Maintenance on an older series

The former per-series workflow is retired. Prior branch and tag examples in archived comparisons describe the former plan only.

### Gown 1.1 from Go 1.1

The [2013 comparison](go-releases/2013.md#go11) is historical. The active work targets the pinned stable release directly.
