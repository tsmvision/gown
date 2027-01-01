# go1.27.5

Gown `go1.27.5` adapts [Go 1.27.5](https://go.dev/doc/devel/release#go1.27.0) for ownership, borrowing and explicit low-level operations. The version identifies the upstream source. The [Gown contract](compatibility.md) covers the supported subset. See the [migration guide](migration.md) for changes from [Gown 1.0.0](https://github.com/tsmvision/gown/blob/v1.0.0/docs/release-notes.md).

## Changes since 1.0.0

These changes include earlier Gown ports retained across the change of source baseline. See the [reuse guide](go-reuse.md) for their original sources.

- In this archived release `gown version` prints `gown version go1.27.5`. See [current CLI conventions](cli.md) for the host suffix and the removal of global version aliases.
- The CLI, archive metadata, library stamp and manuals use the exact Go release ID. An installation rejects a library stamp from any other release. Local dependency versions still use `vX.Y.Z`.
- JSON field tags accept the punctuation, Unicode letters and decimal digits from the tagged Go encoder. Typed decode errors retain the entire path, including vertical bars.
- A worker literal can directly launch a child worker. Ownership follows the original binding through both launches. An escaping borrow reports the launch, binding and captured use.
- The new `html.EscapeString`, `url.QueryEscape` and `url.QueryUnescape` functions borrow their input and return owned text. The decoder rejects invalid percent escapes, malformed UTF-8 and NUL.
- `encoding/ascii85` now advances past each group of four zero bytes. The buffer API checks proven destination shortages and rejected aliases before emission.
- `encoding/base64` supplies standard and URL alphabet buffer and string calls. `errors.As` recovers the original input position from both Base64 and ASCII85 corruption errors, even after wrapping.
- A single `return decode(data)` can forward every result of a call in order. A wrong result count or type reports `E103`.
- Offline repository imports under `--package-root` recognize an exact `@go1` checkout for unpinned hosted paths. Explicit mappings and manifest versions keep precedence.
- The new `path/filepath` package handles lexical paths, volume names, relative paths and path lists using native separators. The existing `path` package keeps slash semantics on all hosts.
- A final parameter such as `values ...int` takes individual integers or an owned slice expanded with `values...`. Deferred calls and workers take ownership at registration or launch.
- `fmt.Sprint`, `fmt.Sprintln` and `fmt.Sprintf` return owned strings for integer arguments. Binary formatting preserves the sign and all 64 digits of the minimum signed value.
- `mime.ParseMediaType` returns empty results and a diagnostic for malformed headers. `mime.FormatMediaType` writes ASCII parameters from a borrowed map.
- `encoding/pem` reads and writes Base64 blocks. A trailing space or tab on a label, header or body line no longer interferes with decoding. The caller owns each field and retains the original input.
- `encoding/asn1` reads and writes signed integers. Length checks accept a four-byte length up to 2,147,483,647 and reject a leading zero or an overflow.
- The in-memory SQL driver accepts commands with integer arguments. `DB.Exec` returns a conversion error before invoking the command callback.
- The `time` package supplies all 15 Go 1.0.1 layout strings. Both `RFC822` and `RFC822Z` separate the hour and minute with a colon.
- `time.Unix` normalizes negative and oversized nanoseconds. Timestamps carry calendar time and retain the monotonic reading used for timers and network deadlines.
- Date and clock methods read UTC and local fields. Windows uses the base offset throughout the year when no daylight transitions are configured.
- `time.Parse` accepts a single fractional digit after whole seconds. `Time.Format` and `Time.String` return owned text. Parse errors currently carry static descriptions.
- `os.IsPermission` recognizes Windows access denial and Unix permission failures. `os.IsExist` and `os.IsNotExist` identify a collision or a missing path.
- `reflect.TypeOf` and `reflect.DeepEqual` support nil and scalar inputs. Calling either operation borrows a named string. Aggregate inputs are rejected before emission.

- Strings support `+`, `+=` and all six comparisons. Concatenation borrows both inputs and returns an owned result.

- Compare returned strings and string views directly with `==` and `!=`. Fresh results are released after comparison.

- `template.New`, `Name`, `Parse` and `Execute` support text and simple pipelines over a string. Execution validates a piped value against the fixed or variadic parameter and reports writer failures. See the [supported actions](language.md#text-templates).

- `text/template` now provides `HTMLEscape` for an `io.Writer` and `HTMLEscapeString` for text. Both encode single and double quotes as numeric references.

- The eleven compound assignment operators evaluate their destination once. For example, `counts[key()] += 2` calls `key` once. Increment and decrement now also accept floating-point values.

- `mime/multipart.NewReader` reads nested byte streams. `NextPart` recognizes a final closing marker without a trailing newline. The current reader buffers the input and returns independent part owners.

- `io.MultiReader` advances past a reader that returns data and EOF together. The last input returns its bytes with EOF. Intermediate bytes are returned with nil. Wrapped errors and invalid counts leave the input available for retry.

- `E209` now identifies a reachable move that left a fixed array element vacant. When both a whole owner and an element are unavailable, the first invalid access in the compiler's instruction order is reported first.

- A nested slice of a borrowed buffer field permits changes to independent fields while protecting the lending field and the whole record until last use.

- A borrowed record now lends a byte or integer buffer field directly through helpers and interface calls. E205 identifies conflicting inputs or the owner that would expire.

- E204 now distinguishes a receiver consumed by explicit cleanup from a value moved elsewhere. A failed cleanup also consumes the receiver.

- [Scoped raw access](language.md#scoped-raw-access) accepts immediate reads and writes of a live integer in an `unsafe` block. E304 identifies missing permission or an unsupported storage type.

- [Checked byte offsets](language.md#raw-byte-offsets) select an integer within a fixed array for immediate access or a direct borrowed C argument.

- [Native layout queries](language.md#native-layout-queries) report byte sizes, alignment and offsets for fixed storage. A C record can contain earlier C records.

- A failed buffer growth now releases the transferred allocation before trapping. [External allocation hooks](runtime.md#external-allocation-hooks) must preserve the original allocation on failure.

## Services, packages and native integration

- A worker that captures a handler's HTTP request fails with `E207`. A short fixed-length reply returns `io.ErrUnexpectedEOF` and no partial result. The [loopback suite](testing.md#http-services) checks cancellation, shutdown and closed handles.
- A cyclic import identifies the closing import and the complete dependency path. The [packaged shop](../examples/shop/quote_test.gown) parses a charge, serves a loopback quote and verifies the result with a pinned dependency.
- The [C++17 caller](../examples/native/caller.cpp) uses C linkage for synchronous callbacks in both directions. C11 and C++17 both exercise the same generated header and LLVM module at O0 and O2.
- Each archive contains [workload measurements](testing.md#stored-samples) for the candidate and the earlier Gown `v0.21.0` baseline on the same host. The evidence report includes the medians.

## JSON and multipart

[The data tests](testing.md#data-boundary-regressions) check JSON rollback and bounded allocations on repeated errors. `multipart.Part.FormName` and `FileName` return owned names. Extended filenames take precedence when valid. These accessors ignore numbered continuations and reject conflicting duplicates.

## Integer conversion

`strconv.FormatInt`, `FormatUint` and `Itoa` produce owned strings. [Integer parsing](testing.md#integer-parsing-and-formatting-in-go1275) now accepts binary and explicit octal prefixes plus digit separators in base zero. Unsigned overflow saturates at the requested width. Use `errors.Is` to detect range, syntax, base and width failures even after wrapping.

## File handling

[The binary copy demonstration](testing.md#file-and-collection-demonstration) checks native path separators, byte-for-byte output, truncation, error paths and final descriptor counts. Its deadline belongs to the application. Regular files have no asynchronous deadline API.

## Stream results

`io.ReadAll(&mut src)` returns owned bytes and preserves the valid prefix on a read error. `io.CopyN`, `io.ReadFull` and `io.ReadAtLeast` now succeed when the final transfer reaches its target even if the same operation returns an error. [Stream tests](testing.md#whole-stream-reads-and-exact-lengths) cover both buffer and general writer paths.

## Moving owner collections

The [relocation tests](testing.md#relocation-and-single-ownership) force growing slices and maps to change their addresses. They compare output and release counts, and check the source notes for a stale view and a repeated move.

## Unicode and text migration

The compiler and library use Unicode 17.0.0 from Go 1.27.5. U+180E now stays in trimmed text. U+1C90 is a letter and U+1885 is a mark. [UTF-8 boundaries](language.md) reject surrogate encodings and scalars above U+10FFFF. Code that consumes arbitrary bytes can keep the original bytes with `ReadBytes`. `ReadString` reports malformed input and NUL. For an invalid scalar `utf8.ValidRune` returns false, `RuneLen` returns -1 and `EncodeRune` writes U+FFFD.

## Scheduler checks

[Loopback coverage](testing.md#socket-progress-and-task-shutdown) now checks that channel work can finish while a pooled TCP read waits. It counts stack releases for a byte, EOF and cancellation on one and three workers.

## Nested groups

[WaitGroup.Go inside a worker](../tests/pass/joined-capture.gown) now traces variables used only by a nested group. It transfers each owner through the enclosing launches. Borrow errors include the first launch and nested use.

## Select evaluation and cancellation

The [selection regression](../tests/pass/select-evaluation.gown) checks expression order, disabled sends and release of every losing temporary. Pool checks cover repeated cancellation and simultaneous wakeup of registered waiters.

## Channel buffer handoff

The compiler points to the original borrower when a sender tries to transfer `*data` from a borrowed buffer. [Capacity one](../tests/pass/channel-buffered.gown) permits an earlier send while preserving the same ownership rules as an unbuffered handoff.

## Bound methods and projections

[Bind a method](../tests/pass/method-value.gown) to a local receiver and use a borrowed method as a synchronous Gown callback. The checker tracks writes and moves through the final use. An interface projection preserves the receiver permissions of every selected method.

## Method type arguments

A method on a concrete record may now declare a scalar type parameter. The [example](../tests/pass/generic-method.gown) uses inferred and explicit arguments, forwarding and a callback. The permission on the receiver is checked in both forms.

## Embedded field initializers

`Envelope{Bytes: data}` can initialize an embedded `Payload` with a `Bytes` field. Each expression runs once in source order. The [nested example](../tests/pass/promoted.gown) combines a buffer move and scalar fields. Duplicate, overlapping, ambiguous and private keys fail at compile time.

## Decimal literals and line endings

Use underscores between decimal digits. A newline after a declaration keyword or `&mut` can continue the same [statement](../tests/pass/go-tokens.gown). A misplaced separator or a line break after a function signature reports its original position.

## Retained behavior

Gown adapts Go implementations and syntax to explicit ownership, checked borrowing and native code generation. The compiler rejects conflicting loans, invalid moves and other proven errors before writing an executable. Native applications use deterministic cleanup without a garbage collector.

The 1.0.0 baseline includes channel-based workers, cancellation, select, wait groups, generic functions and records, borrowed interfaces, local modules, file conversion, typed JSON errors, loopback TCP and HTTP, and a synchronous C boundary. The CLI includes formatting, package tests, public documentation, JSON diagnostics, C headers and native builds.

## Supported installations

Use the Windows x86-64, Linux x86-64 or macOS arm64 archive matching the installation guide. Compare its digest with the published value before extraction. Keep the previous installation in a separate directory for rollback. Native builds need Clang and its platform linker. The installed compiler has no Python, Go or Rust prerequisite.

## Known limitations

- The type checker accepts the documented subset. Borrowed views have a single identifiable origin. Generic domains and interface receivers have explicit restrictions. Some failures require runtime checks when values depend on input.
- Networking targets loopback. HTTP implements bounded HTTP/1.1 GET requests. TLS, Internet deployment and database drivers remain outside the release.
- The C boundary requires matching declarations and trusted foreign code. Rebuild an application when upgrading. Debug line tables cover the entry package. Raw access requires a checked immediate dereference in `unsafe`. Stored raw pointers, embedded targets, inline assembly and direct C++ ABI calls remain excluded.
- Packages come from the bundled set and local sources. The toolchain does not fetch dependencies. Existing Go programs may require changes to ownership, syntax and APIs.
- The archives are unsigned. Verify the published checksums and source revision. These files cover the named desktop configurations only.
