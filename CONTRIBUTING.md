# Development and contribution guide

## Release branches

Use one branch per release. Starting with `go1.0.1`, copy the [official Go release ID](docs/go-language-plan.md#version-policy) exactly as the Gown release name and annotated Git tag. Prefix the work branch with `release/`. For example, `release/go1.1` produces `go1.1` and `release/go1.21.0` produces `go1.21.0`. Keep the earlier tags through `v1.0.0`.

1. **Start or resume.** Check the worktree, index, upstreams, remote URL and remote heads. When the branch exists, continue there. For a new branch, start from the verified, up-to-date `main` or the previous Gown tag of the affected series for a maintenance patch. Keep local edits and unrelated staging intact. Save the release branch, its head, the base on `main`, pending checks and next step when pausing.
2. **Develop and verify.** Commit implementation, examples, diagnostics, English documentation and release metadata on the release branch. Review explicit paths and run `git diff --cached --check` before each commit. Push only that branch, confirm its remote SHA and follow [hosted verification](#hosted-verification). Fix failures on the same branch. Keep `main` at its last integrated revision while any release requirement is open.
3. **Integrate.** Confirm all [release evidence](docs/release-plan.md#release-evidence) for the exact remote branch tip. Recheck both remote heads. If `main` advanced independently, integrate it into the release branch first, resolve any conflicts without discarding others' work and verify the resulting revision again. Fast-forward `main` to the verified tip and confirm the remote after pushing. A changed tip requires a fresh check.
4. **Tag.** Create and push the annotated tag with the exact release ID only after the verified revision is on remote `main`. Compare the dereferenced remote tag with the tested SHA. Keep the tag and record the commit and hosted check links.
5. **Remove the completed branch.** Check that the local and remote tips of the release branch still equal the tagged commit and that both copies of `main` contain it. Delete that specific remote branch with a lease on its verified SHA, then delete its local branch with `git branch -d`. Confirm both are gone and the remote tag still resolves to the same commit. If a tip has advanced, preserve the new work and check it before any deletion. When resuming, skip a copy already removed. Never delete unrelated branches or move a published tag.
6. **Continue.** The original plan ended at `v1.0.0`. Once the owner starts the [Go release workflow](docs/go-language-plan.md#release-workflow), save the completed release and immediately open the branch for the next [official entry](docs/go-release-index.md) within scope. Finish pending checks and branch cleanup before advancing. No new approval is required between versions.

Never derive a public release ID from Cargo. Verify the Go tag in the upstream repository and the identically named Gown tag in this repository separately. For a [patch to an older series](docs/go-language-plan.md#maintenance-on-an-older-series), branch from that series' prior tag and verify its integration separately. Tag the tested maintenance commit after confirming it is included on remote `main`.

The following example uses the first release after 1.0.0. Check that local `main` agrees with the remote before creating the branch.

```sh
git switch main
git switch -c release/go1.0.1
# Commit reviewed changes on this branch, then publish each checkpoint.
git push --set-upstream origin release/go1.0.1
```

After the final release checks pass, confirm that both local and remote release heads still match the tested commit. Check that the tag is unused, then integrate and tag that same commit.

```sh
git switch main
git merge --ff-only release/go1.0.1
git push origin main
git ls-remote origin refs/heads/main
git tag -a go1.0.1 -m "go1.0.1" HEAD
git push origin refs/tags/go1.0.1
git ls-remote --tags origin 'refs/tags/go1.0.1^{}'
```

For the same example, run the following on `main` after confirming the annotated tag on the remote. The lease prevents an intervening push from being deleted. The two branch queries at the end should print nothing.

```sh
set -e
verified=$(git rev-parse 'go1.0.1^{commit}')
test "$(git rev-parse refs/heads/release/go1.0.1)" = "$verified"
test "$(git ls-remote origin refs/heads/release/go1.0.1 | cut -f1)" = "$verified"
test "$(git ls-remote origin 'refs/tags/go1.0.1^{}' | cut -f1)" = "$verified"
test "$(git rev-parse main)" = "$(git ls-remote origin refs/heads/main | cut -f1)"
git merge-base --is-ancestor "$verified" main
git push --force-with-lease="refs/heads/release/go1.0.1:$verified" origin --delete refs/heads/release/go1.0.1
test "$(git rev-parse refs/heads/release/go1.0.1)" = "$verified"
git branch -d -- release/go1.0.1
test "$(git ls-remote origin 'refs/tags/go1.0.1^{}' | cut -f1)" = "$verified"
git branch --list release/go1.0.1
git ls-remote --heads origin refs/heads/release/go1.0.1
```

Before editing a later release, read the [resume record](docs/go-release-progress.md) and [individual implementation plan](docs/go-implementation-plan.md). Update the [release record](docs/go-release-progress.md#record-for-each-release) as evidence becomes available.

## Reusing Go code

Use the [Go reuse guide](docs/go-reuse.md) and [source comparison](docs/go-release-index.md) for the exact target. Read the notes and diff the two tagged trees. Carry forward unchanged functionality. Adapt the changed source and its tests to Gown's safety and native access rules. Include both revisions, actual changes, required notices, regression cases and comparison results in the review. Check the complete target for missing functionality and accidental exposure of later features.

## Hosted verification

Use the [Desktop checks runs](https://github.com/tsmvision/gown/actions/workflows/desktop.yml) for routine verification. Each release push starts Windows, Ubuntu and macOS jobs for that commit. A push to `main` [reuses a verified release](docs/testing.md#desktop-acceptance) when the commit and version match. Otherwise it runs all three jobs. The [workflow](.github/workflows/desktop.yml) also supports a manual run. Check the commit SHA and all three job results before recording a pass. Ubuntu and macOS run `make verify`, `make sanitize` and `make fuzz` after the common suite.

The commands below describe how to reproduce a result when needed. Routine verification needs neither a local Mac build nor an Ubuntu container.

## Prerequisites

| Task | Tools |
|---|---|
| Compiler and CLI | Rust 2021 with Cargo and rustc 1.68 or later. Both [workspace packages](Cargo.toml) have no external crate dependencies. |
| Current release | Windows with the MSVC Rust toolchain, Linux or macOS. Use a 64-bit host with a native C toolchain. |
| Native programs | Clang with opaque pointer (`ptr`) support, a host linker and a C runtime |
| Full verification | Make, Python 3.11 or later with `tomllib`, rustfmt and Clippy |
| Optional cross-target checks | Clang with C and Thumb target support. See [platform coverage](docs/platform-abi.md). |

Run every command from the project root. On all three systems, [desktop acceptance](docs/testing.md#desktop-acceptance) needs Python 3.11 or newer, Rust, Cargo, Clang and the host linker. The script sets up project-local temporary directories and caches. Run `python tests/desktop.py` on Windows or `python3 tests/desktop.py` on Linux and macOS. Make is optional for these checks.

The [checkout rules](.gitattributes) preserve LF in source fixtures, bundled IR and byte-counted data. The desktop runner also writes a CRLF input explicitly on every host.

On Windows use a Developer PowerShell with Visual Studio C++ Build Tools, the Windows SDK and LLVM Clang. The [Windows example](README.md#windows) builds `target/debug/gown.exe`. On Linux install the C development headers and linker for the host. On macOS use the Apple command line tools.

For the full Make suite on Linux and macOS, use the following environment in the same shell to keep temporary files and caches in the project. The contents of `target/` can be regenerated.

```sh
mkdir -p target/tmp target/cargo-home target/clang-cache
export TMPDIR="$PWD/target/tmp" TMP="$PWD/target/tmp" TEMP="$PWD/target/tmp"
export CARGO_HOME="$PWD/target/cargo-home"
export CLANG_MODULE_CACHE_PATH="$PWD/target/clang-cache"

rustc --version
cargo --version
clang --version
python3 --version
make verify
```

Set `GOWN_CLANG` to one executable name or path without flags. Override Make variables with commands such as `make contracts PYTHON=python3.12`. If Cargo uses a custom target directory, pass the corresponding executable path as `GOWN`.

### Ubuntu on OrbStack

To reproduce the [earlier arm64 experiment](docs/testing.md#ubuntu-on-orbstack) on an Apple silicon Mac, stream the committed revision into a fresh Ubuntu container. This requires a running OrbStack engine and its Docker CLI. The container installs its own packages, uses no host mounts and exits after the desktop checks. Uncommitted edits stay on the host.

```sh
git archive --format=tar HEAD | docker --context orbstack run --rm -i \
  --workdir /gown --env DEBIAN_FRONTEND=noninteractive ubuntu:24.04 bash -ec '
    tar -xf -
    apt-get update -qq
    apt-get install -y --no-install-recommends build-essential cargo clang python3 rustc
    python3 tests/desktop.py
  '
```

The container uses the native Linux architecture by default. For the full Make suite, include rustfmt and Clippy. Add the Clang sanitizer runtime for `make sanitize`. The tested formatting baseline is Rust 1.68.0. The compiler also builds with newer Rust toolchains, whose formatting rules can differ.

## CLI

`make build` produces `target/debug/gown` and `make release` produces `target/release/gown`. The release target optimizes the compiler itself. Both versions compile generated Gown programs at `-O2`.

```sh
make build
GOWN=./target/debug/gown
"$GOWN" --version
"$GOWN" check examples/arithmetic.gown
"$GOWN" emit-llvm examples/arithmetic.gown
"$GOWN" run examples/arithmetic.gown
```

`check` exits silently on success. `emit-llvm` prints LLVM text to standard output. Neither command needs Clang. `run` builds and executes the program in a temporary directory and cleans up afterward. The arithmetic example prints `42` and `14` on separate lines.

To keep an executable, choose a fresh output path.

```sh
mkdir -p build
./target/debug/gown build examples/hello.gown -o build/hello-demo
./build/hello-demo
```

Without `-o`, the compiler strips the last extension and writes `build/<stem>.exe` on Windows or `build/<stem>` on Linux and macOS. For example, `examples/hello.gown` produces `build/hello`. Create the parent directory before using an explicit path. Existing files and symbolic links are protected. A successful build prints its output path.

Use `--help` for supported commands. The CLI reports failures on standard error with exit code 1. `run` forwards the program's normal exit code. File access errors and Clang failures may have no language diagnostic code.

### Local source packages

Pass a directory to read one package in sorted filename order. Use [gown.mod](examples/shop/gown.mod) at the selected root for exact offline pins. The [module checks](tests/modules.py) compile copies in separate paths and compare emitted IR and native output. Preserve file names, initializers and all pinned source files when moving a project. See the [resolution rules](docs/language.md#local-modules).

The `check`, `emit-llvm`, `emit-header`, `doc`, `build`, `run` and `test` commands support `--package-root DIR` for offline lookup of `DIR/PATH.gown` or `DIR/PATH` and `--package PATH=FILE` for explicit mappings. Explicit mappings take precedence over ordinary lookup. To pin a reachable local file, use `--package-version PATH=vX.Y.Z` with the directory option and store `DIR/PATH@vX.Y.Z.gown`. An explicit mapping and a version for the same import are an error. The same source may be reachable through several imports. Supply its mapping once. The [package example](examples/local/) includes an alias, a shared dependency and an exclusive argument.

```sh
./target/debug/gown check examples/local/main.gown --package demo/counter=examples/local/counter.gown --package demo/math=examples/local/math.gown
```

### Formatter and user tests

`gown fmt DIR --check` is read-only and lists files that would change. `gown fmt DIR` rewrites those files. The [tool checks](tests/tooling.py) always format disposable copies. Run `gown test examples/checks --run TestCollection` to select an individual [Gown test](examples/checks/check_test.gown). Keep the package-level tests in `_test.gown` files.

### Libraries and optional cross-target experiments

```sh
./target/debug/gown check tests/platform/bridge.gown --lib
./target/debug/gown emit-llvm tests/platform/core.gown --lib --target thumbv7em-none-eabi
make platform
```

Both inspection commands accept `--lib`, `--target host` or `--target thumbv7em-none-eabi`, `--profile core`, `--profile alloc` or `--profile std`, and `--allocator system` or `--allocator external`. See [runtime contracts](docs/runtime.md) and [platform tests](docs/platform-abi.md).

## Completing a change

1. **Reproduce the behavior.** Find the first unexpected result in `check`, `emit-llvm` or `run`. Check the [diagnostic code and location](docs/diagnostics.md).
2. **Record expectations.** Add minimal syntax, type and borrowing examples to the [Rust integration tests](compiler/gownc/tests/). Register CLI changes in the [native test suite](tests/smoke.py).
3. **Update the relevant layers.** Follow the [architecture](docs/architecture.md). Review every consumer of a shared type. Format Rust with `cargo fmt --all` and indent Gown with tabs.
4. **Align the docs and tests.** Document current behavior in the [specification](docs/language.md) and future work in the [roadmap](docs/roadmap.md). Review the [hosted results](#hosted-verification) and run any [additional checks](docs/testing.md) the change requires.
5. **Record the result.** Include before and after examples, commands and outcomes, untested environments, compatibility changes and costs. Update the next implementation unit in the roadmap before committing.
6. **Continue the roadmap.** For authorized publishing, review the staged paths and `git diff --cached --check`, commit on the [release branch](#release-branches), push that branch and compare local and remote commit IDs. Follow the [continuous workflow](AGENTS.md#continuous-roadmap-work) immediately for the next unit, even when the working tree is clean.

If verification fails, preserve the reproducer and fix the cause on the release branch before integrating. When a required tool or target is unavailable, record which checks remain open and proceed with independent items that can be verified.

## Troubleshooting

| Symptom | First check |
|---|---|
| `failed to start Clang` | Check `clang --version` and `GOWN_CLANG`. Test IR generation separately. |
| Clang rejects `ptr` | Check opaque pointer IR support in the selected Clang. |
| `choose a fresh -o path` | Check the parent directory and permissions. Use a new output name. |
| Missing `tomllib` | Pass Make a Python 3.11 or later executable. |
| Missing `fmt` or `clippy` | Check the active toolchain components. Run `make test smoke memory contracts` for the other checks. |
| Error at `package sample` | Use `--lib` to check a package without a main function. Use `make api` to run the original cases with their harnesses and check expected rejections. Choose a standalone file from [examples](examples/) for `run`. |
