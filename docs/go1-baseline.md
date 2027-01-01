# Historical Go 1 inventory for go1.0.1

This earlier investigation is archived. Its review checklist and counts are historical. The [stable source pin](go-language-plan.md#source-verification) governs new work.

[Historical log](go1-port-log.md) · [Current plan](go-implementation-plan.md) · [Archived patch](go-releases/2012.md#go101)

The comparison starts with [Gown v1.0.0](https://github.com/tsmvision/gown/tree/ca03753518510f85020ad01f94372dd147bbca83), [Go 1](https://github.com/golang/go/tree/6174b5e21e73714c63061e66efdbe180e1c5491d) and [Go 1.0.1](https://github.com/golang/go/tree/2fffba7fe19690e038314d17a117d6b87979c89f). This page records the initial differences and the tests that can close them. See the [release log](go1-port-log.md#go101-work-log) for subsequent progress. No row counts as verified functionality solely because an import or example exists.

## Reproduce the inventory

Keep the Go tags in a separate repository under the Gown project root. For a new checkout, initialize the mirror once and fetch the two tags. If it already exists, reuse it. The Gown checkout needs its own original `v1.0.0` tag and commit.

```sh
git init --bare target/go
git -C target/go fetch --depth=1 --no-tags https://github.com/golang/go.git refs/tags/go1:refs/tags/go1 refs/tags/go1.0.1:refs/tags/go1.0.1
python3 -B scripts/go1_inventory.py
git -C target/go diff --no-renames go1 go1.0.1
```

The [offline inventory](../scripts/go1_inventory.py) checks all three commits and both copies of [api/go1.txt](https://github.com/golang/go/blob/6174b5e21e73714c63061e66efdbe180e1c5491d/api/go1.txt). Their Git blob is `e6bdd173e92edaac621b2f54621634742d8e7139`. It also compares the two Unicode tables used for JSON names. It regenerates three tab-separated files under `target/go1-inventory/`.

| File | Initial findings on 2026-12-31 |
|---|---|
| `operations.tsv` | 24,534 declarations with original line numbers, package, platform and initial disposition. There are 6,580 common rows and 17,954 platform rows. The latter include repeated declarations for different architectures and cgo configurations. |
| `packages.tsv` | 127 packages. The [original import registry](https://github.com/tsmvision/gown/blob/ca03753518510f85020ad01f94372dd147bbca83/compiler/gownc/src/sema/sources.rs#L18) has 17 matching names covering 1,279 rows. The [test harness](../compiler/gownc/src/testing.rs) supplies a separate route for 48 rows. The other 109 package paths, covering 23,207 rows, are absent from both routes. |
| `changes.tsv` | 74 paths across the full [source comparison](https://github.com/golang/go/compare/go1..go1.0.1), including one addition and 73 edits. The source and test subset contains 56 of them. |

Read the declaration in its tagged source before defining an operation. For instance, the API summary shows one string result for `path.Split`. The [implementation](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/path.go#L106) returns both directory and file. [Gown](../library/path/path.gown) creates two independent strings. Preserve that behavior. Check reassembly, the empty filename after a slash and use after input cleanup. Keep platform-specific records separate. The old Darwin results cannot verify present-day macOS arm64.

## Inherited package review

Each row gives a starting case and at least one unresolved part of the contract. For each declaration, record the actual disposition, safety adaptation, positive case, first invalid or boundary case and evidence in the [work log](go-release-progress.md#record-for-each-release). Recheck all the other paths in the inventory as package support grows.

| Go package | Gown starting point | Boundary or gap |
|---|---|---|
| bufio | [Scanner](../library/bufio/scan.gown) | Separate later scanner APIs. Check buffered readers and writers with partial reads and EOF. |
| bytes | [Byte operations](../library/bytes/bytes.gown) | Compare empty separators and malformed input. A retained subslice must prevent overlapping writes. |
| database/sql | [Service signatures](../compiler/gownc/src/sema/services.rs) | A test driver does not establish the original Open, Exec or row iteration contracts. Check errors before driver calls. |
| encoding/binary | [Word operations](../library/encoding/binary/binary.gown) | Match the ByteOrder interface and short buffers. Account for later append helpers separately. |
| encoding/json | [Record adapter](../compiler/gownc/src/sema/json.rs) | Check keys, unsupported types, missing fields, duplicate names and atomic replacement. Streaming and general reflection remain open. |
| errors | [Package signatures](../compiler/gownc/src/sema/packages.rs) | Check New with distinct identities for equal text. Compare later Is and As separately. |
| fmt | [Error construction](../compiler/gownc/src/sema/packages.rs) | Check the [signed integer formatters](../library/fmt/format.gown) and [minimum signed integer](../tests/pass/go-fmt.gown). Mixed types, rune formatting, writer output and scanning remain open. Separate later wrapping behavior. |
| io | [Copy](../library/io/copy.gown) | Check short writes, read errors and two conflicting mutable arguments. Review other stream contracts and later helpers. |
| net | [Desktop networking](../compiler/gownc/src/llvm/net.c) | [Loopback TCP](../tests/tcp.py) covers a subset. Check other transports, addresses, deadlines and concurrent closes. |
| net/http | [HTTP](../library/net/http) | [Status text](../tests/pass/go-http-status.gown) covers the tagged table. [Service tests](../tests/service.py) exercise bounded requests. Check handlers, transport, headers, files and shutdown by source version. |
| net/http/httptest | [Dispatch](../compiler/gownc/src/sema/services.rs) | Compare the server lifecycle and response recorder with the tagged implementation. |
| os | [File handling](../library/os/file.gown) | Check file ownership, permission errors and platform operations. The later ReadFile and WriteFile names need migration. |
| path | [Path cases](../tests/data/streams/path_test.gown) | Check root cleanup and split results. Check [Match and ErrBadPattern](testing.md#go-101-path-matching). Run [all Join arities and forwarding](testing.md#go-101-slash-path-joining). |
| strconv | [Numeric conversion](../library/strconv) | Check base selection, overflow, rounding, quotes and invalid bytes. |
| strings | [Text operations](../library/strings/strings.gown) | Check empty substrings, UTF-8 boundaries and the lifetime of trimmed views. Audit later Clone and Compare names. |
| sync | [Worker lowering](../compiler/gownc/src/sema/tasks.rs) | Compare WaitGroup Add, Done and Wait. Keep later Go helpers separate. Check locks and conditions. |
| testing | [Test discovery](../compiler/gownc/src/testing.rs) | Check an invalid test signature and failure reporting. Review benchmarks and examples separately. |
| time | [Service signatures](../compiler/gownc/src/sema/services.rs) | Compare timestamps, durations, zones and errors. A timer alone cannot verify calendar behavior. |

The four additional registered imports are `cmp`, `context`, `maps` and `slices`. Preserve their implementations and the original [consumer tests](../tests/contracts/consumers.json). Record a migration and check the precise introduction release before exposing them in the matched public surface.

## Language, runtime and tools

| Review | Starting case | Outstanding evidence |
|---|---|---|
| [Grammar and built-ins](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/doc/go_spec.html) | [Parser](../compiler/gownc/src/frontend/mod.rs) and [Gown grammar](language.md) | Verify [compound assignment](testing.md#go-101-compound-assignments) with an effectful index. Compare declaration forms, parameters, composite literals, control flow, built-ins, interfaces, conversions and method sets. Check both the minimal valid input and the first rejected token. |
| Functions and memory | [Closure cases](../compiler/gownc/tests/closures.rs) and [borrow checker](../compiler/gownc/src/borrowck) | Propagate capture ownership through nested scopes. Check one release of a moved owner, E204 after movement, E207 for an escaping worker loan and E205 for returning a local loan. |
| Runtime and host boundary | [Scheduler](../compiler/gownc/src/llvm/scheduler) and [ABI cases](../tests/platform) | Review startup order, defer, panic, recovery, channels, reflection and system calls. Record intentional ownership and native ABI differences. Check cleanup at O0 and O2. |
| Tools and dependencies | [CLI](../cmd/gown/src/main.rs) and [local packages](../tests/local_packages.py) | Check the version command, package selection, testing, documentation, build and linking. Reproduce upstream package selection with offline fixtures. |
| Premature features | [Consumer contracts](compatibility.md) | Audit generic functions and types, range without bindings, three-index slicing and later library calls. Keep migration failures separate from missing Go 1 operations. No release can close with unresolved differences. |

## First patch review

Use `changes.tsv` for exact paths and the [tagged tree](https://github.com/golang/go/tree/2fffba7fe19690e038314d17a117d6b87979c89f) for implementations and fixtures. Counts include tests. These groups partition all 74 paths. The single new file is the nested multipart fixture. Unless accompanied by a verified revision in the [work log](go-release-progress.md), the checks below are open.

| Upstream area | Paths | Port or verification action |
|---|---:|---|
| AUTHORS, CONTRIBUTORS | 2 | Keep attribution in the original tree. Carry the applicable [notices](go-reuse.md#release-identity-in-go101) with every adaptation. |
| VERSION | 1 | Embed the exact file and verify distribution identity. |
| doc and lib/godoc | 15 | Compare the [documentation changes](#documentation-and-tools-in-the-first-patch) with the published grammar, examples, toolchain and deferred packages. |
| dist and sudo.bash | 2 | The Mac debugger message depends on the presence of the old coverage tool. Check Gown installation guidance against actual bundled tools. |
| gc/esc.c and test/escape2.go | 2 | Follow closure references back to the original binding, including nested captures and loop-local values. |
| cmd/go | 4 | [Replay the active selectTag case, missing go1 tag and invalid host paths](testing.md#go-101-repository-selection). Dependency selection is separate from Gown release naming. |
| cmd/godoc | 3 | Check the app build constraint and installation changes against Gown documentation tooling. |
| crypto/tls | 4 | Run the [server name selection cases](testing.md#go-101-server-name-selection). Verify the chain, matching key, associated response and handshake failure cleanup against the transport separately. |
| database/sql | 1 | Verify [Exec argument conversion](testing.md#go-101-sql-commands) before driver dispatch, including multiple out-of-range integers. |
| encoding/ascii85 | 2 | [Four zero bytes must produce one z and advance the input](testing.md#go-101-ascii85). Follow them with another block and a short tail. |
| encoding/asn1 | 2 | Run the [15 upstream length cases](testing.md#go-101-integer-lengths) and signed integer round trips. Keep non-integer types and field parameters open. |
| encoding/base64 | 2 | [Distinguish missing final padding from an incorrect padding character](testing.md#go-101-base64) and report the correct input offset. |
| encoding/json | 2 | [Test tag punctuation, letters, digits and typed error paths](testing.md#go-101-field-names). |
| encoding/pem | 2 | Check [trailing whitespace and progress](testing.md#go-101-pem-blocks) on successful and rejected blocks. Track the separate field and remainder representation. |
| flag | 1 | Adapt [the corrected pointer example](language.md#command-line-flags) with typed name lookups. Verify [declarations and parsing](testing.md#go-101-flag-declarations). |
| fmt | 2 | Verify [65 bytes for the sign and 64 binary digits](testing.md#go-101-integer-formatting) of the minimum int64. |
| html | 1 | Write numeric references for quotes and apostrophes. Preserve all other escaping rules. |
| mime | 2 | Check [empty results and exact error text](testing.md#go-101-mime-headers) for invalid type, subtype and parameter inputs. Check [built-in extension lookup](../library/mime/type.gown) separately from host files and user registration. |
| mime/multipart | 3 | Read [both nested parts and the outer attachment](testing.md#go-101-multipart-boundaries). Accept a closing boundary without a final newline. |
| net/http | 2 | Verify [redirect quoting](../tests/pass/go-http-redirect.gown) and the [wire response](../tests/data/net/service.gown). Exercise [the stripped prefix example](../tests/pass/go-file-server.gown) with a trusted project fixture. General handler values, directories and binary files remain open. |
| net socket files | 4 | Verify [TCP descriptor identity and ownership](testing.md#tcp-checks) on worker transfer. Other socket types and listener duplication remain open. |
| net/url | 2 | Encode the additional reserved punctuation in the upstream query fixture. Preserve the unreserved tilde. |
| os | 1 | Recognize [Windows access denial and the package permission sentinel](testing.md#go-101-file-errors). Keep sharing violations separate. |
| path and path/filepath | 2 | [Verify that only a root keeps its final separator after Clean](testing.md#go-101-host-paths). Check variadic joins, UNC roots and [host pattern semantics](testing.md#go-101-path-matching). |
| reflect | 2 | Check [nil and scalar reflection](testing.md#go-101-scalar-reflection). Keep aggregate and recursive equality, typed nil values and the rest of the public API open. |
| runtime | 1 | Check the [frame selection rules](#documentation-and-tools-in-the-first-patch) for `Caller` and `Callers` separately. A documentation change alone cannot validate native stack frames. |
| text/template | 3 | Check the [HTML escaping helpers](testing.md#go-101-template-escaping). The apostrophe change in `funcs.go` is a comment. Check [fixed and variadic pipelines](testing.md#go-101-template-execution). Keep exact `bug8a` and `bug8b` inputs open for user function maps. |
| time | 4 | Check the [15 layouts](testing.md#go-101-time-layouts), including the colon in RFC822 and RFC822Z. Check [Unix timestamps](testing.md#go-101-unix-time) and the documented UnixNano range. Verify [Windows with no transitions](testing.md#go-101-calendar-and-zones) independently from the [25 parse cases and 17 format cases](testing.md#go-101-time-parsing-and-formatting). |

## Documentation and tools in the first patch

Compare the [release notice](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/doc/devel/release.html#go1.minor) with the full [changed path list](#reproduce-the-inventory). The memory fix is one of several changes. Use the following distinctions when assessing coverage.

- The [specification](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/doc/go_spec.html) repairs the exported identifier link, changes the embedded pointer example to check `p.T0` and corrects the return type of `Offsetof` to `uintptr`. Keep embedded field promotion and unsafe layout operations open. The link fix does not change which names are exported.
- The [wiki](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/doc/articles/wiki/index.html) and its edit and view pages rely on `html/template`. Explicit [text template escaping](language.md#text-templates) covers HTML text only. The package index and CSS change the directory listing. The [playground](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/doc/play/playground.js) changes the editor and request handling. These belong to documentation tooling.
- The drawing article and program clarify uniform colors, bounds and source coordinates. The Markov example corrects the random function and input path. The coding guide updates install paths and a test example. Effective Go corrects argument forwarding and channel declarations. The Go 1 overview corrects the HTTP utilities path and unsigned conversion. Keep the affected library examples open until their dependencies work.
- The source installation instructions concern Mercurial. The [distribution banner](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/dist/build.c) and [helper](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/sudo.bash) check for legacy Darwin debugging tools. The [Gown distribution](install.md) uses Clang and the host SDK and ships neither `cov` nor `prof`. The [godoc application](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/godoc/README.godoc-app) changes its SDK, packaging script and build selection. Its App Engine deployment is separate from Gown's local documentation command.
- The [runtime documentation](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/runtime/extern.go#L21-L34) changes the description of `Caller` at skip 1. The [runtime functions](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/runtime/runtime.c#L348-L395) did not change. `Caller` asks for two program counters and uses the second. `Callers` fills the supplied slice and returns zero for an empty slice. Check the exact frame names and source positions using a nested call at skips 0 and 1 on every host before claiming either API.
