# Gown

[Language manual](docs/gown-one-page.md) · [Offline HTML manual](docs/gown-one-page.html) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/roadmap.md)

Gown is an experimental systems language that combines Go-style declarations with Rust-style borrowing. The compiler is written in Rust. It checks borrows, emits LLVM IR, and uses Clang to produce a native executable. Gown programs run without a garbage collector.

## A first program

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

## Build and run

You need Rust and Cargo 1.68 or later, Make, Clang with LLVM opaque pointer support, and a host linker. Run these commands from the project root.

```sh
mkdir -p target/tmp
export TMPDIR="$PWD/target/tmp"
make build
./target/debug/gown run examples/hello.gown
make demo
```

The first program prints `Hello, Gown!`. The demo runs [counter.gown](examples/counter.gown) and prints `40` and `42` on separate lines.

To check a file or inspect the generated code without running it, use `./target/debug/gown check FILE` or `./target/debug/gown emit-llvm FILE`. Set `GOWN_CLANG` to select a Clang executable.

The [local package example](examples/local/main.gown) prints `42`. All four CLI commands accept repeated `--package PATH=FILE` mappings. For offline directory lookup, run `./target/debug/gown run examples/local/discovery.gown --package-root examples/local`. Explicit mappings take precedence. Select an exact local version with `--package-version demo/pricing=v1.0.0` under the same root. See the [versioned example](examples/local/versioned.gown). [Imported generics](examples/local/generic.gown) support explicit and inferred scalar type arguments. [Imported structs](examples/local/records.gown) keep their method permissions and automatic cleanup.

```sh
./target/debug/gown run examples/local/main.gown --package demo/counter=examples/local/counter.gown --package demo/math=examples/local/math.gown
```

## Compiler status

| Area | Available in the bootstrap compiler | Planned |
|---|---|---|
| Language | [File constants](examples/constants.gown), [`iota` groups](examples/constant-groups.gown), functions, `int`, [`uint32`](tests/pass/uint32.gown), [integer conversions](examples/conversions.gown), [division and remainder](examples/division.gown), `bool`, [structs and methods](examples/fields.gown), [fixed arrays and loops](examples/arrays.gown), [maps](examples/maps.gown) and [map snapshots](examples/map-clone.gown), [multiple results and JSON integers](examples/json.gown), [unsigned JSON values](examples/json-uint32.gown), [named results](examples/named-results.gown), [partial discards](examples/discard-results.gown), [conditional initializers](examples/if-results.gown), [strings and file reads](examples/read-file.gown), [borrowed text results](examples/text-views.gown), [tagged JSON records and contextual errors](examples/load-user.gown), `if`, [`switch`](examples/switch.gown), `println`, [bundled packages and scalar generics](examples/packages.gown), [aliases and slice operations](examples/imports.gown), [binary search](examples/binary-search.gown), [32-bit reads](examples/byte-order.gown) and [writes](examples/write-word.gown), [decimal parsing](examples/atoi.gown), [string search](examples/string-search.gown), [single-byte search](examples/index-byte.gown), [Unicode trimming](examples/trim-space.gown), [byte search and comparison](examples/bytes.gown), [generic borrows](examples/generic-borrows.gown) and [scalar type sets](examples/type-sets.gown), [local source packages](examples/local/) and [imported](examples/local/callbacks.gown) and [generic callbacks](examples/generic-callbacks.gown) | Remote module resolution and generic methods |
| Memory | Shared and exclusive borrows, last uses across branches and loops, [owned buffers and views](examples/buffers.gown), [shared subranges](examples/subranges.gown), [range loops](examples/range.gown), [explicit buffer copies](examples/copy.gown), [returned views and copies](examples/views.gown), moves and automatic cleanup of owned strings, records, buffers, maps and files, [deferred closes](examples/first-line.gown), [file-owning records](examples/file-record.gown), [automatic `@drop` methods](examples/cleanup.gown), [fallible cleanup](examples/fallible-cleanup.gown), [deferred struct cleanup](examples/deferred-cleanup.gown) and [reader and scanner lifetimes](tests/pass/scanner.gown) | General `defer` |
| Host services | [Offline HTTP routes and noncapturing callbacks](examples/http.gown), [single-row SQL test drivers](examples/sql.gown) | Network listeners, database connections and general closures |
| Native code | LLVM IR, host executables, [scalar and pointer C interfaces](tests/platform/bridge.gown), [borrowed C structs](tests/platform/layout.gown), [mixed-width fields](examples/mixed-fields.gown), [fixed array pointers](tests/platform/arrays.gown), [event](examples/callback-events.gown), [unary](examples/callbacks.gown) and [binary callbacks](examples/binary-callbacks.gown), allocator selection and [Cortex-M4 core IR](tests/platform/core.gown) | By-value C structs and physical board validation |

A source error stops `check`, `emit-llvm`, `build` and `run` before code generation. [Diagnostics](docs/diagnostics.md) show the offending expression and related ownership locations. Runtime guards handle bounds and allocation failures that depend on execution.

Gown follows Go naming and calling conventions. It does not import Go packages or link the Go runtime. The [roadmap](docs/roadmap.md) tracks language features and performance goals.

## Verification

`make verify` runs Rust tests, native CLI tests at two optimization levels, allocation and release counts, documentation and API contract checks, rustfmt and Clippy. It requires Python 3.11 or later and the Rust formatting and lint components. `make platform` tests Gown-generated and handwritten IR for C calls and Cortex-M4 object generation.

The [test guide](docs/testing.md) covers `make sanitize`, `make fuzz` and all 25 API cases. Run `make bench` to compare Gown, C, C++ and Rust on [eleven workloads](docs/testing.md#cross-language-benchmarks) including array sums, text search, allocation, [subrange copies](tests/bench/window.gown), [32-bit byte order](tests/bench/words.gown), [borrowed records](tests/bench/record.gown) and [guarded writes](tests/bench/guard.gown).

The [embedded guide](docs/platform-abi.md) explains optional local tools for `make embedded`, which runs freestanding O0 and O2 images with a [simulated device](tests/platform/device.gown) in a Thumb instruction emulator, including [synthetic interrupt delivery](docs/platform-abi.md#synthetic-interrupt-delivery).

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
