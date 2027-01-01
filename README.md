# Gown

[Language manual](docs/gown-one-page.md) · [Offline HTML manual](docs/gown-one-page.html) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/roadmap.md) · [Plan to 1.0](docs/release-plan.md)

Gown is a systems language. It adapts Go code and familiar syntax to Rust-style ownership and borrowing, with C/C++-style control over binary data, layout and native calls. The compiler is written in Rust. It checks borrows, emits LLVM IR, and uses Clang to produce a native executable. Gown programs run without a garbage collector.

This version targets **Windows, Linux and macOS**. The [verified releases](docs/release-plan.md#verified-milestones) record each tagged revision and its checks on all three hosts. Build the compiler on each host and use it to create programs for that host. The [desktop checks](docs/testing.md#desktop-acceptance) run the same programs and compile-time errors on all three systems.

The [release plan from 0.1.0 to 1.0.0](docs/release-plan.md) starts with [Go-style tasks and channels](docs/concurrency.md). The [worker example](examples/worker.gown) sends `42` with channel capacities zero, one and eight.

**Gown go1.27.5** adapts [Go 1.27.5 source](docs/go-language-plan.md#source-verification) to Gown's ownership, borrowing and native access rules. The version identifies the source baseline. The [manual](docs/gown-one-page.md) defines the supported Gown language. Go source compatibility is outside the project goal.

The [plan](docs/go-implementation-plan.md) has **32 work items in eight stages**. Review the running example after every four items. The [progress record](docs/go-release-progress.md) tracks accepted work, the current check and how to resume. Build and test on Windows, Ubuntu and macOS using [GitHub Actions](.github/workflows/desktop.yml).

## A first program

See [CLI conventions](docs/cli.md) for command syntax and [the standard library](docs/standard-library.md) for the available imports, source layout and porting plan.

Pass a small integer by value when a function only needs the number. Use `&mut` when the function needs to change the caller's variable. This program prints `42`.

```gown
package main

func next(n int) int {
	return n + 1
}

func bump(n &mut int) {
	*n = next(*n)
}

func main() {
	n := 41
	bump(&mut n)
	println(n)
}
```

In the [borrowing example](examples/borrowing.gown), `r := &a` grants read-only access. After the last use of `r`, the program can borrow `a` exclusively with `p := &mut a` and write through `*p`.

## Gown go1.27.5

The [release notes](docs/release-notes.md) cover changes from [Gown 1.0.0](docs/release-plan.md#final-distribution). Use the [release page](https://github.com/tsmvision/gown/releases/tag/go1.27.5) for the tagged desktop downloads. Check the [evidence report](https://github.com/tsmvision/gown/releases/download/go1.27.5/evidence.json) for the exact revision, compilers, workload measurements and archive checksums. During qualification, use the [progress record](docs/go-release-progress.md) to distinguish a candidate from a published tag.

## Compatibility

See [migrating to go1.27.5](docs/migration.md) for changes from earlier Gown versions. The [support matrix](docs/compatibility.md) connects the grammar and diagnostic codes to working examples and rejected programs. It identifies experimental features and deferred proposals separately.

## Install a distribution

On Apple silicon with macOS 26 or later, use the [Homebrew formula](docs/install.md#homebrew-on-apple-silicon) from the [public Gown tap](https://github.com/tsmvision/homebrew-gown). Homebrew installs LLVM with Gown. Gown automatically selects its Clang and the macOS SDK from Xcode or Apple’s Command Line Tools.

```sh
brew install tsmvision/gown/gown
gown version
```

Use the [host installation guide](docs/install.md) to verify the checksum and extract the archive for your host. Keep the previous version alongside the new one until the project builds and tests pass. The distributed compiler and the programs it builds run without Python.

## Build and run

Install Rust and Cargo 1.68 or later, Clang with LLVM opaque pointer support and a native linker. Run commands from the project root. Use the [development guide](CONTRIBUTING.md) for test prerequisites and project-local caches.

### Linux and macOS

```sh
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"
cargo build --workspace --locked --offline
./target/debug/gown run examples/hello.gown
./target/debug/gown run examples/counter.gown
```

### Windows

Use PowerShell with the MSVC Rust toolchain, LLVM Clang and Visual Studio C++ Build Tools with a Windows SDK. Put `clang.exe` on the executable search path or set `GOWN_CLANG`.

```powershell
New-Item -ItemType Directory -Force target/tmp | Out-Null
$env:TEMP = (Resolve-Path target/tmp).Path
$env:TMP = $env:TEMP
cargo build --workspace --locked --offline
.\target\debug\gown.exe run examples/hello.gown
.\target\debug\gown.exe run examples/counter.gown
```

### Expected results

The first program prints `Hello, Gown!`. The demo runs [counter.gown](examples/counter.gown) and prints `40` and `42` on separate lines.

To check a file or inspect the generated code without running it, use `./target/debug/gown check FILE` or `./target/debug/gown emit-llvm FILE`. Set `GOWN_CLANG` to select a Clang executable.

The [local package example](examples/local/main.gown) prints `42`. The `check`, `emit-llvm`, `emit-header`, `doc`, `build`, `run` and `test` commands accept repeated `--package PATH=FILE` mappings. For offline directory lookup, run `./target/debug/gown run examples/local/discovery.gown --package-root examples/local`. Explicit mappings take precedence. Select an exact local version with `--package-version demo/pricing=v1.0.0` under the same root. See the [versioned example](examples/local/versioned.gown). [Imported generics](examples/local/generic.gown) support explicit and inferred scalar type arguments. [Imported structs](examples/local/records.gown) keep their method permissions and automatic cleanup.

```sh
./target/debug/gown run examples/local/main.gown --package demo/counter=examples/local/counter.gown --package demo/math=examples/local/math.gown
```

The [shop example](examples/shop/gown.mod) combines two entry files, a local package and a pinned dependency. Run `./target/debug/gown run examples/shop` to print the initialization order followed by `42`. Pass a directory to include the other source files in the package. See [package and manifest rules](docs/language.md#local-modules).

Use `./target/debug/gown fmt -check examples/shop` to preview formatting changes. Run `./target/debug/gown test examples/checks` to exercise a worker and a collection as [Gown tests](examples/checks/check_test.gown). Add `-v` after `test` for [per-test results](docs/cli.md#test-output). See [formatting and testing](docs/language.md#formatting-and-testing) for test selection and time limits.

[Binary file output](examples/copy-file.gown) uses `io.Copy`, an owned `os.File` and explicit close results. The [stream suite](tests/streams.py) runs this example in a temporary directory to avoid overwriting existing files. The [multi-reader example](tests/pass/go-multi.gown) checks that a final byte arrives once, even when its reader reports EOF in the same call.

The [configuration converter](examples/convert/main.gown) reads `input.json`, checks required fields in a separate package and writes `output.json` on success. Run it in a disposable directory. [Typed diagnostics](docs/diagnostics.md#json-decode-errors) distinguish missing fields from invalid values.

Run `gown run examples/tcp.gown` for a [loopback exchange](examples/tcp.gown). The listener binds an ephemeral port. The server task owns its connection and echoes an exact byte frame. Read about [deadlines and cancellation](docs/language.md#tcp-streams).

Run `gown run examples/service.gown` to compare the same route in memory and on loopback. This [HTTP/1.1 subset](docs/language.md#http-services) serves one GET per connection with bounded headers, response bytes, concurrent connections and I/O time.

Use `gown emit-header examples/native --lib --allocator external` to generate C declarations. The [two-way example](examples/native/) passes a record by reference, calls back synchronously and pairs external allocations with releases. See the [build instructions](docs/language.md#libraries-and-c-calls).

Use `gown doc examples/convert/config` to inspect an API, `gown check FILE --diagnostics json` to collect source diagnostics and `gown build FILE --debug` to preserve [entry-package source locations](docs/language.md#diagnostics-and-api-documentation).

The hosted [combined workload](docs/testing.md#release-workload) compares each build with the pinned 0.21.0 baseline on each desktop host. It records allocation failures separately from successful measurements.

## Compiler status

| Area | Available in Gown 1.0 | Outside the 1.0 contract |
|---|---|---|
| Language | [File constants](examples/constants.gown), [`iota` groups](examples/constant-groups.gown), functions, [integer widths](examples/widths.gown), [floating-point arithmetic](examples/floats.gown), [decimal text](examples/decimal.gown), [bit masks and shifts](examples/bits.gown), [integer conversions](examples/conversions.gown), [division and remainder](examples/division.gown), `bool`, [structs and methods](examples/fields.gown), [fixed arrays and loops](examples/arrays.gown), [maps](examples/maps.gown), [runtime keys and grouped buffers](examples/names.gown) and [map snapshots](examples/map-clone.gown), [multiple results and JSON integers](examples/json.gown), [unsigned JSON values](examples/json-uint32.gown), [named results](examples/named-results.gown), [partial discards](examples/discard-results.gown), [conditional initializers](examples/if-results.gown), [strings and file reads](examples/read-file.gown), [borrowed text results](examples/text-views.gown), [tagged JSON records and contextual errors](examples/load-user.gown), `if`, [`switch`](examples/switch.gown), `println`, [bundled packages and scalar generics](examples/packages.gown), [aliases and slice operations](examples/imports.gown), [binary search](examples/binary-search.gown), [unaligned 16-, 32- and 64-bit packets](examples/packets.gown), [decimal parsing](examples/atoi.gown), [string search](examples/string-search.gown), [single-byte search](examples/index-byte.gown), [Unicode trimming](examples/trim-space.gown), [byte search and comparison](examples/bytes.gown), [generic borrows](examples/generic-borrows.gown) and [scalar type sets](examples/type-sets.gown), [generic records and methods](examples/generic-records.gown), [integer and buffer queues](examples/queue.gown), [borrowed interfaces](examples/interfaces.gown), [readers and writers](examples/streams.gown), [local source packages](examples/local/) and [imported](examples/local/callbacks.gown) and [generic callbacks](examples/generic-callbacks.gown) | Remote module resolution and method-specific type parameters |
| Memory | Shared and exclusive borrows, last uses across branches and loops, [owned buffers and views](examples/buffers.gown), [arrays and slices of owners](examples/owners.gown), [nested records](examples/nested.gown), [shared subranges](examples/subranges.gown), [range loops](examples/range.gown), [explicit buffer copies](examples/copy.gown), [returned views and copies](examples/views.gown), moves and automatic cleanup of owned strings, records, buffers, maps and files, [deferred closes](examples/first-line.gown), [file-owning records](examples/file-record.gown), [automatic `@drop` methods](examples/cleanup.gown), [fallible cleanup](examples/fallible-cleanup.gown), [deferred struct cleanup](examples/deferred-cleanup.gown) and [reader and scanner lifetimes](tests/pass/scanner.gown) | General `defer` |
| Host services | [Offline HTTP routes and noncapturing callbacks](examples/http.gown), [single-row SQL test drivers](examples/sql.gown), [IPv4 listeners and streams](examples/tcp.gown), [HTTP services](examples/service.gown) | Persistent HTTP connections, database connections and general closures |
| Concurrency | [Scalar channels](examples/channels.gown), [named workers](examples/worker.gown), [worker literals](examples/closure.gown), [owned messages](examples/channel-transfer.gown), [`select`](examples/select.gown), [cancellation](examples/cancel.gown), [timers](tests/pass/deadlines.gown), [deferred calls](examples/defer.gown), [wait groups](examples/wait-group.gown) and [lifetime checks](compiler/gownc/tests/tasks.rs) | [Lightweight scheduling](docs/release-plan.md#concurrency) |
| Native code | LLVM IR, host executables, [scalar and pointer C interfaces](tests/platform/bridge.gown), [borrowed C structs](tests/platform/layout.gown), [mixed-width fields](examples/mixed-fields.gown), [fixed array pointers](tests/platform/arrays.gown), [event](examples/callback-events.gown), [unary](examples/callbacks.gown) and [binary callbacks](examples/binary-callbacks.gown), allocator selection and [Cortex-M4 core IR](tests/platform/core.gown) | By-value C structs |

A source error stops `check`, `emit-llvm`, `emit-header`, `build` and `run` before code generation. [Diagnostics](docs/diagnostics.md) show the offending expression and related ownership locations. Runtime guards handle bounds and allocation failures that depend on execution.

Gown follows Go naming and calling conventions. Contributors [adapt existing Go implementations and tests](docs/go-reuse.md) to Gown. Go source compatibility is outside the project's goals. Native Gown builds run without a Go toolchain or linked Go runtime. The [roadmap](docs/roadmap.md) tracks language features and performance goals.

Host programs with `go` launches use the [lightweight scheduler](docs/scheduler.md). Set `GOWN_WORKERS=1` to exercise cooperative handoffs on a single ordinary worker or pass `--tasks native` to `build` or `run` for the thread-per-task baseline. Sequential programs start without a scheduler.

## Verification

Develop each version on its own [release branch](CONTRIBUTING.md#release-branches). After all checks pass, integrate the release into `main` and tag the tested commit. For example, `release/go1.21.0` produces `go1.21.0`. Existing tags through `v1.0.0` stay unchanged. Verify the remote tag, then remove the completed branch locally and on GitHub. Use the tag to retrieve that release.

[GitHub Actions](https://github.com/tsmvision/gown/actions/workflows/desktop.yml) runs the [desktop workflow](.github/workflows/desktop.yml) on Windows Server 2025, Ubuntu 24.04 and macOS 26 for each release branch push. On `main`, it reuses a complete release run for the identical commit or runs all checks again. All three desktop jobs build and test the compiler, run the CLI, execute the generated binaries and check that invalid inputs fail before linking. Ubuntu and macOS also run `make verify`, `make sanitize` and `make fuzz`.

A native Windows build defaults to `build/<stem>.exe`. Linux and macOS use `build/<stem>`. An explicit `-o` path is used as written.

Python drives the [desktop tests](tests/desktop.py), compares diagnostics and program output, and [counts allocations and releases](tests/memory.py). The [installation tests](tests/installed.py) check that each archive contains no Python files and can build earlier Gown applications. Run `cargo build --workspace --locked --offline` to build the compiler and CLI without the Python test suite.

`make verify` runs Rust tests, native CLI tests at two optimization levels, allocation and release counts, documentation and API contract checks, rustfmt and Clippy. It requires Python 3.11 or later and the Rust formatting and lint components. `make platform` tests Gown-generated and handwritten IR for C calls and Cortex-M4 object generation.

The [test guide](docs/testing.md) covers `make sanitize`, `make fuzz` and all 25 API cases. Run `make bench` to compare Gown, C, C++ and Rust on [eleven workloads](docs/testing.md#cross-language-benchmarks) including array sums, text search, allocation, [subrange copies](tests/bench/window.gown), [32-bit byte order](tests/bench/words.gown), [borrowed records](tests/bench/record.gown) and [guarded writes](tests/bench/guard.gown).

[Embedded experiments](docs/platform-abi.md) are optional. This release requires no board, emulator or cross-compiler.

## Developer guide

For ongoing development, follow the [continuous workflow](AGENTS.md#continuous-roadmap-work). Each verified change advances the [roadmap](docs/roadmap.md#next-implementation-unit). Continue with the next open item in the same run.

| Task | Resources |
|---|---|
| Write and debug Gown | [English manual](docs/gown-one-page.md) · [Language specification](docs/language.md) · [Diagnostics](docs/diagnostics.md) · [Examples](examples/) |
| Work on the compiler | [Build and CLI guide](CONTRIBUTING.md) · [Architecture and MIR](docs/architecture.md) · [Memory model](docs/memory-model.md) |
| Design packages and targets | [Go-style APIs](docs/go-api.md) · [Runtime](docs/runtime.md) · [Platforms and ABI](docs/platform-abi.md) |
| Evaluate changes | [Testing and benchmarks](docs/testing.md) · [25 API design cases](tests/contracts/go-api.json) |
| Coordinate development | [Project context](CONTEXT.md) · [Eight agent roles](AGENTS.md) · [Development phases](docs/roadmap.md) |

The English manual separates implemented syntax from proposed language and package features.
