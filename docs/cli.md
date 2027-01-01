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
| Run one test | `gown test -run TestQuote -timeout 30s examples/shop` |
| Identify the toolchain | `gown version` |

## Output and status

- `gown help` prints the summary, a blank line, the usage block, aligned command descriptions and links to help. `gown help build` prints the usage line and long description. Successful help goes to standard output with status 0.
- As in Go 1.27.5, the bare command, `-h` and `--help` print usage to standard error with status 2. A command's `-h` form prints its usage and points to `gown help <command>`. Unknown commands and help topics name the offending text.
- `gown version` prints the tool, version and host in Go spelling, for example `gown version go1.27.5 darwin/arm64`. The original archive predates the host suffix. At the top level, `-v`, `-V` and `--version` are unknown flags, exactly as in Go. Print `flag provided but not defined: -v`, `-V` or `-version` using the offending flag, followed immediately by the full usage on standard error. Leave standard output empty and exit with status 2. Version queries need no Clang, network or project.
- `gown list std` prints one registered package path per line in lexical order. Ordinary imports need no registry login or extra package flag.
- A successful `gown build` leaves both streams empty. Run the executable at the requested `-o` path or the default `build/<name>` path, with the host executable suffix. An existing output is protected.
- A missing value for a flag such as `-package-root` is a usage error. Both dash spellings produce `flag needs an argument: -package-root`, command usage on standard error and status 2. A provided path that fails package validation has status 1.
- A compilation failure has status 1. Preserve file, line, column, error code, reason and available notes. Keep diagnostics separate from generated output. A rejected input produces neither IR nor an executable.

When implementing a command or flag, compare the argument order, accepted forms, whitespace, standard streams and exit status with the pinned Go command. Add acceptance and rejection tests and update both manuals. Document Gown-specific extensions, resource controls and unsupported Go operations. Remote module download and execution through a Go runtime are outside the current toolchain.
