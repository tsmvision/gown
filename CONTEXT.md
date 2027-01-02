# Gown project context

[Go-style APIs](docs/go-api.md) · [25 API cases](tests/contracts/go-api.json) · [Runnable example](examples/counter.gown)

## User goals

- The project is called Gown. Run all builds and checks from the repository root.
- Follow the [Go command conventions](docs/cli.md) for every CLI command, including flag placement, usage, help formatting, standard streams and exit status. Use `gown version` for the release and host. Match Go’s unknown-flag behavior for top-level `-v`, `-V` and `--version`.
- Maintain the [standard library](docs/standard-library.md) with the compiler under the same GitHub revision. Adapt the latest stable Go source and its tests. Ship the dependencies and register each port for ordinary imports.
- After completing the current library, CLI and installation work, create [about twenty runnable projects](docs/example-projects.md) in the existing root `examples/` directory. Include REST endpoints, refer to official Go examples where available and document how to run and test every project.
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

On 2026-12-31 the owner selected the latest stable Go release as the direct basis for Gown. The old 296-release sequence is retired. Preserve the useful unmerged work at [2d4b48d](https://github.com/tsmvision/gown/commit/2d4b48d77d5abc4c3d1e72e6242424c1cfb90b31) and continue on `release/go1.27.5`. Read the [current checkpoint](docs/go-release-progress.md) first.

### Owner requirements and checks

| Requirement | Where to verify it |
|---|---|
| Start from the latest stable Go implementation, release notes and tests. Keep the official release ID and record the source commit. | [Selection and update policy](docs/go-language-plan.md), [source manifest](upstream/go1.27.5/source.json) and [source verification](docs/testing.md#stable-go-source-verification) |
| Keep familiar Go syntax, packages and concurrency. Adapt existing code where practical. Go source compatibility is outside the goal. | [Reuse record](docs/go-reuse.md), [compiler](docs/architecture.md), [concurrency](docs/concurrency.md) and [language specification](docs/language.md) |
| Enforce Rust-style ownership and borrowing without GC or implicit copies. Fail compilation for provable safety violations with a cause, source location and no output. Keep C/C++-style memory, layout and native control explicit. | [Memory model](docs/memory-model.md), [native boundary](docs/platform-abi.md) and [acceptance cases](docs/go-implementation-plan.md) |
| Divide the work into reviewable units. Show a demonstration, failing example and remaining limits after every four items. Keep working without waiting for routine approval. | [Eight stages and 32 work items](docs/go-implementation-plan.md) and [continuous workflow](AGENTS.md#continuous-roadmap-work) |
| Test Windows, Linux and macOS through GitHub Actions. Exclude boards. Check the same revision, installations and archives before crediting completion. | [Desktop acceptance](docs/testing.md#desktop-acceptance), [workflow](.github/workflows/desktop.yml) and [evidence](docs/go-release-progress.md) |
| Maintain English project documents and synchronized Markdown and single-page HTML manuals. No PDF is required. When requested documentation is complete, send a separate, visible completion notification in Korean with a progress graphic and links. A routine work update alone is insufficient. Show documentation and implementation separately. | [Markdown](docs/gown-one-page.md), [HTML](docs/gown-one-page.html) and [project checks](scripts/check-project.py) |
| Report in Korean every active New York hour, including during checks. Show the stage, item, two progress bars, current task ETA with basis and confidence, release outlook and per-host evidence. | [Report format and calculation](docs/roadmap.md#hourly-report) and [tracked checkpoint](docs/go-release-progress.md#current-checkpoint) |
| Use a release branch, commit and push checkpoints, verify the remote, then merge, tag and remove the matching completed branch after acceptance. | [Release procedure](CONTRIBUTING.md#release-branches) and [release evidence](docs/release-plan.md#release-evidence) |
| Keep project work and generated files inside the repository. Use Git for repository metadata. Leave `.codex`, global settings and unrelated files untouched. | [Environment setup](CONTRIBUTING.md) and [working instructions](AGENTS.md) |
| Save progress and pending work on `stop` or `pause`. Continue from the first open item on `resume`. | [Handoff procedure](docs/go-release-progress.md#resume-in-order) |

The work list and verification procedure describe planned behavior. Only accepted evidence certifies implementation. Keep the Go source tag, Gown development branch, tested SHA and published Gown release distinct.

## Hourly reporting

The active goal is to port the Go standard library to Gown. Use the [graphical format](docs/roadmap.md#standard-library-follow-up) in Korean on every New York hour during active work. Report even during compilation, pushes and hosted checks. Show the release number and ordinal, the [current package and position](docs/stdlib-order.json) out of 180, compiler-checked references over the pinned public API count with a bar, breakdown and remaining count, the current library step out of 14 on its own line, an explicitly labeled estimate and bar within that step only, the estimated finish with basis and confidence, separate path counts out of 180 for development, the last fully verified build and the installed build, and per-host evidence. Keep the completed 32-item release separate. Record each delivered hour and the next deadline in the [English log](docs/go-release-progress.md#standard-library-hourly-log) and the local tracker. A preview does not change the schedule. Save the handoff when paused. Resume work immediately on request.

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
