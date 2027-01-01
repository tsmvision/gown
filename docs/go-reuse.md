# Reusing Go code in Gown

This guide records the sources used in [Gown 1.0.0](release-plan.md#final-distribution) and the adaptation rules for [later releases](go-language-plan.md). Reuse applies to implementation, fixtures, tables, tests and tools. A reused test is evidence about that case only.

Start from the Go implementation. Keep working algorithms and change their data flow to satisfy Gown's ownership, borrowing and low-level requirements. Go source compatibility is outside the goal. Gown has one language and one safety model. A runtime design that depends on implicit aliasing must be adapted before it can be used.

## Release identity in go1.0.1

Use the [unmodified VERSION file](../VERSION) from [golang/go at 2fffba7](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/VERSION). Preserve its seven bytes, including the lowercase prefix and absence of a line terminator. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS). Each archive retains both notices for this source and the existing notices for later ports.

The upstream [findgoversion](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/dist/build.c) reads the distribution file first. [Gown](../cmd/gown/src/distribution.rs) embeds it at build time. [Release tooling](../scripts/release_id.py) reads the same bytes and fails on a malformed ID. The existing [index](go-release-index.md) restricts the ID to an actual release. There is no fallback to a VCS date, Cargo version or a locally generated number.

[runVersion](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/version.go) supplies the no-argument rule and output format in the [CLI](../cmd/gown/src/main.rs). Substitute the tool name and use the embedded value. Check both the normal command and an extra argument in the [desktop suite](../tests/desktop.py). Keep Gown's existing short options and validate the installation separately in [clean extraction tests](../tests/installed.py).

## Template execution in go1.0.1

Adapt [New and Parse](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/template.go) and the [lexer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/parse/lex.go) into the [template parser](../library/text/template/parse.gown). A compact sequence of token kinds and offsets refers to a single owned source. `Parse` mutates its exclusive receiver and returns an error. There is no second owner aliasing the template.

The [interpreter](../library/text/template/exec.gown) follows [evalPipeline](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec.go#L291-L310) and [evalCall](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec.go#L456-L505). Preserve the type of an upstream result through the next command, count it as the final argument and validate it before dispatch. The available formatter takes a string followed by integers. This specialized signature exercises the element-type check without keeping a reflected function value alive. Compare [the original tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec_test.go#L469-L475) with the [adapted tests](testing.md#go-101-template-execution). The built-ins cover both forms of mismatch. User-registered functions remain open.

## Template HTML escaping in go1.0.1

The [writer path](../library/text/template/funcs.gown) follows [HTMLEscape](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/funcs.go#L247-L295), including empty writes before adjacent replacements and the final write. A five-byte scratch buffer holds one entity while the writer borrows it. `HTMLEscapeString` uses [html.EscapeString](../library/html/escape.gown) to return an independent owner. The [quoted script](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec_test.go#L363-L367) tests the helper directly. See the [license](../upstream/go1.0.1/LICENSE) and [patent notice](../upstream/go1.0.1/PATENTS).

The change to `htmlApos` in this tag only explains the existing numeric reference. The change to [evalCall](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec.go#L491-L503) concerns an argument arriving from an earlier pipeline command. Track it independently from [HTML escaping](testing.md#go-101-template-escaping).

## Scalar reflection in go1.0.1

Follow [TypeOf](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/type.go#L942-L947) and [DeepEqual](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/deepequal.go#L125-L140), including the nil checks before value comparison. [Gown lowering](../compiler/gownc/src/sema/reflect.rs) records an opaque type identity for each supported scalar. The [Kind values](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/type.go#L190-L220) distinguish these types after Gown aliases are resolved. Type zero represents nil. Named types and composites need identities beyond a simple kind.

The compiler evaluates the operands before resolving the result. Gown can use the known type and the existing string comparison without unpacking a Go interface or exposing a runtime pointer. See the [upstream equality cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/all_test.go#L639-L670), [nil type query](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/all_test.go#L701-L703), [Gown cases](testing.md#go-101-scalar-reflection), [license](../upstream/go1.0.1/LICENSE) and [patent notice](../upstream/go1.0.1/PATENTS).

## Server certificate selection in go1.0.1

[The internal selector](../library/crypto/tls/selection.gown) adapts [getCertificateForName](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/crypto/tls/common.go) and [the server's selection order](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/crypto/tls/handshake_server.go). [The SNI regression](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/crypto/tls/handshake_server_test.go) supplies the name `snitest.com`. See the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS).

Borrow a name-to-slot map and one status response buffer per configured certificate. An empty buffer means no staple. Select one index before deciding whether to send a response. The transport must use that same configuration and index for the certificate chain, associated key operations and any stapled response. Reject a missing certificate list or an invalid selected index before sending anything.

The caller supplies a parsed [ASCII DNS name](https://www.rfc-editor.org/rfc/rfc6066.html#section-3) with internationalized labels already encoded. The helper folds ASCII case, strips trailing dots as the tagged code does and bounds the remaining input to 253 bytes. Label validation and X.509 checks belong to the provider. Progressive wildcard lookup reproduces the historical dispatch rule. It cannot authenticate a peer. The test uses an explicit package mapping and opaque bytes. No public TLS import, certificate parser, handshake, key operation or network access is involved.

## UTF-8 operations in go1.0.1

[The byte operations](../library/unicode/utf8/utf8.gown) and [shared string reader](../library/internal/text-rune.gown) adapt the [tagged decoder and encoder](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/utf8/utf8.go) and [test tables](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/utf8/utf8_test.go). See the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Use int for code points and for bytes read from a slice. Pass the output with an exclusive loan. Check the last store before earlier bytes. Keep the original decoder's short-input order, overlong rejection and 21-bit limit. A Gown string uses the stronger [text validity check](../library/internal/utf8.gown). Keep these acceptance sets separate.

## White space in go1.0.1

Use [IsSpace](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/graphic.go) and the 11 [_White_Space ranges](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/tables.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Model the same 26 characters in the [integer predicate](../library/unicode/letter.gown), [edge decoder](../library/internal/space.gown), [compile-time bounds](../compiler/gownc/src/borrowck/limits.rs) and [independent test inputs](../tests/trim.py). The earlier 25-character tests used host categories. The tagged table also trims U+180E. Verify it at both edges and inside a field separator, MIME parameter list and PEM header.

## Byte count boundaries in go1.0.1

For empty patterns, [Count](../library/bytes/bytes.gown) now calls [RuneCount](../library/unicode/utf8/utf8.gown) as in [bytes.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go). [Static counting](../compiler/gownc/src/borrowck/search.rs) matches the [tagged decoder](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/utf8/utf8.go), including its original upper bound. Keep the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). This change affects byte arrays with legacy encodings. The stricter rules for constructing Gown strings stay in force.

## Word boundaries and byte mapping in go1.0.1

Adapt [strings.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [bytes.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go) with their [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). [Word boundaries](../library/internal/word.gown) preserve the original handling of non-ASCII punctuation. The [text](../library/strings/case.gown) and [byte](../library/bytes/case.gown) loops remember the preceding input directly. This preserves the ordered state of the original closure. Byte mapping sizes the encoded replacement before writing out-of-range results. The byte path preserves NUL and encoded surrogates. Each path produces independent storage.

## Simple case folding in go1.0.1

[SimpleFold](../library/unicode/letter.gown) uses [letter.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter.go) and the 63 special pairs in [tables.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/tables.go). A switch represents the small table in Gown. Other code points use lower and upper mappings. [The common comparison](../library/internal/fold.gown) adapts [strings.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [bytes.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go). Use two independent byte offsets so different encodings of equivalent characters stay aligned. Decode borrowed [text](../library/strings/case.gown) and [bytes](../library/bytes/bytes.gown) separately. Keep the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS).

## Unicode character predicates in go1.0.1

[The Gown predicates](../library/unicode/graphic.gown) adapt [graphic.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/graphic.go), [digit.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/digit.go) and [letter.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter.go). Preserve the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). The [shared tables](../compiler/gownc/src/unicode.rs) contain 1,293 ranges from [tables.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/tables.go). The compiler derives private start and end offsets and [emits a checked reader](../compiler/gownc/src/llvm/unicode.rs) in the same order. Gown searches by inclusive endpoints and checks the stride. Latin-1 follows the same path, with the upstream property bits as an independent test. User-defined range tables and the exported category maps remain separate work.

## Unicode case mapping in go1.0.1

[The Gown functions](../library/unicode/letter.gown) adapt [the simple case algorithm](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter.go). The [read-only table](../compiler/gownc/src/llvm/unicode.ll) contains every row of [_CaseRanges](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/tables.go). Check the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Use integer code points in the current scalar representation. Gown performs the binary search and computes paired offsets relative to the start of the range. The private LLVM reader bounds both indices and sign-extends each 32-bit value. The package needs no allocator and does not consult a host locale. Locale-specific cases and multi-character mappings are separate operations.

## Mapping strings in go1.0.1

[The mapping loop](../library/strings/case.gown) uses the tagged [Map and case wrappers](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go). Check the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Copy the unchanged prefix at the first change, grow the output as required and invoke the callback once per input code point. Preserve the drop behavior for negative callback results. Encode U+FFFD for zero, surrogate values and values outside the Unicode range. The upstream identity test shares its storage. Gown gives the caller a separate owner so the result survives source replacement.

Use the same lowercasing for the server name lookup after its ASCII check. Preserve the different [Unix](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_unix.go) and [Windows](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_windows.go) prefix checks in [filepath](../library/path/filepath/path.gown).

## Code point searches in go1.0.1

[The search and trim operations](../library/strings/search.gown) follow [strings.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [the tagged test tables](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go). See the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Advance and retreat by UTF-8 widths. Keep byte indices and the tagged conversion to a byte when the integer passed to `IndexRune` is below 128. The predicate searches preserve the tagged truth inversion used by trimming. `FieldsFunc` appends a new owner at each boundary and evaluates the predicate once per input character. A predicate trim can return a view with one borrowed origin. Cutset forms have two borrowed strings and return an independent owner. The source's invalid byte strings remain byte-slice inputs in Gown.

## String splitting in go1.0.1

[Splitting and joining](../library/strings/split.gown) adapts [explode, genSplit, Fields and Join](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go). The [native cases](../tests/pass/go-split.gown) use the [four upstream tables](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go#L170-L295) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Copy pieces into independent UTF-8 owners. Bound capacity by the actual number of matches. Join reads each piece under a shared loan, including the single-element case. The tagged TLS selector uses both operations on server names.

## String operators in go1.0.1

Adapt [concatstring and cmpstring](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/runtime/string.goc#L142-L192) in [LLVM](../compiler/gownc/src/llvm/string.ll). Sum the lengths with an overflow check, reserve a trailing zero for a nonempty string and copy each input in order. The empty result uses a zero descriptor. Compare bytes as unsigned values through the common prefix, then compare lengths. The [lowering](../compiler/gownc/src/sema/text.rs) combines two operands at a time. A chain can allocate intermediate owners. The [test program](../tests/pass/go-string-ops.gown) adapts [Ken's string examples](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/ken/string.go) with explicit clones when a source is reused after assignment. See the [license](../upstream/go1.0.1/LICENSE) and [patent notice](../upstream/go1.0.1/PATENTS).

## String results in go1.0.1

Follow [Go 1 byte-wise comparison](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/doc/go_spec.html#L3047) and the [string comparison lowering](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/walk.c#L1005-L1045). Gown reuses its existing [length and byte comparison](../compiler/gownc/src/llvm/string.ll) and [checks temporary ownership](memory-model.md#strings-returned-to-a-comparison) before LLVM emission. Use the same input lifetime for ordered comparisons.

## Compound assignment in go1.0.1

The [scanner](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/go/scanner/scanner.go) selects a complete assignment token before a shorter operator. The [parser](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/go.y) lowers compound assignment, increment and decrement through `OASOP`. The [Gown parser](../compiler/gownc/src/frontend/mod.rs) shares its arithmetic operator table with the formatter and builds one update node. The [type checker](../compiler/gownc/src/sema/mod.rs) holds the evaluated destination across the read, calculation and write. This preserves one move of an owned key. The existing shift, arithmetic and access checks apply at both compiler entry points.

The [native cases](../tests/pass/go-assign.gown) adapt [bug317](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/fixedbugs/bug317.go) and [the operator cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/named.go) to Gown's integer buffers and borrowed inputs. Use [the upstream license](../upstream/go1.0.1/LICENSE) and [patent notice](../upstream/go1.0.1/PATENTS). Named numeric types remain open.

## Multipart boundaries in go1.0.1

The [multipart reader](../library/mime/multipart/multipart.gown) follows [NextPart and the tagged delimiter checks](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/multipart/multipart.go#L179-L274). A final closing marker must match exactly. A missing newline after this marker still gives `io.EOF`. A normal delimiter must include a newline. The first delimiter selects CRLF or LF. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

The [nested test](../tests/pass/go-multipart.gown) uses [TestNested](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/multipart/multipart_test.go#L382-L430) and the [nested MIME fixture](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/multipart/testdata/nested-mime). Keep the boundary lines, folded headers and inner texts. Substitute a small attachment payload and feed the source in seven-byte chunks. Gown borrows the input only during construction and returns independent part owners. This buffers the full input and copies each returned part. Lazy reads, canonical header maps, form handling and multipart writing remain open.

## File errors in go1.0.1

[Portable errors and predicates](../library/os/file.gown) follow [error.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/os/error.go). [Unix classification](../compiler/gownc/src/llvm/file-error-posix.ll) uses [the POSIX comparisons](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/os/error_posix.go). [Windows classification](../compiler/gownc/src/llvm/file-error-windows.ll) uses [the access denial change](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/os/error_windows.go#L25-L30) and [system codes](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/syscall/ztypes_windows.go#L8-L20). See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

[Classify the failed stream open](../compiler/gownc/src/llvm/file.ll) before releasing path storage. Keep a static cause, so an error can outlive the borrowed path. On Windows clear stale system status before the call and read [the native cause](https://learn.microsoft.com/en-us/cpp/c-runtime-library/reference/get-doserrno?view=msvc-170) to distinguish access denial from sharing violations. Use the CRT code if no system cause was recorded. Keep Gown's existing `file not found` text. General `PathError` and `SyscallError` records remain open.

## Time parsing and formatting in go1.0.1

The [layout reader](../library/time/layout.gown), [parser](../library/time/parse.gown) and [formatter](../library/time/format.gown) follow the [tagged implementation](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/format.go). Advance indices into borrowed strings and construct an owned result. Preserve [the two-byte minimum after seconds](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/format.go#L716-L735), the year cutoff at 69, space folding and fixed-width zero fields. The tagged parser consumes explicit fractions with zeros. Nines are useful for formatting. The short `-07` offset token is consumed on input. Use `-0700` or `-07:00` on output.

The [native program](../tests/pass/go-time-format.gown) adapts all 17 [format rows](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L222-L241) and 25 [parse rows](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L296-L326). Use an explicit offset and name to reproduce the Pacific sample on every host. Gown currently returns static error descriptions. Go's structured `ParseError`, its dynamic messages and full named-zone lookup remain open. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Calendar and zones in go1.0.1

[Calendar extraction](../library/time/calendar.gown) follows the [year cycles and day offsets](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L612-L701) and [clock arithmetic](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L345-L380). Use floor division for dates before year 1. [UTC tests](../tests/pass/go-calendar.gown) include all six [Go fixtures](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L49-L56). Month and weekday currently share Gown's signed integer representation.

[Zone selection](../library/time/zone.gown) uses the [Windows standard interval, transition dates and Pacific example](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/zoneinfo_windows.go#L20-L143). Compute the two boundaries for the requested year. A zero standard month covers every instant with the base offset alone. Copy up to seven capital letters from the Windows name or seven printable ASCII bytes from a Unix abbreviation. A longer name becomes empty. The offset remains available. Named location files and historical Windows rule changes remain open. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Unix time in go1.0.1

[Calendar methods](../library/time/time.gown) follow the [Go time representation and comparisons](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L34-L69), [epoch](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L230-L239), [Unix methods](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L759-L771) and [normalization](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L865-L880). The [clock adapter](../compiler/gownc/src/llvm/time.ll) implements [Time.Add](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L559-L584) for both user calls and overdue timer delivery. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

Preserve Gown's monotonic readings on values from `Now` and `After`. Ordinary time arithmetic uses whole seconds and a normalized fraction. Fixed-size values carry their location without pointers. A local marker distinguishes the default from UTC. See the [host zone checks](testing.md#go-101-calendar-and-zones) for offset and abbreviation lookup. [The native program](../tests/pass/go-time.gown) adapts [Unix round trips](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L93-L187) and [addition to the next second](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L723-L732).

## Time layouts in go1.0.1

[Layout registration](../compiler/gownc/src/sema/services.rs) and the [native cases](../tests/pass/go-time-layouts.gown) use the [complete public layout table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/format.go#L40-L57). Preserve the spacing, the number of fractional digits and both corrected colons. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

[Resolve the import](../compiler/gownc/src/sema/constants.rs) before looking up a layout. Use the existing string literal rules for a shared argument, an owned copy or a map key. Reject writes at the source location and point back to the import. Keep the calendar and zone checks separate from the layout table.

## SQL execution in go1.0.1

The [command adapter](../compiler/gownc/src/llvm/sql.ll) follows the early return in [DB.Exec](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/database/sql/sql.go#L328-L343). The [conversion code](../compiler/gownc/src/sema/services.rs) follows [subsetTypeArgs](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/database/sql/convert.go#L20-L30) and the integer cases in [DefaultParameterConverter](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/database/sql/driver/types.go). Record the one-based argument position and preserve the first failure. No callback can receive an invalid argument. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

The existing Gown test harness now accepts a second typed callback for commands. The [test](../tests/pass/sql-exec.gown) exercises the same query path after a command. The command borrows a signed integer slice and returns an ID and a row count. A failed result retains its error where Go would return a nil interface. Other argument classes, custom converters, connections, prepared statements and retries remain open.

## ASN.1 lengths in go1.0.1

The [Gown implementation](../library/encoding/asn1/asn1.gown) follows [parseBase128Int and parseTagAndLength](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/asn1/asn1.go#L352-L409) and [marshalInt64 and int64Length](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/asn1/marshal.go#L99-L125). Before consuming another length octet, reject a prefix at or above `1 << 23`. Keep the patched signed 31-bit length limit across hosts. A leading zero in the long form is an error. The upstream table still accepts `81 01` for length one. Preserve that case.

Use a signed destination and a byte count in place of reflection and a borrowed remainder. Write to the destination only after validating every input byte. Signed decoding starts with sign extension, which keeps the 64-bit minimum representable. Preserve the structural and syntax error prefixes. The tag mismatch text omits Go's reflection metadata. Typed errors, other ASN.1 types and field parameters remain open. The [header test](../library/encoding/asn1/asn1_test.gown) adapts the [entire tagged table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/asn1/asn1_test.go#L272-L292). See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## PEM blocks in go1.0.1

The [Gown reader and writer](../library/encoding/pem/pem.gown) adapt the tagged [getLine, Decode, Encode and lineBreaker](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/pem/pem.go). Keep the next byte position independent of the trimmed end. Strip CR only before LF and discard trailing spaces and tabs. A rejected block resumes scanning without recursion. Every nonempty line step advances, including a final whitespace-only line.

The reader borrows the input, validates UTF-8 and NUL constraints on labels and header text, then decodes binary content with the existing [Base64 implementation](../library/encoding/base64/base64.gown). Return the owned block fields separately with a consumed byte count. Pointer results, a record owning a map and a mixed owned and borrowed result list are outside this implementation. `Encode` builds the complete output before one writer call. It propagates a failed write or reports a short one. Header iteration order is unspecified. The closing prefix follows this tag, including its treatment of the label. Empty payloads emitted by the writer round-trip as empty buffers.

The [native cases](../tests/pass/go-pem.gown) use inert bytes in place of the [upstream fixtures](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/pem/pem_test.go). See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## MIME headers in go1.0.1

[Extension lookup](../library/mime/type.gown) and its [nine entries](../tests/pass/go-mime.gown) preserve the case-sensitive built-in table in [type.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/type.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). There is no mutable registry yet. Reading a host MIME database and registering new mappings require separate platform and synchronization work.

The [media type port](../library/mime/mediatype.gown) follows the tagged [grammar](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/grammar.go) and [parser](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/mediatype.go). Return the original error with empty results even when checking the first token or subtype. Go's nil map becomes an owned zero map in Gown. Map insertion takes the key and value. Losing a partial parse drops all of its storage.

[Extended parameters](../library/mime/continuation.gown) keep a flat table of numbered sections and a separate set of base names. This preserves the lookup order without aliasing a writable nested map. Validate UTF-8 after joining sections so one character may span several sections. Share [hex decoding](../library/internal/unhex.gown) with URL queries. A literal plus sign stays a plus in a MIME parameter.

The [tagged tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/mediatype_test.go) cover token errors, quoted text, RFC 2231, duplicate names and serialization. The formatter accepts ASCII parameter values. Keep extension lookup and multipart handling separate. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Flag declarations in go1.0.1

[FlagSet](../library/flag/flag.gown) adapts the [declarations and parse loop](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/flag/flag.go) and [testParse](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/flag/flag_test.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). The first patch corrects pointer and value examples. Use a typed name with a fresh shared borrow for each read. The set owns copies of declared names, usage, defaults and current values. Parsing consumes the argument slice and preserves its unparsed suffix. Registration currently copies the existing columns. Parsing invalid booleans returns an error and leaves the previous value intact. Use explicit error returns for help and duplicate declarations. Pointer destinations, global flags, exit policies, custom values and additional numeric kinds remain open.

## Integer and boolean parsing in go1.0.1

[Value parsing](../library/strconv/parse.gown) adapts [atoi.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/atoi.go) and [atob.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/atob.go). The [fixture](../tests/pass/go-parse-values.gown) uses the [integer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/atoi_test.go) and [boolean](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/atob_test.go) tables under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). These are the scalar parsers behind the tagged flag values. Bound widths before shifting, keep the unsigned range signal separate from syntax failure and return Gown errors. The structured `NumError` fields remain open. Keep the existing `Atoi` decimal diagnostics.

## Signed integer formatting in go1.0.1

The [formatter](../library/fmt/format.gown) uses [format.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/fmt/format.go) for scratch storage, integer digits, signs, padding and prefixes. The [printing loop](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/fmt/print.go#L995) supplies flag parsing, width and precision, operand order and diagnostic text. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

The patch increases the scratch array from 64 to 65 bytes. The [new test](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/fmt/fmt_test.go#L465) exercises every byte. Gown keeps a nonpositive magnitude until division ends. The minimum value always fits. Larger padding goes straight to the destination. Check field sizes before multiplication or negation, bound padding to one million per field and treat an unfinished precision as a missing verb. Preserve whole UTF-8 code points in malformed formats. The final byte-to-text conversion is private to the bundled implementation.

The public calls use signed integer arguments, the declared [variadic ownership rules](language.md#function-arguments) and the original Go flag spellings. Retain the existing `fmt.Errorf` signature. Track the other Go argument classes, printing to writers and scanning in the [inventory](go1-baseline.md#inherited-package-review).

## Variadic calls in go1.0.1

The [parameter parser](../compiler/gownc/src/frontend/mod.rs) adapts [tryVarType](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/go/parser/parser.go). The [call checker](../compiler/gownc/src/sema/mod.rs) follows [ascompatte](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/walk.c#L1467-L1492) for the last argument. Go can pass a slice descriptor with other references still active. Gown moves the original owner on expansion. The ordinary buffer constructor evaluates all remaining expressions when packing a new slice. An empty tail provides an empty owner. The MIR and ABI use the same buffer parameter for either form.

The [example](../examples/variadic.gown) adapts the integer summation and forwarding cases in [test/ddd.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/ddd.go). See the [license](../upstream/go1.0.1/LICENSE), [patent grant](../upstream/go1.0.1/PATENTS) and [coverage limits](language.md#function-arguments). This inherited feature supports the signed integer formatting patch. Other element types and callable forms remain open.

## JSON field names in go1.0.1

The [encoder change](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/json/encode.go#L414) expands the punctuation accepted by `isValidTag`. [Parsing a field](../compiler/gownc/src/frontend/mod.rs) applies that test before generating any adapter. Gown reports malformed explicit tags at compile time. The Go encoder falls back to the field name. The [existing adapter](../compiler/gownc/src/sema/json.rs) already sends both tags and values through [quote](../library/encoding/json/encode.gown).

The [range lookup](../compiler/gownc/src/frontend/unicode.rs) adapts [letter.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter.go) and reads [shared data](../compiler/gownc/src/unicode.rs) with the 414 letter and 38 decimal digit triples from [tables.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/tables.go) in their original order. Combine the 16-bit and 32-bit arrays within each category and preserve the stride. This pins character membership to Unicode 6.0.0 across Rust versions. The [Go notices](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS) accompany the port.

The [record case](../tests/data/json/tagkeys.gown) adapts [TestStructTagObjectKey](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/json/tagkey_test.go). Gown also needs [typed error paths](../compiler/gownc/src/llvm/issues.rs). Split the private error descriptor at the first and last separators so a key containing a vertical bar survives a failed transaction.

## Nested capture flow in go1.0.1

[escfunc, esc and flow](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/esc.c) analyze a closure independently and follow parameter references to the original binding. The [regressions](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/escape2.go) include a captured reference sent across a channel in foo125, a nested reference in foo129 and an asynchronous escape in foo132.

Gown's [capture walk](../compiler/gownc/src/sema/tasks.rs) follows the same value flow at each launch. [Gown ownership](memory-model.md#nested-worker-captures) transfers an available owner in a task packet and rejects an escaping borrow. No implicit heap promotion extends a loan. [Compiler cases](../compiler/gownc/tests/closures.rs) check original and intermediate bindings, parameter shadowing and callbacks. The adapted cases cover directly launched children. General function values and synchronous closures still need separate baseline review. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## HTML and query escaping in go1.0.1

[escape and EscapeString](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/html/escape.go#L202) supply the [HTML implementation](../library/html/escape.gown). Keep the five replacements and scan to the first affected byte. The input is borrowed. The unchanged path explicitly copies it into the owned result. The other path uses a byte buffer in place of Go's writer.

[shouldEscape, escape and unescape](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/url/url.go#L67) supply [query component encoding](../library/net/url/url.gown). The first pass counts replacements or checks percent syntax. The second fills a pre-sized output buffer. The [existing UTF-8 validator](../library/internal/utf8.gown) checks the decoded buffer before promotion to text. The borrowed input survives success and failure. Gown reports malformed escapes through a static error. Go's typed EscapeError with the offending bytes, other URL modes and HTML unescaping remain open.

[Sixteen Go cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/url/url_test.go#L308) retain the original input, output and error expectations in the [Gown fixture](../tests/pass/go-escape.gown). Include [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS) with the adaptation.

## ASCII85 in go1.0.1

The [Go 1.0.1 encoder and decoder](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/ascii85/ascii85.go) provide `MaxEncodedLen`, `Encode` and `Decode` in the [Gown package](../library/encoding/ascii85/ascii85.gown). In the Go patch the zero branch advances the input by four before continuing. Gown advances a shared-source index by the block length before either output path. It keeps Go's five-byte scratch window, uint32 packing, zero abbreviation, ignored whitespace and final padding. Checked narrowing masks each output byte.

The [Go test pairs and corrupt inputs](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/ascii85/ascii85_test.go) supply the [native cases](../tests/pass/go-ascii85.gown). Include [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS). The [bounds checker](../compiler/gownc/src/borrowck/limits.rs) counts only proven nonzero groups when excluding compression. The [shared error representation](architecture.md#structured-json-adapters) preserves the offset of `CorruptInputError` with no heap allocation. `NewEncoder` and `NewDecoder` remain open.

## Base64 in go1.0.1

[The tagged implementation](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/base64/base64.go) supplies the alphabets, sizing formulas, bit groups, padding and failure offsets for the [Gown package](../library/encoding/base64/base64.gown). The two unavailable mutable package globals become statically checked package member calls. A digit calculation replaces the two tables for these fixed alphabets. Encoding writes the last byte of each group first. Decoding uses the original byte index to distinguish wrong and missing padding and returns the output prefix on failure. A shortened result from `DecodeString` needs independent storage to survive cleanup of the working buffer.

The [tagged tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/base64/base64_test.go) provide 18 pairs, all nine malformed inputs and nine newline forms in the [fixture](../tests/pass/go-base64.gown). Keep the original [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS). The new offsets also apply to ASCII85. Typed inspection uses the existing Gown `errors.As` convention. Custom encodings, first-class encoding values, streaming constructors and dedicated `Error()` methods remain open.

## Forwarding multiple results in go1.0.1

The [ORETURN check](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/typecheck.c#L1460) and [ascompatte](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/walk.c#L1422) in the 2009 Go compiler treat a sole multi-result call as an ordered result list. The [Gown checker](../compiler/gownc/src/sema/mod.rs) uses its existing call lowering and typed result temporaries. Each result must match exactly. Cleanup releases only the surrounding locals. The [compiler tests](../compiler/gownc/tests/results.rs) and [owner fixture](../tests/pass/results.gown) cover transfers and mismatches. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Repository snapshots in go1.0.1

The [Go selectTag loop](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/get.go#L340) ignores the installed version and searches for `go1`. Its [active case](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/tag_test.go#L89) includes 35 candidate labels. Earlier numeric, weekly and release comparisons are commented out in the source. The [dynamic lookup](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/vcs.go#L422) checks for a slash and a dot in the leading hostname before contacting a server.

The [Gown selector](../cmd/gown/src/project/repository.rs) applies those decisions to already materialized snapshots under the [package root](../cmd/gown/src/project.rs). It follows the existing `PATH@VERSION` layout, using `PATH@go1` for the matching checkout and plain `PATH` for the default. Actual directory names preserve case even on case-insensitive hosts. Local module names, mapped files and explicit version pins keep their own rules. Network retrieval, metadata discovery, installation and VCS updates remain open. No operation here changes a release tag. Keep [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS) with this work.

## Joining slash paths in go1.0.1

[Join](../library/path/join.gown) and its [test program](../tests/pass/go-path-join.gown) follow the [tagged implementation](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/path.go) and [argument forwarding table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/path_test.go). See the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Determine the first nonempty component and joined size in one pass. Copy the components and separators into a single buffer, then clean the slash path. Each package supplies its own separator and cleaning function.

Gown's earlier two-argument form borrowed both inputs. The tagged signature accepts a variadic tail, which Gown passes as an owned slice. For a caller that needs both names after the call, write `path.Join(strings.Clone(dir), strings.Clone(file))`. No package-specific rule changes how a shared input or a moved argument is checked.

## Slash path matching in go1.0.1

[Match and its helpers](../library/path/match.gown) follow the tagged [matching algorithm](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/match.go) and [table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/match_test.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Carry byte offsets into the two shared strings so each star retry can follow the original byte order without constructing an invalid UTF-8 substring. The decoder handles the one-byte replacement case when a retry starts inside a code point. Keep the original early mismatch when a later bad pattern is never visited. Expose a single sentinel for the import, including aliased imports.

## Host paths in go1.0.1

The two path changes in the first patch document the trailing separator rule for [slash paths](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/path.go) and [host paths](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path.go). Retain [path.Clean](../library/path/path.gown) and reuse its backtracking loop after removing the volume and normalizing separators. The [host implementation](../library/path/filepath/path.gown) adapts the tagged lexical operations, including the original [Windows volume scan](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_windows.go) and [Unix rules](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_unix.go). It builds independent strings except for the borrowed `Ext` suffix. The volume is never part of the backtracking window. `Rel` compares complete components and uses static errors.

The [host cases](../tests/pass/go-filepath.gown) derive from [the tagged tables](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_test.go). Check host-specific byte values and expected strings independently. The [shared Join](../library/path/join.gown) uses the host separator from the [tagged path code](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path.go). The [shared matcher](../library/path/match.gown) follows [host matching](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/match.go) and [the original Windows exclusions](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/match_test.go). Each package has a distinct `ErrBadPattern` identity. [Prefix matching](#mapping-strings-in-go101) uses simple case conversion on Windows. Filesystem traversal, absolute path expansion and symbolic link resolution remain open. Include [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Choose the source

For each [release after 1.0.0](go-language-plan.md#release-workflow), the [matching Go tag](go-release-index.md) determines the source and the complete feature set. For example, use `golang/go` at `go1.1` to produce `tsmvision/gown` at `go1.1`. Read the [Go 1.1 notes](https://go.dev/doc/go1.1) and compare the source and tests with `go1.0.3`. For each [change](go-language-plan.md#adapting-a-source-change), locate the corresponding Gown code before editing. Keep a working port, adapt additions and fixes with their tests, and follow verified removals or replacements.

When a Go file cannot be used directly, port the relevant algorithm and test cases. Write new code only for the parts that require a different implementation. Record the upstream path and symbol, the Gown destination and why ownership, borrowing, cleanup or the native boundary required each difference.

The Go 1.27.5 references below document the origin of existing Gown code. The target version determines which features are public. Validate the [inherited baseline](go-language-plan.md#inherited-work) first. Track both the original port and the source for the requested version.

Start with the narrowest working unit. Inspect its imports, generated inputs, initialization, target assumptions, memory model, build tags and license. Compare it with the smallest example required by Gown. Record the source path and commit before editing. Do not fetch from a moving branch during a build.

| Reuse option, in preferred order | Example | What to preserve |
|---|---|---|
| Use the upstream file or data unchanged | A channel regression, parsing cases, test vectors or a lookup table | Exact bytes, upstream path, commit, applicable notices and expected results |
| Adapt at the boundary | Supply fixed input to an upstream test or translate a test runner's assertions | Original operation, order, edge cases and failure conditions |
| Port the relevant code | Carry over a parser rule or algorithm into Rust, Gown or a runtime helper | Original logic, invariants, attribution and independent comparison cases |
| Replace only incompatible parts | Ownership transfer, loan checking, LLVM lowering, task stack management or host ABI | Document the incompatibility, the changed behavior and its regression test |

Use an existing implementation when it fits. Add missing checks, remove dependencies that conflict with the target and modify the smallest necessary surface. Avoid a parallel implementation when an existing Gown component already supplies the required behavior. Preserve upstream originals separately from adaptations so the next patch can be reviewed against the same base.

## Boundaries that affect reuse

- **Ownership.** Copying a reference in Go can preserve aliases. In native Gown, preserve the declared ownership and borrowing contract. Reject invalid moves and escaping loans before emitting code. Never hide a copy to make a port pass.
- **Compiler.** Keep Rust safety guarantees, typed MIR, source locations and the common validation path. A Go front-end rule can supply cases and logic even when the surrounding AST is different.
- **Runtime.** Check access to Go runtime internals, collector barriers, stack maps, goroutine state and assembly before porting. The [Go scheduler](https://go.dev/src/runtime/proc.go) depends on [runtime structures](https://go.dev/src/runtime/HACKING.md). Reuse its applicable algorithms and tests. Adapt scheduling and cleanup where the native stack and ownership model differ.
- **Build.** Preserve offline builds, native host linking and the `core`, `alloc` and `std` boundaries. Keep any reference compiler isolated from ordinary Gown builds. Reusing source does not automatically add Go package resolution or require linking the Go runtime.
- **Validation.** Run applicable upstream examples and the matching Gown tests. Record expected outputs, rejects and deliberate differences. Verify source locations, cleanup paths, optimization levels and [host results](testing.md#desktop-acceptance). Distinguish an unchanged upstream run, a ported case and an independently written regression.

## Systems programming

Gown aims to give developers the control over bytes, layout, memory and native interfaces familiar from C and C++. Work within the [current plan](release-plan.md) first. The following examples distinguish existing behavior from future design.

| Area | Gown decision | Verification |
|---|---|---|
| Ownership and borrowing | Copy small values. Move owners. Use `&T` for shared reads and `&mut T` for exclusive access. Track the origin of returned views. | Compile the [buffer round trip](../examples/channel-transfer.gown) and reject [sender reuse](../tests/fail/channel-moved.gown) at the next access. |
| Deterministic cleanup | Pair resource acquisition and release on normal returns, early returns and canceled worker exits. No hidden clone or mandatory tracing collector. | Count live owners and releases. Check both deferred cleanup and explicit close errors. |
| Binary operations | Keep bounds checks for borrowed buffers. Extend [word access](../examples/write-word.gown) with the [0.8.0 integer and bit operations](release-plan.md#080-integer-widths-and-binary-data). | Compare bytes at unaligned offsets in both orders. Reject invalid constant shifts and conversions. |
| Layout and ABI | Use explicit size, alignment and lifetime contracts for native layouts and the [C boundary](platform-abi.md). The 0.20.0 work expands the interface. | Compare offsets, sizes, return values and release responsibility with a C fixture on each desktop host. |
| Raw storage | Keep allocation policy, pointer arithmetic, alignment, aliasing and lifetime obligations visible. Raw dereferences and unchecked access require a separately specified unsafe boundary. | Future tests must reject unchecked operations in safe code and exercise bounded wrappers. Keep Rust's ban on unsafe code in the compiler. |

The last row is a design direction. It introduces no syntax in the current compiler. Direct C++ ABI support and embedded targets stay outside 1.0.0. A stable C interface can still connect a native library to Gown.

## Example adaptation

A Go implementation may pass a slice descriptor with shared access to the same storage. Preserve the algorithm while adapting its data flow. A read-only helper can borrow the input. A writer must have exclusive access for the duration of the write. A task taking a buffer receives its owner. A caller needing an independent copy requests one explicitly. Preserve diagnostics and source locations for violations.

The [Go channel relay](scheduler.md#upstream-channel-chain) demonstrates test reuse. A port of runtime code must also identify the actual upstream functions, what changed in their data structures and which checks cover the transferred logic. Count implementation reuse and test reuse separately.

## Integer operations

Gown 0.8.0 uses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. The [parser](../compiler/gownc/src/frontend/mod.rs) adapts the operator groups in [Token.Precedence](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/token/token.go). Gown parses short-circuit operators separately. [Compiler tests](../compiler/gownc/tests/bits.rs) distinguish address-taking from masking and check constant overflow, negative counts and full-width shifts.

The [integer range checks](../compiler/gownc/src/integer.rs) port the signed and unsigned cases of [representableConst](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/types/const.go) from that same revision. Gown uses an exact 128-bit intermediate for the eight integer ranges. The same limits drive the [constant evaluator](../compiler/gownc/src/sema/constants.rs), known-value diagnostics and runtime guards. [Boundary tests](../compiler/gownc/tests/widths.rs) cover narrowing, sign changes and the upper half of `uint64`.

The [binary package](../library/encoding/binary/binary.gown) ports the little- and big-endian read, write and append functions for 16-, 32- and 64-bit words from [binary.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/binary/binary.go). Each byte is selected with the upstream shift and an explicit mask to keep checked narrowing safe. The first store touches the last required index, so short input fails before any mutation. The reader borrows, the writer borrows exclusively and append consumes the buffer. See the [byte-order tests](../compiler/gownc/tests/byte_order.rs), [license](../library/encoding/binary/LICENSE) and [patent notice](../library/encoding/binary/PATENTS).

The [unaligned packet](../examples/packets.gown) uses the unsigned fields of `s` in [binary_test.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/binary/binary_test.go). [The expected output](../tests/smoke.py) uses bytes 15 through 29 at zero-based offsets in the upstream `big` and `little` arrays. The first byte is a sentinel, so the three fields start at unaligned offsets. The Gown program tests both writes and appends, checks the trailing neighbor and exercises `uint64` with all bits set.

## Floating-point operations

The 0.9.0 port uses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`.

| Go code | Gown adaptation and evidence |
|---|---|
| [scanNumber](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/scanner/scanner.go) | The [lexer](../compiler/gownc/src/frontend/lexer.rs) scans decimal digits, the optional point and an exponent with a required digit. It leaves other radices outside the grammar. |
| [representableConst and roundFloat32](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/const.go) | The [evaluator](../compiler/gownc/src/float.rs) checks the rounded value at each declared width. Gown uses finite, fixed precision constants. |
| [decimal.set, commonPrefixLenIgnoreCase and special](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/atof.go) | The [Gown functions](../library/strconv/float.gown) validate borrowed decimal text before conversion. The [runtime](../compiler/gownc/src/llvm/decimal.ll) terminates a private copy, calls the host converter at the requested width and frees the copy. |
| [fmtEFG](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/ftoa.go) | Keep the general-format exponent thresholds and fixed-width zero padding. Replay [90 numeric decimal cases](../tests/pass/go-formats.gown) from [ftoatests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/ftoa_test.go). Use the chosen decimal digits directly in shortest mode. Explicit precision uses the host library. |
| [shortFloat and uscale](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/uscale.go) | The [Gown port](../library/strconv/uscale.gown) keeps both rounding boundaries and the even-significand rule. LLVM supplies the raw bits, the full 128-bit product and a bounds-checked lookup. Use an owned byte buffer for the ASCII result. |
| [pow10tab.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/pow10tab.go) | The [unchanged table](../library/strconv/upstream/pow10tab.go) has Git blob ID `e1687f07076339e4c7a85c2115b34bc73156a2f9`. Embed its 696 pairs of 64-bit words as private data in [LLVM](../compiler/gownc/src/llvm/float.rs). Verify every binary power with [exact fractions](../tests/decimal_powers.py). |
| [atoftests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/atof_test.go) | The [first 20 decimal vectors](../tests/pass/go-decimals.gown) retain the inputs, expected text and syntax-error status. Check an extra parse of each output. |

Retain the [license](../library/strconv/LICENSE) and [patent grant](../library/strconv/PATENTS) alongside the library. Test host conversions in the C numeric locale. No Go tools are required for a native Gown build.

## Collections of owners

Gown 0.10.0 reuses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. Preserve the [license](../library/slices/LICENSE) and [patent grant](../library/slices/PATENTS).

- [nextslicecap](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/slice.go) supplies the doubling rule, the threshold of 256 and the transition to smaller increases. The [LLVM port](../compiler/gownc/src/llvm/owners.ll) checks the stride before calling the selected allocator. The stored capacity counts usable slots without allocator size-class rounding. Check the [threshold and later steps](../tests/pass/owner-growth.gown).
- [Delete and Clone](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/slices/slices.go) supply the tail move, tail clearing and independent destination. Gown moves a removed element to the caller and requires exclusive access. The [clone helper](../compiler/gownc/src/llvm/owners.rs) recursively copies payloads because sharing a Go slice header would duplicate ownership.
- The [clone and removal sample](../tests/pass/go-clone.gown) adapts `TestClone` and the single-element removal in `deleteTests` from [slices_test.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/slices/slices_test.go). Wrap each integer in its own buffer, modify the original and check the clone before removing first and last elements.

## Dynamic maps

Gown 0.11.0 uses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [grouped lookup](../compiler/gownc/src/llvm/map_groups.ll) ports [ctrlGroupMatchH2](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/runtime/maps/group.go) and [getWithKeySmall](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/runtime/maps/map.go). Retain the bytewise comparison, lowest candidate and full equality check. Walk contiguous groups and compact on deletion so only live slots require cleanup. The string fingerprint uses [sum64a.Write](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/hash/fnv/fnv.go).
- [Copy and EqualFunc](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/maps/maps.go) supply the iteration and early return rules in [map_api.ll](../compiler/gownc/src/llvm/map_api.ll). Gown's explicit copy owns independent key bytes. The [adapted TestCopy](../tests/pass/go-map-copy.gown) uses the same powers of two and added pair as [maps_test.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/maps/maps_test.go). String keys exercise the public count helpers. [Self-copy](../tests/fail/map-copy-alias.gown) would overlap a shared and an exclusive loan.

## Generic records and queues

Gown 0.12.0 uses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. Retain the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- [The queue package](../examples/local/demo/queue.gown) ports [src/internal/fuzz/queue.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/fuzz/queue.go). Preserve the initial capacity of eight, doubling rule, logical head, circular indices and FIFO transfer during growth. Replace interface storage and nil clearing with a typed replacement in each consumed slot. Grow into an initialized prefix. A removed buffer has one owner.
- [The queue rotation case](../tests/pass/go-queue.gown) adapts [TestQueue](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/fuzz/queue_test.go). Check every length and element in the same order. A field borrow supplies the peek. The [second program](../examples/queue.gown) forces wraparound during growth with owned buffers.
- [Go's instance lookup](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/instantiate.go) provides the identity rule. The [Gown frontend](../compiler/gownc/src/frontend/instances.rs) uses a finite domain and canonical argument names. The normal package graph shares one declaration per package, name and argument. Gown still checks moves, field borrows and cleanup independently for each instance.

## Provenance and updates

For each imported unit, record the upstream repository, path, tag, full commit, local path, modifications and verification method. Keep the applicable copyright headers, license, notices and any separate file terms. Review the [Go license](https://go.dev/LICENSE), [patent grant](https://go.dev/PATENTS) and the selected files at that revision. Vendored third-party sources and generated inputs can carry different terms. Preserve required notices in distributed sources and include applicable license text and disclaimers in binary release materials. Avoid implying endorsement.

On an upgrade, compare the old pinned source with the new tag. Reapply documented differences and run the original and adapted tests where supported. If the change has no effect on Gown, explain why in the release evidence. Keep existing public Gown behavior unless the release contract explicitly permits a change.

## Method sets and streaming copies

These ports use Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [method checker](../compiler/gownc/src/sema/interfaces.rs) adapts [missingMethod](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/lookup.go). Walk the required methods, distinguish fields, visibility, absence and wrong signatures, and stop at the first failure. Use Gown receiver modes and loan origins in the comparison. Embedded field promotion and type assertions remain outside this implementation.
- [CopyBuffer](../library/io/copy.gown) ports the [copyBuffer loop](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io.go). Keep the read and write order, byte counts, precedence of errors and EOF handling. Require a caller-owned scratch buffer. Omit optional method assertions and the fallback allocation. Return errors for invalid read counts, an empty buffer and repeated empty reads.
- [The copy regression](../tests/pass/go-copy-buffer.gown) adapts [TestCopyBuffer, TestCopyReadErrWriteErr and TestCopyLargeWriter](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io_test.go). Keep the one-byte buffer, original message, conflicting failures and excessive counts with and without a writer error. Compare each byte during the write. The [stream example](../examples/streams.gown) independently checks that a short final read is delivered before its error.

## Package files and module requirements

All sources below are from Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. The vendored module library uses the same [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [directory provider](../cmd/gown/src/project.rs) adapts [ParseDir](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/parser/interface.go) and [matchFile](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/build/build.go). Keep directory enumeration, extension filtering and hidden-file rules. Use `.gown`, reserve versioned entries and require one package name per directory.
- The [parser](../compiler/gownc/src/frontend/mod.rs) follows [MergePackageFiles](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/ast/filter.go) in deterministic file order. Preserve duplicate declarations for diagnostics and keep source positions. The [duplicate method test](../compiler/gownc/tests/modules.rs) adapts [TestFilterDuplicates](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/ast/filter_test.go). Distinguish methods by receiver type. Reject repetitions even if only the receiver mode differs.
- The manifest reader ports the `module` and `require` directive checks from [modfile/rule.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/vendor/golang.org/x/mod/modfile/rule.go). Reuse Gown's existing exact version parser and local path rules. No network, path rewriting or dependency solver is involved.

## Formatting and test discovery

These adaptations use Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` with its [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [formatter](../compiler/gownc/src/frontend/format.rs) adapts [Source](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/format/format.go) and [linebreak](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/printer/nodes.go). Parse first and limit blank lines. Keep Gown import order for deterministic initialization and check the printed tokens against the originals. The [CLI writer](../cmd/gown/src/format.rs) adapts the checks in [writeFile](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/gofmt/gofmt.go) to a temporary file beside each input.
- [Discovery](../compiler/gownc/src/testing.rs) ports [isTest and isTestFunc](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/go/internal/load/test.go). Preserve the lowercase boundary. Require a checked exclusive borrow of `testing.T`. The [test state](../library/testing/testing.gown) adapts [Fail](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/testing/testing.go) to store the first failure position. The exclusive loan prevents concurrent mutation.

## File output and portable path operations

The following sources are pinned to Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under this [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [WriteFile port](../library/os/file.gown) and [host adapter](../compiler/gownc/src/llvm/write-file.ll) follow [Create, WriteFile and File.Write](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/os/file.go). Preserve creation, truncation, short counts, explicit close and the first error. Gown borrows the data, uses a checked integer permission mask and consumes the handle on close.
- [Copy](../library/io/copy.gown) adapts the default buffer path in [copyBuffer](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io.go). Use 32 KiB, reborrow both interfaces and delegate to the existing loop. Leave specialized method fast paths out.
- [Portable paths](../library/path/path.gown) adapt [path.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/path/path.go). Keep the root and parent boundary during backtracking. Use an owned buffer and a borrowed extension. The original two-input join has been replaced by [the go1.0.1 variadic Join](#joining-slash-paths-in-go101). [Path checks](../tests/data/streams/path_test.gown) use the matching [test tables](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/path/path_test.go) including the two-element join cases. Repeat every clean call on its own output.

## Structured JSON and typed causes

Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` supplies the following code under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [encoder](../library/encoding/json/encode.gown) adapts [appendString and mapEncoder.encode](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/json/encode.go). Preserve control characters through escaping and sort the extracted keys. The Gown version borrows valid UTF-8, appends into a moved byte buffer and sorts indexes into owned key copies. Encode byte buffers as arrays of numbers.
- The [adapters](../compiler/gownc/src/sema/json.rs) specialize the object and array loops in [decode.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/json/decode.go) for known layouts. Decode into a fresh owner, reject unrecognized fields and commit only on complete success. Required fields are opt-in.
- [Typed error matching](../compiler/gownc/src/llvm/issues.rs) adapts [as](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/errors/wrap.go) to Gown's static single-cause representation. Resolve a typed decoder descriptor and only then write through the exclusive target. The same printable message alone cannot satisfy the match.

## TCP streams

The [Go 1.0.1 TCP close change](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/tcpsock_posix.go#L107-L112) removes a write to the descriptor field after close. Gown's [close path](../compiler/gownc/src/llvm/net.ll) already takes the socket by value. An exclusive operation excludes another close, and a worker transfer makes subsequent use of the original owner a compile-time error. Exercise the distinction with [worker cleanup](../tests/data/net/close.gown) and a [live descriptor table](../tests/net_probe.c). Raw IP, UDP, Unix-domain connections and descriptor duplication require their own implementations.

The [host adapter](../compiler/gownc/src/llvm/net.c) adapts Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- Port the retry loops in [FD.Read and FD.Write](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/poll/fd_unix.go) to the three desktop socket APIs. Preserve completed counts and retry interrupted or blocked operations. Gown uses its exclusive receiver and retained buffer loans in place of descriptor locks. The pooled path suspends the current task between readiness checks.
- Adapt the numeric loop from [parsePort](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/port.go) to bounded bytes. Require unsigned decimal ports and reject out-of-range values before creating a socket. This adapter omits service name lookup and DNS.

## HTTP services

The [static file handler](../library/net/http/files.gown) adapts [Dir and FileServer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/fs.go) and [StripPrefix](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/server.go#L714-L724). The [file fixture](../tests/pass/go-file-server.gown) follows [ExampleFileServer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/example_test.go#L53-L56) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Use an owned mux and a project-local directory. Lower the nested registration to literal references with static lifetime. Load the checked reader only for file routes. Each request defers closing the opened file. Reject traversal components before opening and enforce the existing wire format and size bounds. This supports trusted local text trees. The host open operation follows symlinks. Full file system interfaces and directory traversal semantics remain separate work.

[Content detection](../library/net/http/sniff.gown) follows the signature order in [sniff.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/sniff.go). The [fixture](../tests/pass/go-content-type.gown) includes all ten enabled [upstream cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/sniff_test.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Bound a shared byte slice once and replace signature interfaces with checked prefix comparisons. Keep the four-byte minimum for byte-order masks and the original RAR spelling. MP4 matching was disabled in the tag.

[StatusText and the public constants](../library/net/http/status.gown) and their [test data](../tests/pass/go-http-status.gown) use [Go 1.0.1 status.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/status.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). The Gown switch returns a fresh string per call and the empty string on a miss. The compiler exposes public constants under the package qualifier so aliases work in calls and integer expressions.

The [redirect helper](../library/net/http/redirect.gown) adapts [Redirect and htmlReplacer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/server.go#L725-L796) with the scheme test and percent checks from [net/url](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/url/url.go). Reuse Gown's `path.Split`, `path.Clean` and `html.EscapeString`. The [recorder cases](../tests/pass/go-http-redirect.gown) include both [TestRedirectMunging](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/serve_test.go#L810-L828) targets under the same [Go 1.0.1 terms](../upstream/go1.0.1/LICENSE). Only the GET note uses the new numeric quote entities. The service bounds Location and rejects control characters before transmission. The helper does not implement the full URL authority parser or client redirect traversal.

The [checked transport](../library/net/http/transport.gown) adapts Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- Adapt the accept loop and shutdown wait in [Server.Serve and Server.Shutdown](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/server.go). Transfer each accepted socket into a checked worker. Limit simultaneous requests, cancel the pending accept and wait on an atomic active count.
- Adapt [parseRequestLine](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/request.go) and [ReadResponse](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/response.go) to checked byte offsets, a single request method and HTTP/1.1. Preserve the exact three-digit status check.
- Specialize [parseContentLength](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/transfer.go) for bounded decimal lengths. Reject duplicate lengths, transfer encodings and bodies on requests.

## Native declaration generation

The [header writer](../compiler/gownc/src/header.rs) adapts [exportParamName, writeExportHeader and writeExports](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/cgo/out.go) from Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS). Preserve the path-independent prologue, positional fallback, C linkage and signature traversal. Emit fixed-width native types directly from checked Gown declarations. A positional prefix keeps parameter names clear of C keywords. Borrowed arrays use a pointer to the whole array and ordinary shared borrows use const. The native boundary needs no Go runtime bridge.

## Documentation and diagnostics

Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` supplies these adaptations under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [API selector](../compiler/gownc/src/frontend/doc.rs) adapts [filterDecl, fileExports and filterFieldList](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/doc/exports.go) to Gown's parsed declarations and grouped members. Preserve original source order, report a generic declaration once and add the permissions determined by the signature.
- The [diagnostic formatter](../cmd/gown/src/diagnostics.rs) adapts [appendString](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/json/encode.go) to a Rust string. Emit control escapes, preserve UTF-8 text and escape Unicode line separators before writing a single record.

## Toolchain location

[Distribution checks](../cmd/gown/src/distribution.rs) port the executable-relative lookup from Go 1.27.5 [findGOROOT](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/go/internal/cfg/cfg.go) and the [compiler version check](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/base/flag.go). Gown has a single native bin directory, embeds its bundled packages and reads only the adjacent distribution stamp. It has no configurable global package tree. A missing stamp in a versioned distribution or a mismatch stops compilation before any output opens.
