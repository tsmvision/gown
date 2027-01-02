# Command-line contract

**Apply the Go command conventions to every current and future Gown command.** Use the [official Go command](https://pkg.go.dev/cmd/go), [help templates](https://github.com/golang/go/blob/go1.27.5/src/cmd/go/internal/help/help.go) and [version command](https://github.com/golang/go/blob/go1.27.5/src/cmd/go/internal/version/version.go) from the same stable source as the compiler. Replace the tool name with `gown`. Advertise only implemented flags and commands. Keep Gown's ownership diagnostics. The current requirement supersedes the earlier standalone version aliases.

## Invocation

Use `gown <command> [arguments]`. Prefer single-dash flags before the input. Value flags accept both `-flag value` and `-flag=value`. Keep earlier double-dash spellings and trailing options for existing projects. The input is a Gown file or one package directory. Build, check, documentation, emission, formatting and test commands default to the current package. Run takes an explicit input.

| Command | Example |
|---|---|
| Compile a program | `gown build -o build/answer examples/counter.gown` |
| Check a program | `gown check -diagnostics=json examples/counter.gown` |
| Print declarations | `gown doc examples/shop` |
| Emit a C header | `gown emit-header -lib examples/native` |
| Emit IR | `gown emit-llvm -debug examples/counter.gown` |
| Check formatting | `gown fmt -check examples/hello.gown` |
| List the [standard library](standard-library.md) | `gown list std` |
| Run a program | `gown run examples/counter.gown` |
| Run one test with output | `gown test -v -run TestQuote -timeout 30s examples/shop` |
| Identify the toolchain | `gown version` |

## Output and status

- `gown help` prints the summary, a blank line, the usage block, aligned command descriptions and links to help. `gown help build` prints the usage line and long description. Successful help goes to standard output with status 0.
- As in Go 1.27.5, the bare command, `-h` and `--help` print usage to standard error with status 2. A command's `-h` form prints its usage and points to `gown help <command>`. Unknown commands and help topics name the offending text.
- `gown version` prints the tool, version and host in Go spelling, for example `gown version go1.27.5 darwin/arm64`. The original archive predates the host suffix. At the top level, `-v`, `-V` and `--version` are unknown flags, exactly as in Go. Print `flag provided but not defined: -v`, `-V` or `-version` using the offending flag, followed immediately by the full usage on standard error. Leave standard output empty and exit with status 2. Version queries need no Clang, network or project.
- `gown list std` prints one registered package path per line in lexical order. Ordinary imports need no registry login or extra package flag.
- When the reader of a pipe closes early, the driver finishes cleanup and exits quietly with status 141 on Unix or 1 on Windows. The Unix status matches the shell result for Go's SIGPIPE. Gown returns the status directly. Other output failures include a diagnostic on standard error.
- A successful `gown build` leaves both streams empty. Run the executable at the requested `-o` path or the default `build/<name>` path, with the host executable suffix. An existing output is protected.
- A missing value for a flag such as `-package-root` is a usage error. Both dash spellings produce `flag needs an argument: -package-root`, command usage on standard error and status 2. A provided path that fails package validation has status 1.
- Errors in a bundled source identify the original toolchain path such as `src/embed/open.gown`. Text and JSON use file-local line numbers for the error and related notes. The same rule applies inside compiler-assisted packages such as `bufio` and through indirect imports such as `io/ioutil` loading `os`. A bad argument in application code still points at the call site. A profile that excludes a package points at the import.
- A compilation failure has status 1. Preserve file, line, column, error code, reason and available notes. Keep diagnostics separate from generated output. A rejected input produces neither IR nor an executable.

## Test output

The [Go test driver](https://github.com/golang/go/blob/go1.27.5/src/cmd/go/internal/test/test.go) distinguishes a local directory from an explicit package list. Gown implements one package per invocation. Compare the following commands from the repository root.

```sh
gown test examples/checks
gown test -v -run TestWorker examples/checks
gown test -run Missing examples/checks
```

Use `-short` to set `testing.Short()` and `-v` to set `testing.Verbose()`. Both accept `=true` and `=false`. The last setting for each flag wins. The driver runs every selected test. Each test decides which work to shorten. See [test mode](language.md#detecting-a-test-run) and `gown help testflag`.

An explicit package prints a tab-separated summary, for example `ok  ` followed by `checks` and `0.113s`. Running `gown test` inside the package also prints captured output and a final `PASS` or `FAIL` before the summary. Use the module path from the local manifest, the directory name for a standalone directory and `command-line-arguments` for a file. Timings vary.

With `-v`, a valid [test attribute](language.md#adding-test-attributes) appears as `=== ATTR  TestTarget os macOS`. Invalid keys and values fail in either mode.

A [test helper](language.md#sharing-test-helpers) can call `t.Log(message)`. A passing test prints these messages only with `-v`, including in local directory mode. A failure also prints messages buffered before the first failing call.

With `-v`, the second example prints lines like these. Individual times use two decimals. The package time uses three.

```text
=== RUN   TestWorker
--- PASS: TestWorker (0.06s)
PASS
ok  	checks	0.059s
```

The driver checks the entire package even if the filter matches nothing. A valid explicit package with an empty selection succeeds and appends `[no tests to run]`. A package with no test files gets a `?` summary ending in `[no test files]`. A failed case prints `--- FAIL:`, its location and the reason on standard output. Compiler diagnostics still go to standard error. Each test runs in isolation. Gown currently supports exact-name selection and a per-case timeout. Regular expression filters, cached test results and multiple packages are outside this implementation. The global `gown -v` remains an unknown flag.

## Extending the CLI

When implementing a command or flag, compare the argument order, accepted forms, whitespace, standard streams and exit status with the pinned Go command. Add acceptance and rejection tests and update both manuals. Document Gown-specific extensions, resource controls and unsupported Go operations. Remote module download and execution through a Go runtime are outside the current toolchain.
