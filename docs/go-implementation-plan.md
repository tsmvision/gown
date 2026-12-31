# Implementing each Go release in Gown

[Resume record](go-release-progress.md) · [Release rules](go-language-plan.md#release-workflow) · [All release IDs](go-release-index.md) · [Go source reuse](go-reuse.md) · [Desktop acceptance](testing.md#desktop-acceptance)

**Implementation status on 2026-12-31.** The [official history](https://go.dev/doc/devel/release) and [Go tags](https://github.com/golang/go/tags) identify 296 completed releases after the `go1` baseline through `go1.27.5`. The plans cover 27 initial releases and 269 patches. The shipped Gown line ends at [`v1.0.0`](release-plan.md#final-distribution). Implementation began with [go1.0.1](go-releases/2012.md#go101) on 2026-12-31. Check the [release record](go-release-progress.md) for live progress and gaps.

## Find a release

Use the [release index](go-release-index.md) to open an individual plan by its full official ID. Each year below follows publication order across all active maintenance lines. Dates are the upstream Go dates. No Gown delivery dates have been assigned.

| Plans | First release | Last release | Initial | Patches | Total |
|---|---|---|---:|---:|---:|
| [2012](go-releases/2012.md) | `go1.0.1` | `go1.0.3` | 0 | 3 | 3 |
| [2013](go-releases/2013.md) | `go1.1` | `go1.2` | 2 | 2 | 4 |
| [2014](go-releases/2014.md) | `go1.2.1` | `go1.4` | 2 | 5 | 7 |
| [2015](go-releases/2015.md) | `go1.4.1` | `go1.5.2` | 1 | 5 | 6 |
| [2016](go-releases/2016.md) | `go1.5.3` | `go1.7.4` | 2 | 9 | 11 |
| [2017](go-releases/2017.md) | `go1.7.5` | `go1.9.2` | 2 | 9 | 11 |
| [2018](go-releases/2018.md) | `go1.8.6` | `go1.11.4` | 2 | 18 | 20 |
| [2019](go-releases/2019.md) | `go1.10.8` | `go1.13.5` | 2 | 29 | 31 |
| [2020](go-releases/2020.md) | `go1.12.15` | `go1.15.6` | 2 | 32 | 34 |
| [2021](go-releases/2021.md) | `go1.14.14` | `go1.17.5` | 2 | 28 | 30 |
| [2022](go-releases/2022.md) | `go1.16.13` | `go1.19.4` | 2 | 24 | 26 |
| [2023](go-releases/2023.md) | `go1.18.10` | `go1.21.5` | 2 | 27 | 29 |
| [2024](go-releases/2024.md) | `go1.20.13` | `go1.23.4` | 2 | 24 | 26 |
| [2025](go-releases/2025.md) | `go1.22.11` | `go1.25.5` | 2 | 26 | 28 |
| [2026](go-releases/2026.md) | `go1.24.12` | `go1.27.5` | 2 | 28 | 30 |
| **Total** | | | **27** | **269** | **296** |

Start with [`go1.0.1`](go-releases/2012.md#go101), then [`go1.0.2`](go-releases/2012.md#go102), [`go1.0.3`](go-releases/2012.md#go103), [`go1.1`](go-releases/2013.md#go11) and [`go1.1.1`](go-releases/2013.md#go111). Follow the **Next** link after each verified release. When the index ends, check for additional official releases before extending it. Never infer an ID from a date, language family or Cargo version.

### Plan verification

The 2026-12-31 review checked the 296 release IDs against the published dates and Git tags, then compared both trees for each entry. The annual plans contain 436 references to changed source files, API records, version files and tests pinned to the corresponding Go commits. The comparisons cover 22,154 added, 55,862 modified and 9,635 deleted paths, counted once per comparison. Of the 269 patches, 123 arrived after a newer series had shipped and need the [maintenance procedure](go-language-plan.md#maintenance-on-an-older-series).

When extending the index, check that each ID appears in exactly one annual heading. Follow the index link, compare the base, target, date, file counts and notes against the official records, and verify the source and test paths at that exact commit. Confirm the branch base, tag and next link, including transitions between years. Keep the last entry pointed at the official history until another stable release is confirmed. Refresh the counts and review date together.

## Establish the go1 baseline

Use the [Go 1 inventory and patch review](go1-baseline.md) to locate individual API records, package gaps and all 74 changed paths. The first port is the largest dependency. Gown 1.0.0 includes only part of Go 1 and already exposes some later constructs. A single escape-analysis fix cannot establish full `go1.0.1` behavior. Complete the following work inside `release/go1.0.1`. Keep the published Gown 1.0.0 compiler, assets, examples and tag available.

| Order | Implementation | Evidence before advancing |
|---|---|---|
| 1. Release identity | Use `go1.0.1` consistently in the [CLI](../cmd/gown/src/main.rs), [installed library](../cmd/gown/src/distribution.rs), [archive](../scripts/package.py), [qualification](../scripts/release.py) and [CI lookup](../scripts/verified_release.py). Keep Cargo metadata internal. | Check the branch suffix, installed version field and archive metadata against the upstream tag. Reject a changed prefix, missing patch or invented trailing zero. Preserve the existing publication restriction until an authorized binary publication. |
| 2. Inherited operations | Compare the [Go 1 specification](https://github.com/golang/go/blob/6174b5e21e73714c63061e66efdbe180e1c5491d/doc/go_spec.html), [source tree](https://github.com/golang/go/tree/6174b5e21e73714c63061e66efdbe180e1c5491d), [tests](https://github.com/golang/go/tree/6174b5e21e73714c63061e66efdbe180e1c5491d/test) and API records with the [Gown support matrix](compatibility.md#support-decisions). List each operation as matching, missing, changed by the safety model or exposed too early. | Link each operation to its owning Gown code, upstream reference, accepted case and boundary or rejection. Include language, built-ins, runtime, library packages and tools. Resolve every missing operation required by this tag. |
| 3. Grammar and types | Complete declarations, control flow, method sets, first-class functions, array and slice behavior, comparable map keys and interface operations. Reuse the [frontend](../compiler/gownc/src/frontend), [type checker](../compiler/gownc/src/sema) and [MIR](../compiler/gownc/src/mir). | Check the accepted spelling and inferred type, then the nearest invalid form and its first source span. Exercise imported declarations from a second package. |
| 4. Ownership and native calls | Classify each parameter and result by ownership, borrow duration and mutability. Lower captures, sends, deferred actions and native calls with explicit cleanup. Check safe and low-level boundaries independently. | Run the [memory checks](../tests/memory.py) and [C fixtures](../tests/platform). Reject provably invalid moves, escaping loans, overlapping exclusive access and known invalid bounds before producing any IR or binary. |
| 5. Runtime and libraries | Adapt the tagged implementations of scheduling, package initialization, I/O, strings, containers, reflection, errors, system calls and the remaining Go 1 packages. Reconcile each exported operation against [existing library code](../library). Port applicable tests and preserve license notices. | Test normal, empty, failing and canceled paths. Verify visible results and cleanup at O0 and O2. A placeholder package, a successful import or a rejected call cannot establish the operation. |
| 6. Toolchain and migration | Reproduce the tagged build, package, format, test and documentation operations through the [Gown CLI](../cmd/gown/src). Identify later features in current Gown, including binding-free range and generics. Retain reusable code internally and expose each operation only from its official introduction. | Run existing Gown consumers separately and document affected source and migration steps. Check both missing and premature capabilities before claiming parity. |
| 7. First patch | Apply the [go1 to go1.0.1 changes](go-releases/2012.md#go101), including capture analysis and every affected library and tool. Compare the resulting surface with the complete [go1.0.1 tree](https://github.com/golang/go/tree/2fffba7fe19690e038314d17a117d6b87979c89f). | Resolve each difference. Require the [release evidence](#verify-and-advance) for the final commit before moving to go1.0.2. |

## Review the complete change

Each release entry identifies an implementation starting point, concrete acceptance cases, the relevant Gown source or proposed location and the test suite to extend. Follow the full comparison for the rest of the work. A package may have many changes beyond the example. Release notes summarize intent, while the exact tagged source and tests determine what shipped. Treat the file links as starting points for investigation. Verify the symbol and final behavior before editing.

1. **Pin the comparison.** Check the two Go commit IDs against the [index](go-release-index.md). For initial releases, use the most recent release of the preceding series at that date. For a patch, use the previous published tag in that series. Keep upstream code in a separate project-local checkout to avoid importing Go tags into Gown.
2. **Account for the entire tree.** Review additions, modifications and removals, including generated data, vendored packages, documentation, tests, build inputs and distribution assets. The annual plans count paths over the complete trees with rename detection off. The index separately counts added and modified paths under `src/` and `test/`. A path can change in several releases. Neither count measures completion.
3. **Trace each operation.** Match the tagged symbol or test to its prior port. Reuse working code, port added behavior, adapt the changed logic and delete only functionality removed upstream. Check for renames and internal moves before removing anything. Explain an equivalent implementation, an incompatible runtime mechanism or a host-specific difference in the release record. Keep the original notices.
4. **Test the difference.** Capture the previous behavior, the target behavior and a nearby failure. Compare affected API files, compiler diagnostics, package calls and tool output in both directions. Keep a port that already meets the target when its tests establish equivalence. An upstream commit later reverted in that release is absent from the final behavior.
5. **Check the entire result.** Replay inherited tests and verify that the next release's behavior has not arrived early. Review any source breaks against the [1.0.0 compatibility record](release-plan.md#compatibility-after-100). Preserve Gown's memory guarantees even where Go allows aliases.

Use this example in the separate Go checkout under the project root. Substitute the exact comparison from the selected release. The first two commands identify the endpoints. The final comparison helps distinguish moves from removals.

```sh
git -C target/go rev-parse 'refs/tags/go1.0.3^{commit}'
git -C target/go rev-parse 'refs/tags/go1.1^{commit}'
git -C target/go diff --name-status --no-renames go1.0.3 go1.1
git -C target/go diff --find-renames go1.0.3 go1.1
```

### How to assign the remaining changes

Use the [eight project roles](../AGENTS.md#choosing-a-role) to review every area in the comparison. Existing file links in the annual plans identify current code. A path labeled **planned** names a destination that does not yet exist. Recheck its location in the active branch and reuse any port already introduced by an earlier release.

| Go source or behavior | Gown work in dependency order | Evidence |
|---|---|---|
| Specification, scanner, parser and formatter | Define a minimal example and expected diagnostic, then update [tokens and AST](../compiler/gownc/src/frontend), formatting, syntax documentation and the two manuals. | Accepted text, rejected neighbor, location, formatting twice and reparsing. |
| Compiler type checker, imports and exported data | Resolve packages, signatures, type identity and argument modes in [sema](../compiler/gownc/src/sema) before adding [MIR](../compiler/gownc/src/mir) operations. | Cross-package use, wrong argument, conflicting declaration and a consumer built from the installed toolchain. |
| Escapes, closures, interfaces, maps, slices and native pointers | Derive ownership from signatures. Update [borrow checking](../compiler/gownc/src/borrowck), move tracking and cleanup before [LLVM lowering](../compiler/gownc/src/llvm). | Lifetime boundaries, partial failure, drop order, aliases, alignment, allocation counts and no outputs on static failure. |
| SSA, assembly, linker and ABI | Reproduce the observable behavior with Gown first. Compare checked IR, O0, O2 and [native C layouts](../tests/platform). Reuse LLVM and the system linker where they satisfy the target. | Target architecture, object inspection where relevant, execution and a failing native declaration. Record unsupported architectures separately. |
| Runtime, channels, timers and synchronization | Adapt the [scheduler](../compiler/gownc/src/llvm/scheduler), runtime helpers and [task ownership rules](concurrency.md). Replace reliance on garbage collection with an explicit lifetime or transfer. | One and multiple workers, early wake, cancellation, bounded waiting, zero retained tasks and one cleanup per owner. |
| Standard packages and vendored dependencies | Locate the public entry in [the library](../library), port algorithms and fixtures, then adapt allocation, callback, error and native-resource behavior. Inspect generated inputs and upstream notices. | Input and output bytes, error identity, short read, partial write, cleanup and public API coverage. Use controlled local fixtures for networking and system boundaries. |
| Commands, modules, tests and distribution | Update [project resolution](../cmd/gown/src/project.rs), command parsing, [test driver](../cmd/gown/src/testing.rs) and packaging only where the tagged delta requires it. | Recorded arguments, output, exit code, clean installation, dependency selection and unchanged user files on failure. |
| Test-only or distribution-only changes | Compare the fixture, build environment and delivered artifact independently. Preserve a version-only release even if source code is identical. | Record the exact diff, affected consumer, relevant artifact and a test showing the expected change or unchanged behavior. |

## Verify and advance

- For every affected operation, record expected success, failure or boundary behavior and its source. For a static violation, require a clear cause, primary span and related ownership location from `check`, `emit-llvm`, `build` and `run`. Require no new output and leave existing files intact. Test dynamic guards separately.
- Run [GitHub Actions](../.github/workflows/desktop.yml) on the final SHA. Require desktop and clean installation checks on Windows, Linux (Ubuntu) and macOS. Require regression, sanitizer and fuzz jobs on Ubuntu and macOS, plus archive verification for all three hosts. Check the relevant steps even if the workflow summary is green. A pending host stays pending.
- Follow the [branch and tag procedure](../CONTRIBUTING.md#release-branches). For a normal release, fast-forward `main` to the tested revision. For an [older maintenance release](go-language-plan.md#maintenance-on-an-older-series), integrate the maintenance history separately and retain the newer line. Verify remote `main`, the exact annotated tag and the removal of the two matching branch copies.
- Save the [release record](go-release-progress.md#record-for-each-release), then start the next official release immediately during active development. Honor a pause or scope limit. A documentation commit has no release tag.
