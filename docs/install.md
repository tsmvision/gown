# Install Gown

Choose the archive for the host that will compile and run your programs. Each release has a separate directory. The compiler and the generated programs need no Python, Cargo or Go installation. Clang and its platform linker are required to build and run native programs and tests.

| Archive suffix | Supported host | Native build tools |
|---|---|---|
| windows-amd64 | Windows Server 2025 x86-64 | LLVM Clang 20 with the MSVC x64 linker 14.5x, Windows SDK and CRT |
| linux-amd64 | Ubuntu 24.04 x86-64 | Clang 18, GNU ld 2.42 and libc development files |
| darwin-arm64 | macOS 26 on Apple silicon | Apple Clang 21 with the matching Xcode 26.6 command line tools, Apple linker and macOS SDK |

These are the supported configurations. The workflow records the actual tools. For other compiler installations set `GOWN_CLANG` to the path of the Clang executable. Keep the platform linker available to Clang. The checker, formatter and documentation reader work without it.

## Homebrew on Apple silicon

The public [Homebrew formula](https://github.com/tsmvision/homebrew-gown/blob/main/Formula/gown.rb) targets macOS 26 and later. Use native arm64 Homebrew with Xcode or Apple’s Command Line Tools for the SDK and linker. If both are missing, run `xcode-select --install` to meet the [Homebrew requirements](https://docs.brew.sh/Installation). The fully qualified name adds the [Gown tap](https://github.com/tsmvision/homebrew-gown) automatically. No GitHub sign-in is required.

```sh
brew install tsmvision/gown/gown
gown version
brew test tsmvision/gown/gown
release="$(brew --prefix tsmvision/gown/gown)/libexec"
gown run "$release/examples/counter.gown"
```

Revision 3 uses a SHA-256-checked source archive pinned to a full Gown commit. Homebrew supplies Rust for the build. Cargo uses the committed lockfile offline. The compiler embeds the [standard library](standard-library.md) and requires no Go installation. Expect `gown version go1.27.5 darwin/arm64`, then `40` and `42` from the counter. Check `gown list std` and run `gown run "$release/examples/stdlib.gown"` to exercise the library. The final line should be `ok`. The source commit is recorded in `$release/REVISION`. The library stamp, notices and offline manual at `docs/gown-one-page.html` stay with the compiler under `libexec`.

The [revision 3 tag](https://github.com/tsmvision/homebrew-gown/tree/go1.27.5_3) builds [Gown 44d0b33](https://github.com/tsmvision/gown/actions/runs/53105303414) with 45 ordinary imports. To see which source your Mac uses, run `cat "$release/REVISION"`. Development builds can contain additional packages. The Rust build dependency can put Homebrew's `cargo` and `rustc` ahead of rustup when the Homebrew directory appears first on PATH. Gown itself does not use Cargo to run programs.

Starting with revision 2, Homebrew installs [LLVM](https://formulae.brew.sh/formula/llvm) and its required dependencies with Gown. For `build`, `run` and `test`, the launcher selects Clang at `$(brew --prefix llvm)/bin/clang` and discovers the SDK with `xcrun`. Existing nonempty `GOWN_CLANG` and `SDKROOT` settings take precedence. No shell edits or global compiler changes are required. The [formula test](https://github.com/tsmvision/homebrew-gown/actions/runs/53107760150) builds with a broken `clang` first on `PATH`, checks an explicit override and verifies that using a moved buffer emits E204 without producing an executable.

The [tap name](https://docs.brew.sh/Taps) is `tsmvision/gown`. Use it with `brew tap`. The install command also needs the formula name, so use `brew install tsmvision/gown/gown` for a new setup. After trusting that formula, use `brew test gown` or `brew reinstall gown` when the short name is unique.

Use `gown version` to identify the installation. Homebrew revisions 1 and 2 used the original binary, printed `gown version go1.27.5` and mapped `-v` to `-V`. Revision 3 follows [Go usage and error conventions](cli.md). It rejects those flags and `--version` with usage on standard error and exit status 2.

Run `brew update` and `brew upgrade tsmvision/gown/gown` to pick up a later formula. To remove it, run `brew uninstall tsmvision/gown/gown` and then `brew untap tsmvision/gown`. Use the archive procedure below to keep multiple versions side by side.

## Verify and extract

Download the matching `.tar.gz` archive and its `.sha256` file from the same release. Compare the digest with the one in the release notes before extracting. On Ubuntu use `sha256sum -c FILE.sha256`. On macOS use `shasum -a 256 -c FILE.sha256`. On Windows use `Get-FileHash -Algorithm SHA256 FILE.tar.gz` and compare the hash with the first field in the checksum file. Replace FILE with the downloaded name. Reject any mismatch.

Run `tar -xzf FILE.tar.gz` in a new directory. Enter the extracted `gown-VERSION-HOST` directory and check the revision and build tools in `manifest.json`. The current archive also carries [measured workload samples](testing.md#stored-samples) for this target and revision. Compare the Gown revision in `manifest.json` with `source` in the release’s `evidence.json`. The latter also gives the upstream Go commit and tree under `upstream`, a link to the hosted checks and all three archive digests. Keep this directory together. Use the full path to `bin/gown` or put this version's bin directory first on PATH for the current session. On Windows the executable is `bin\gown.exe`.

For `go1.27.5`, the archive directory, `VERSION`, `manifest.json` and `library/gown.version` share one release ID. Run `gown version` to see `gown version go1.27.5`. The existing `--version` and `-V` options produce `gown go1.27.5`. Use `--version` for the published 1.0.0 installation.

```sh
gown version
gown fmt examples/hello.gown --check
gown test examples/checks
gown build examples/hello.gown
```

Run `./build/hello` or `.\build\hello.exe` directly to print `Hello, Gown!`. Open `docs/gown-one-page.html` offline for the syntax and examples.

## Packages and rollback

Gown checks the adjacent `library/gown.version` in the versioned distribution. It compiles against embedded package sources and runtime helpers. The [standard library](standard-library.md) now ships its inspectable source under `src/`. The original archive uses `library/`. Editing a library file does not replace a built-in package.

A package directory contains its direct Gown files. Local modules use a `gown.mod` file and exact requirements. Use explicit `--package` mappings or a `--package-root` and exact versions for other local packages. The compiler does not search a global cache or fetch dependencies. Reserved bundled paths cannot be shadowed.

Install an update beside the previous directory. Run the checks above and rebuild a project into a fresh output path. On failure switch back to the previous bin directory. A version mismatch means that the compiler and package set must be extracted together again. An unavailable tool or SDK leaves an existing binary intact. Gown never updates the earlier installation in place.
