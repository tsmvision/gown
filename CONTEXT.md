# Gown project context

[Go-style APIs](docs/go-api.md) · [25 API cases](tests/contracts/go-api.json) · [Runnable example](examples/counter.gown)

## User goals

- The project is called Gown. Run all builds and checks from the repository root.
- Keep the syntax, names, package layout, call order and error handling familiar to Go developers. Use [existing Go code and tests](docs/go-reuse.md) as the starting point. Preserve working logic and adapt, add or remove code to satisfy Gown's rules. Source compatibility with Go is outside the goal.
- Provide the [low-level control](docs/go-reuse.md#systems-programming) familiar to C and C++ developers over storage, integer widths, layout, alignment, binary data and native calls. Keep unsafe operations isolated.
- Adopt Rust-style ownership and borrowing to manage memory without a garbage collector. Use LLVM where possible to reduce the amount of custom code generation.
- Target performance comparable to Rust, C and C++. Consider the systems programming workloads these languages serve.
- For this version, build and run Gown on Windows, Linux and macOS. Verify the same source programs, native outputs and compile-time failures on each host. Physical boards, peripherals and interrupts are outside the current release scope.
- Prefer [GitHub Actions](.github/workflows/desktop.yml) for Windows, Ubuntu and macOS. Use the hosted results for the exact revision and avoid duplicate local runs on macOS or in OrbStack.
- Preserve Go's concurrency model and familiar `go`, `chan`, `<-`, `close`, `range` and `select` syntax. The [concurrency proposal](docs/concurrency.md) applies Gown's compile-time ownership checks at task and message boundaries.

## Plan to 1.0

The [release plan](docs/release-plan.md) is complete through [1.0.0](docs/release-plan.md#final-distribution). It covers concurrency, types, libraries, project tools, networking, native integration and installation. The [worker example](examples/worker.gown) sends integers through buffered and unbuffered channels. Use the [language specification](docs/language.md) for implemented behavior.

## After 1.0.0

Read the [current checkpoint](docs/go-release-progress.md#current-checkpoint) first. The [per-release implementation plans](docs/go-implementation-plan.md) link each upstream change to its Gown work and acceptance cases. Keep the plan, active implementation and verified releases distinct.

Keep the existing releases through 1.0.0. For each [official Go release](docs/go-release-index.md) after that point, use its [exact identifier and feature set](docs/go-language-plan.md#version-policy). Copy the full Go tag for the Gown release name and annotated tag, including the prefix and all components as in `go1.1`, `go1.1.1` and `go1.21.0`. Start with the matching Go sources, release notes and tests. Carry forward unchanged functionality and adapt only the changes needed for that version and Gown's safety and native access rules. Check for both missing and premature features.

The owner activated the [next series](docs/go-language-plan.md#release-workflow) on 2026-12-31. Verify every release on Windows, Linux (Ubuntu) and macOS with GitHub Actions. After verification, integration, tagging and branch cleanup, immediately continue to the next official release without waiting for another instruction.

## Hourly reporting

The owner requested an update at every New York hour, including during active edits, builds, pushes and hosted checks. Use the [hourly format](docs/roadmap.md#hourly-report) in Korean. Include the current release number and ordinal / total, a graphical percentage, the current task and the estimated completion times for the task and release. Report inherited Go 1 gaps separately from changes in the current tag. Base timing on comparable completed work. Keep the release date pending when evidence is insufficient. Record the last delivery and next deadline. On `stop` or `pause`, preserve the report state with the handoff. On `resume`, reconcile the clock, take the first unfinished step and continue reporting.

## Continuing development

From 0.6.0 onward, develop on a separate [release branch](CONTRIBUTING.md#release-branches) for each version. Merge a completed, verified release into `main` and push its annotated Git tag. After confirming the remote tag, remove the completed branch from GitHub and the local repository. Keep the tag, commit and verification details. Preserve unfinished branches across pauses. For `stop` or `pause`, save completed and pending work in the [tracked record](docs/go-release-progress.md#resume-in-order). On `resume`, check Git and hosted jobs and continue from the first open item.

Use the [continuous workflow](AGENTS.md#continuous-roadmap-work) and the [next implementation unit](docs/roadmap.md#next-implementation-unit) whenever work resumes. After reviewing local changes and the remote branch, continue through successive units within the active plan. A clean checkout, a completed phase or a progress report still leaves the next open item to do. Follow any new user direction immediately.

## Implementation

The [CLI](cmd/gown/src/main.rs) calls a [Rust compiler](compiler/gownc/src/lib.rs) for entry files and explicitly mapped local source packages. The compiler parses source, checks types, lowers to MIR, checks ownership and emits LLVM IR. Clang produces native code.

Run `make test smoke` to check language behavior, execution and diagnostics. `make demo` prints 40 and 42. Pass small integers by value as in `next(n int)` and mark changes to the caller's storage with `bump(&mut n)`. In the [borrowing example](examples/borrowing.gown), `r := &a` grants read access. After the last use of `r`, `p := &mut a` grants exclusive access. Because `read` expects `&int`, `read(a)` automatically borrows for reading.

## Current work and remaining goals

- Check the [complete manual](docs/gown-one-page.html) and [language specification](docs/language.md) for executable syntax. The [README](README.md) links to the developer guides.
- The [eight agent definitions](AGENTS.md) use one TOML file per role. The [seven-phase plan](docs/roadmap.md) pairs the lead with three specialists when parallel work is requested.
- Keep work inside the project root. The [development guide](CONTRIBUTING.md) covers temporary files and caches. `make verify` checks the language, CLI, memory behavior, design data and static analysis. The [desktop check](tests/desktop.py) covers the three release hosts. Ubuntu and macOS also run sanitizer and fuzz tests. See the [test guide](docs/testing.md) for optional ABI, benchmark and emulation runs.
- The compiler now checks control flow, field borrows, buffer moves, shared results from one borrowed input and provable bounds violations. All source errors must stop compilation before IR emission, linking or execution. Report the cause and source locations, including relevant earlier borrows and moves. Scalar and pointer C calls, bundled packages, scalar generics and a freestanding Thumb image have dedicated checks. The compiler checks owned files, scanners, maps, strings and rows. Structs can designate a shared [cleanup method](examples/cleanup.gown) with an optional [error result](examples/fallible-cleanup.gown). Physical board execution remains open. Benchmark measurements on one host cannot establish the proposed 10% goal across workloads.
- The [early design artifacts](docs/history/outputs/) and [Go comparisons](docs/history/work/) provide historical context. The [API runner](tests/api.py) verifies all 25 original cases. HTTP and SQL use offline fixtures. Named workers accept scalar values, channel handles and transferable owners. Detached borrows fail before code generation.
