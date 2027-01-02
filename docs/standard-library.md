# Standard library port

Gown follows the [Go source layout](https://github.com/golang/go/tree/go1.27.5/src). The compiler and library share one repository, one source revision and one distribution. [Go calls this module std](https://github.com/golang/go/blob/go1.27.5/src/go.mod). Gown uses [src/gown.mod](../src/gown.mod) and the same short import paths. Use `import "sort"` or `import "unicode/utf16"` without a module prefix. The library ships with the toolchain. Users need neither a second repository nor Go.

## Active goal and reports

Port the standard library from the pinned Go toolchain into Gown using the [implementation order](#implementation-order). Follow the [graphical hourly report](roadmap.md#standard-library-follow-up) throughout the port and record each report in the [English log](go-release-progress.md#standard-library-hourly-log). Keep the [sample projects](example-projects.md) queued until the library, command behavior and installation checks are complete.

The 14 steps group work of different sizes. Show the step number on its own line. Label its percentage as an estimate **within that step only**. Report each import count over the 180 public paths separately. A path can be available while methods or behavior remain open. Leave overall API completion unquantified until the audit supplies a denominator and evidence for the covered APIs.

## Package order and measurements

Use the [work order](stdlib-order.json) for the current package's one-based position. It assigns each public path once to the [implementation steps](#implementation-order) after the two setup steps. The order follows the initial implementation passes and then the remaining work. Reopening a package keeps its position. Earlier imports can still need API work. Keep this position separate from the number of paths returned by `gown list std`.

Run the [progress check](../scripts/stdlib_progress.py) with the development compiler. It checks the active package's probe, reads its [Go declarations](../upstream/go1.27.5/api/) and reports each group and the outstanding names. A direct reference or documented Gown adaptation counts once. The probe uses a single import, explicit receivers with declared types and comments for renamed adapters. For example, FormatDuration supplies Duration.String. The denominator counts exported functions and declared methods, constants and variables, types and public fields on the pinned targets. A type can have missing methods. This percentage measures API availability. Each behavior and each host still needs its own tests. Omit the percentage if a probe or declaration count is unavailable. For a package with no exported names such as [time/tzdata](../upstream/go1.27.5/api/time/tzdata.json), report the observed [import behavior](#reproduce-the-embedded-zone-comparison) and leave the name percentage undefined.

```sh
python3 -B scripts/stdlib_progress.py --compiler "$GOWN" --json
```

Regenerate the Go inventories for time, time/tzdata, sync, context, sync/atomic and testing with the [comparison setup](#reproduce-the-division-comparison) and the [export reader](../scripts/stdlib_api.go). Check the pinned compiler version and compare all three target results before changing the tracked file. A host-specific API needs a target-specific count.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/api
mkdir -p "$base"
go build -o "$base/names" scripts/stdlib_api.go
for host in darwin-arm64 linux-amd64 windows-amd64
do
    for package in time time/tzdata sync context sync/atomic testing
    do
        "$base/names" "$package" "${host%-*}" "${host#*-}" > "$base/$host.json"
        cmp "upstream/go1.27.5/api/$package.json" "$base/$host.json"
    done
done
```

## What ships

Run `gown list std` with the compiler built from this branch. Each line names an import available in ordinary programs. The [registry](../compiler/gownc/src/stdlib.rs) is also the authority for reserved names. The [testing package](../src/testing/) is shared by ordinary builds and the test driver. Private fragments and test files stay outside the public list. The original go1.27.5 download and Homebrew revisions 1 and 2 predate the list command.

The compiler embeds reviewed source from `src/<import-path>` at build time. Pure Gown packages use the same dependency traversal, type checker and borrow checker as local modules. Diamond imports share a checked body. Compiler-assisted packages use the [package tables](../compiler/gownc/src/sema/packages.rs) for built-ins, host interfaces and specialized lowering. Both loading paths preserve the [original file and line for errors](architecture.md) in library source, including nested imports. A local mapping cannot override a registered standard package. A program only loads packages it imports, including transitive dependencies. No network lookup runs during a build. The distribution includes the same sources for inspection and retains `library/gown.version` as the release stamp for existing installers.

## Source and scope

The [official stable feed](https://go.dev/dl/?mode=json) and the upstream tag identified [go1.27.5 at f5502b7](https://github.com/golang/go/tree/f5502b774a978526436e7e00b1ddcdd37467d183) on 2027-01-01. The [inventory](../upstream/go1.27.5/stdlib.json) records 180 public paths, tree IDs, direct public imports across all three targets, and Go's module and checksum file identities. Internal, vendor and builtin paths are excluded. The source revision also pins private dependencies. Upstream Go modules do not become user dependencies merely because Go uses them.

Before this port, Gown could import 36 of those paths. Homebrew revision 2 passed 31 native examples using those 36 imports. A separate probe recognized 247 of 1,833 portable package-level function names. Name recognition checks lookup and argument checking only. It excludes methods, constants, types and platform-specific declarations. The 32 completed compiler work items do not certify full library coverage.

## Current ports

The [Homebrew revision 3 installation](install.md#homebrew-on-apple-silicon) lists 45 ordinary imports at `44d0b33`. The development compiler lists 84 ordinary import paths out of 180 in the inventory. This counts imports only. The [example](../examples/stdlib.gown) and its [Go reference](../tests/stdlib/oracle.go) cover the first eight additions. Both produced the same 25 output lines on Apple silicon. Use the same Go tag as the [inventory](../upstream/go1.27.5/stdlib.json) to reproduce the reference. A passed example establishes only the behavior it exercises.

| Package | Source and supported scope | Gown ownership and remaining differences |
|---|---|---|
| [testing](../src/testing/) | [Test discovery, first failure and error location](language.md#formatting-and-testing), [test flags and coverage defaults](language.md#detecting-a-test-run), [borrowed TB helpers](language.md#sharing-test-helpers), [Attr](language.md#adding-test-attributes), [Helper](language.md#marking-a-test-helper), [FailNow, Fatal, Skip, SkipNow and Skipped](language.md#stopping-a-test), [formatted messages](language.md#formatting-test-messages), [Cleanup](language.md#registering-test-cleanup), [Context](language.md#using-a-test-context) | The [probe](../tests/stdlib/api/testing.gown) covers 24 callables, three types and five fields. The driver sets flags and the selected test name before execution. Log, Error, Skip and Fatal each accept one string. Formatted methods accept integers. Stopping helpers have no results. Cleanup owns its captured values. Context requires an exclusive borrow. Coverage collection, the complete TB interface, subtests, benchmarks and fuzzing remain open. |
| [sync/atomic](../compiler/gownc/src/llvm/atomic.rs) | [Bool, Int32, Int64, Uint32, Uint64, Uintptr and integer functions](language.md#sharing-atomic-counters), [Value](language.md#publishing-an-integer-value), [Pointer and pointer functions](language.md#sharing-an-atomic-pointer) | The [probe](../tests/stdlib/api/sync/atomic.gown) covers all 86 callables and eight types. Worker captures retain one shared cell. Uintptr uses uint64 on desktop hosts. Value stores an integer and reports presence explicitly. Pointer operations retain Int64 handles and reject raw addresses. |
| [context](../compiler/gownc/src/llvm/context.ll) | [Background, CancelFunc, WithCancel, WithTimeout, Done and Err](language.md#cancellation-and-deadlines), [TODO, WithValue, Value and WithoutCancel](language.md#keeping-values-across-cancellation), [WithDeadline and Deadline](language.md#reading-a-context-deadline), [Cause, WithCancelCause, WithDeadlineCause and WithTimeoutCause](language.md#finding-the-cancellation-cause), [AfterFunc](language.md#running-a-callback-on-cancellation) | Context handles retain their parents. Value takes an integer key and returns an integer and a presence flag. WithoutCancel preserves values while suppressing inherited cancellation. Deadline retains the original time after cancellation. Cause preserves the first error while Err reports standard status. AfterFunc registers a one-shot worker and returns a boolean stop function. The [context probe](../tests/stdlib/api/context.gown) covers all 21 names. |
| [sync](../compiler/gownc/src/llvm/group.ll) | [WaitGroup.Go and Wait](language.md#waiting-for-workers), [Add and Done](language.md#counting-work-with-add-and-done), [Mutex, RWMutex and Locker](language.md#locking-shared-work), [Once.Do](language.md#initializing-exactly-once), [OnceFunc, OnceValue and OnceValues](language.md#calling-a-function-with-a-cached-result), [NewCond, Cond.L, Wait, Signal and Broadcast](language.md#waiting-on-a-condition), [Map](language.md#sharing-an-integer-map), [Pool](language.md#reusing-byte-buffers) | Capturing a group retains its state without copying the group. Done releases only work registered through Add. Lock helpers use mutable borrows. The reader adapter and worker captures retain shared lock state. Once waits for the initializer and deferred work to finish. Stored functions capture by value and cache only copyable results. Conditions retain a concrete lock and expose L as a read-only handle. Map uses integer keys and values and visits a snapshot outside the lock. Pool caches up to 64 owned byte buffers with an optional static factory. The [sync probe](../tests/stdlib/api/sync.gown) covers all 46 names. The typed APIs have narrower inputs than Go's dynamic Map and Pool. |
| [time/tzdata](../src/time/tzdata/) | [Embedded IANA database](language.md#embedding-time-zone-data) | A blank import keeps one copy of the tagged archive at link time. The package exports no names. No platform database search or Go build tag is needed. |
| [time](../src/time/time.gown) | [Unix, UnixMilli, UnixMicro, Compare, Sub, Since, Until, ISOWeek, YearDay, Truncate, Round and four additional layouts](language.md#clock-units-and-rounding), [ParseDuration and FormatDuration](language.md#reading-and-writing-durations), [Parse, Format and AppendFormat](language.md#calendar-layouts-and-appended-text), [Date, AddDate, In, Location, UTC, Local and FixedZone](language.md#calendar-dates-and-time-zones), [ParseInLocation](language.md#parsing-in-a-location), [binary, Gob, text and JSON methods](language.md#encoding-timestamps), [Sleep, After and Tick](language.md#sleeping-and-receiving-ticks), [NewTimer, NewTicker, C, Stop and Reset](language.md#stopping-and-resetting-timers), [duration arithmetic, month and weekday names and GoString](language.md#duration-arithmetic-and-calendar-names), [ParseError and detailed parsing](language.md#inspecting-timestamp-parse-errors), [IsDST](language.md#checking-daylight-saving-time), [LoadLocation](language.md#loading-a-named-time-zone), [ZoneBounds](language.md#reading-time-zone-boundaries), [LoadLocationFromTZData](language.md#loading-caller-supplied-time-zone-data), [AfterFunc](language.md#running-a-function-after-a-delay) | The std profile supplies clock readings. Conversions use signed nanoseconds, calendar fields use the selected location and elapsed durations saturate. Duration, Month and Weekday use package functions in place of methods on integer aliases. FixedZone returns a location and an error for names longer than seven bytes. LoadLocation reads the pinned IANA archive. Caller-supplied TZif files use immutable storage shared until task shutdown. Abbreviations fit seven printable ASCII bytes. AfterFunc captures reusable values and shared handles by value. A time.Time field in a user record currently produces E102. |
| [log](../src/log/log.gown) | [New, Print, Println, Printf, Output, Prefix, SetPrefix, Flags and SetFlags](language.md#logging-to-a-writer) | One exclusive writer and an owned prefix in std. Timestamp and prefix options use the time package. [Default logging](language.md#default-logging) uses stderr and a literal prefix. Source file lookup, redirection and termination helpers remain open. |
| [flag](../src/flag/flag.gown) | [FlagSet initialization and numeric declarations](language.md#numeric-flags-and-initialization), Bool, String, Lookup, Set, Parse and argument accessors | Owned descriptors, ContinueOnError, int64 and desktop uint64 in alloc and std. [Float64](../src/flag/float.gown) requires std. Global arguments, callbacks, usage generation and automatic exit remain open. |
| [fmt](../src/fmt/format.gown) | [Sprint, Append, Fprint and Print families](language.md#choosing-an-output-destination), each with newline and integer format variants. Errorf retains one prefix. | Plain and newline calls can mix int, string and bool. Writers are exclusive. Standard output requires std. More argument types, formatted text and scanning remain open. |
| [strconv](../src/strconv/quote.gown), [unicode/utf8](../src/unicode/utf8/utf8.gown) | [AppendInt, AppendUint, AppendFloat, AppendRune and all 18 exported quote.go functions](language.md#appending-numbers-and-quoting-text) | Buffer destinations move. All text results own valid UTF-8 without NUL. The decimal formatter supports e, f and g within documented precision limits. |
| [errors](language.md#inspecting-error-causes) | [Go wrap.go](https://github.com/golang/go/blob/go1.27.5/src/errors/wrap.go). New, Is, As, Unwrap and AsType. [Typed inspection cases](../tests/pass/go-error-inspection.gown) | Copyable status with a single static prefix. Five concrete decoder types and the error target. A failed AsType produces a fresh zero value. Joined errors and user-defined matching remain open. |
| [iter](../src/iter/iter.gown) | [Pull and Pull2](language.md#pulling-values-from-slices) for Values, All, Backward, [Chunk, maps, strings and bytes](language.md#pulling-entries-and-owned-pieces) | A local cursor borrows the source. Each successful step owns its output. Stored or custom yield functions and cross-task calls remain outside this subset. |
| [unicode special casing](../src/unicode/casetables.gown) | TurkishCase and AzeriCase methods, plus ToUpperSpecial, ToLowerSpecial and ToTitleSpecial in strings and bytes | Direct predefined tables only. Scalar methods are allocation-free. Both sequence versions return owners. User-defined case tables remain open. |
| [cmp](../src/cmp/cmp.gown) | Compare and Less for int and uint32. [Or](../src/cmp/or.gown) also accepts bool and string, plus an expanded integer or text slice. | Or evaluates all arguments once and moves owning inputs. Other comparable types and first-class generic values remain open. |
| [strings.Builder](../src/strings/builder.gown) and [Replacer](../src/strings/replacer.gown) | [Builder writes, Len, Cap, Grow, Reset, String and NewReplacer with Replace and WriteString](language.md#string-builders-and-replacers) | Builders move and return independent text. Replacers consume pairs, prioritize argument order and scan empty keys at UTF-8 boundaries. The Go trie and byte fast paths remain open. |
| [strings](../src/strings/cut.gown) and [bytes](../src/bytes/cut.gown) cuts | [Cut and CutLast, prefix and suffix operations, ReplaceAll, ContainsFunc and ToValidUTF8](language.md#cutting-strings-and-bytes). Bytes also supports ContainsAny and ContainsRune. | Results own their storage. Bytes can contain malformed UTF-8. Text always passes validation. |
| [strings](../src/strings/iter.gown) and [bytes](../src/bytes/iter.gown) sequences | Lines, SplitSeq, SplitAfterSeq, FieldsSeq and FieldsFuncSeq | Immediate range loops borrow each piece. Collect and AppendSeq retain independent pieces. Sorted also accepts string pieces. Stored function iterators remain open. |
| [maps](../compiler/gownc/src/sema/maps.rs) | Maps by integer or string key with integer values. Clone, Copy, Equal, EqualFunc, DeleteFunc, Insert and Collect. All, Keys and Values use the [range implementation](../compiler/gownc/src/sema/range.rs) for all supported map types | Insert and Collect take an immediate All sequence. Filtering lends text keys. Copy and Clone own dynamic keys independently. Arbitrary stored sequences remain open. |
| [slices](../src/slices/edit.gown) | Go slices.go. Insert, Replace, Delete, DeleteFunc, Compact, CompactFunc, Grow, Clip, Concat and Repeat for integer slices | Editing returns the moved owner. Concat accepts any number of owned integer slices. Repeat borrows. Growth beyond capacity reserves the requested space exactly. All, Backward and Values work as direct range sources. Chunk lends clipped integer and byte slices. [Collection and sorting](language.md#collecting-and-sorting-a-sequence) accept single-value projections. Natural sorting supports integers, strings and bytes. Comparators accept integers. Generic edits and stored iterators remain open. |
| [sort](../src/sort/sort.gown) | Go sort.go, search.go and [zsortinterface.go adaptations](../src/sort/interface.gown). Ints and Strings, sorted tests and searches, Search, Find, Interface, Sort, Stable and IsSorted | Comparisons share storage. Swap takes an exclusive receiver. String swaps move each descriptor. Float slices, reflection and Reverse remain open. |
| [container/heap](../src/container/heap/heap.gown) | Go heap.go. Interface, Init, Push, Pop, Remove and Fix | Use an exclusive interface with integer items or indices. Accessing the owner during a loan fails. Arbitrary item types remain open. |
| [container/list](../src/container/list/list.gown) | Go list.go. New, Init, Len, Front, Back, Next, Prev, insertions, removals, moves and copying another list | The owner holds integer elements. Handle methods take the list to check identity and generation. Value and Remove return an integer and a success flag. Self-copy fails with E201. |
| [container/ring](../src/container/ring/ring.gown) | Go ring.go. New, Len, Next, Prev, Move, Link, Unlink and Do | One owner has an integer Value and a movable cursor. Linking consumes a separate ring. Unlink returns an independent owner. Copying a cycle during linking or unlinking is linear. |
| [unicode/utf16](../src/unicode/utf16/utf16.gown) | Go utf16.go. All seven functions, including malformed input replacement | Code units and runes use int. Encode and Decode borrow their inputs. AppendRune consumes its destination. Surrogate pairs and U+FFFD follow Go. |
| [math/bits](../src/math/bits/bits.gown) | All 49 exported function names in Go bits.go. Counts, reversals, rotations, addition, subtraction, multiplication, division and remainders. [Adapted division cases](../tests/pass/go-bits-div.gown) | Desktop words use uint64. Known zero divisors and quotient overflow fail with E107 and E106 respectively. Dynamic errors trap. Remainder operations allow an overflowing quotient. No recoverable panics. |
| [math](../src/math/math.gown) | Go scalar constants, IEEE conversions, classification, signs, extrema, rounding, Frexp, Ldexp, Modf and Nextafter | The typed internal ABI carries the same bits in both directions without pointer conversions. Transcendental functions remain open. |
| [encoding](../src/encoding/encoding.gown) | Go encoding.go. All six binary and text marshaler, unmarshaler and appender interfaces | Borrow the input, move an append destination, require an exclusive receiver for a restore. [Native tests](../tests/pass/go-encoding.gown) cover both representations. |
| [hash](../src/hash/hash.gown) | Go hash.go. Hash, Hash32, Hash64 and XOF method sets | Pass a borrowed concrete owner. Write, Read and Reset need exclusive access. Sum moves the destination. Cloner remains open. XOF is an interface only. |
| [hash/adler32](../src/hash/adler32/adler32.gown) | Go adler32.go. Size, New, Checksum and incremental Hash32 operations, including the 5,552-byte reduction interval | Shares bytes. Each digest retains only the two sums. Reset restores the initial value 1. |
| [hash/crc32](../src/hash/crc32/crc32.gown), [hash/crc64](../src/hash/crc64/crc64.gown) | Go reflected polynomial steps, Size, polynomial constants, MakeTable, Checksum, Update, New, and CRC-32 NewIEEE and ChecksumIEEE | A digest copies the polynomial and implements Hash32 or Hash64. Each lookup computes the required table entry. Hardware dispatch and shared global tables remain open. |
| [hash/fnv](../src/hash/fnv/fnv.gown) | Go fnv.go. FNV-1 and FNV-1a in 32, 64 and 128 bits, all six constructors and streaming sums | The 128-bit state uses two unsigned fields and math/bits.Mul64. These are non-cryptographic checksums. |
| [hash/maphash](../src/hash/maphash/maphash.gown) | Go maphash.go and [runtime_hash64.go](../src/hash/maphash/hash64.gown). MakeSeed, Bytes, String, Hash writes, Seed, SetSeed, Reset, Sum, Sum64, Size, BlockSize and Clone | Use the std profile. Hash exclusively borrows mutable state to initialize a seed. Clone returns an independent concrete owner. Generic comparable keys and Hasher, and integration with shared hash.Hash64 sums, remain open. |
| [io, bufio, io/fs and os errors](language.md#recognizing-stream-and-file-errors) | ErrNoProgress, nine bufio errors and five shared file errors | Immutable causes, also through errors.Is. Error values for custom split functions are available ahead of the callback protocol. |
| [bufio](../src/bufio/split.gown) | [ScanBytes, ScanRunes, ScanLines and ScanWords](language.md#splitting-buffered-input), [Scanner.Split and MaxScanTokenSize](language.md#choosing-a-scanner-split-function) | Direct calls return owned bytes. Scanner.Bytes lends a token. [Scanner.Buffer](language.md#setting-the-scanner-buffer) consumes storage before the first scan. Arbitrary split callbacks remain open. |
| [bufio.Reader](../src/bufio/reader.gown) | [NewReader, NewReaderSize, Size, Buffered, Read, ReadByte, UnreadByte, ReadRune, UnreadRune and Discard](language.md#buffering-input), [Peek, ReadSlice and ReadLine](language.md#borrowing-buffered-input), [ReadBytes, ReadString and WriteTo](language.md#keeping-and-transferring-buffered-input) | Each wrapper owns its read window. Borrowed views block invalidating reads. Owned bytes and text can outlive the reader. Reset and the destination ReaderFrom optimization remain open. |
| [bufio.Writer](../src/bufio/writer.gown) | [NewWriter, NewWriterSize, Size, Available, Buffered, Write, WriteString, WriteByte, WriteRune, ReadFrom and Flush](language.md#buffering-output) | Each wrapper owns its buffer. The sink exposes Write. Optional sink delegation, Reset and AvailableBuffer remain open. |
| [path and path/filepath](../src/path/match.gown) | [Match and ErrBadPattern](language.md#files-readers-and-deferred-cleanup) | Borrowed UTF-8 input. Slash paths validate every portion after a mismatch. Host paths finish checking the current portion. [Comparison cases](#reproduce-the-pattern-comparisons) cover both. |
| [path/filepath](../src/path/filepath/local.gown) | [IsLocal and Localize](language.md#checking-local-paths) | Check borrowed names in alloc or std. Localize returns an owned host path. Symlink resolution and filesystem traversal are separate operations. |
| [io](../src/io/copy.gown) | [ReadSeekCloser, ByteWriter, StringWriter and direct text writes](language.md#stream-writers-and-closable-readers) | The table contains the 22 public interfaces from io.go. An io.Writer projection exposes only Write. [NopCloser](language.md#readers-with-a-no-op-close) preserves a visible WriterTo. [OffsetWriter](language.md#writing-at-an-offset) borrows a WriterAt and exposes Write, WriteAt and Seek. [Discard](language.md#discarding-output) is a stateless writer. Pipe remains open. |
| [embed](../src/embed/embed.gown) | [Package-level string, byte and FS bindings and FS.ReadFile](language.md#embedding-package-files) | Files, recursive directories, wildcards and `all:` in alloc or std. Static storage is shared. ReadFile returns an owner. [ReadDir](language.md#reading-embedded-directories) returns owned entries. [Direct metadata lookup](language.md#querying-file-metadata) uses the immutable tables. [Open](language.md#opening-embedded-files) returns an owned snapshot with a cursor. |
| [os](../src/os/env.gown) | [LookupEnv, Getenv, ExpandEnv, TempDir, user directories and path separators](language.md#environment-and-user-directories) | [Expand](language.md#expanding-text-with-a-callback) borrows a shell name, accepts an owned replacement and returns owned text in std. Environment mutation and Windows GetTempPath2W selection remain open. |
| [io/fs](../src/io/fs/fs.gown) | [ValidPath, FileMode, mode bits, IsDir, IsRegular, Perm, Type and String](language.md#file-system-paths-and-modes) | Borrow a UTF-8 path and wrap a 32-bit word in alloc or std. [FileInfo and DirEntry](language.md#reading-embedded-directories) support owned metadata, FileInfoToDirEntry and FormatDirEntry. [File, ReadDirFile, ReadFileFS, ReadDirFS, ReadFile and ReadDir](language.md#opening-embedded-files) cover borrowed dispatch. [Stat, Lstat and ReadLink](language.md#querying-file-metadata) require StatFS or ReadLinkFS. [Glob](language.md#matching-directory-entries) borrows ReadDirFS and returns owned paths. Literal lookups need a readable parent. [WalkDir](language.md#walking-a-directory-tree) lends paths and entries to a synchronous WalkDirFunc. SkipDir and SkipAll control descent and termination. Custom GlobFS dispatch and general Open fallback remain open. |
| [io/ioutil](../src/io/ioutil/ioutil.gown) | Go ioutil.go. ReadAll, ReadFile, WriteFile, [Discard](language.md#discarding-output) and [NopCloser](language.md#readers-with-a-no-op-close) | Reuse io and os. The reader is exclusive and file inputs are shared. ReadDir and temporary-file helpers remain open. |
| [encoding/ascii85](../src/encoding/ascii85/stream.gown) | Go ascii85.go. NewEncoder and NewDecoder use the existing Encode, Decode and MaxEncodedLen operations. | The writer buffers up to three bytes and flushes on Close. Adapters borrow endpoints exclusively. A short write without an error returns io.ErrShortWrite. The decoder limits consecutive empty reads to 100. |
| [encoding/base32](../src/encoding/base32/base32.gown) | Go base32.go and [adapted test vectors](../tests/pass/go-base32.gown). StdEncoding and HexEncoding support EncodedLen, DecodedLen, Encode, Decode, EncodeToString, DecodeString, AppendEncode and AppendDecode. | Source buffers are shared, destinations are exclusive and append consumes its destination. CorruptInputError preserves the offset after CR/LF removal. [NewEncoder and NewDecoder](../src/encoding/base32/stream.gown) exclusively borrow endpoints. Custom alphabets and configurable padding remain open. |
| [encoding/base64](../src/encoding/base64/base64.gown) | Go base64.go. Both padded and raw forms of StdEncoding and URLEncoding with the same eight methods as Base32. | Preserve valid output before bad padding or trailing data. Offsets count the original bytes. [NewEncoder and NewDecoder](../src/encoding/base64/stream.gown) cover all four encodings. Custom alphabets, configurable padding and strict mode remain open. |
| [encoding/binary](../src/encoding/binary/varint.gown) | Go varint.go. Signed and unsigned varint readers, writers, appenders and slice decoders. Three maximum length constants. Fixed-width operations support both endian orders. | Read calls borrow io.ByteReader exclusively and stop after ten bytes. Put needs an initialized writable region. Append consumes the prefix. Reflection-based struct serialization remains open. |
| [image](../src/image/image.gown) | [Point, Rectangle, Image, RGBA64Image and nine owned pixel formats](language.md#images-pixels-and-rectangles), [Uniform, Paletted and PalettedImage](language.md#drawing-masks-and-indexed-pixels), [YCbCr and NYCbCrA](language.md#ycbcr-and-alpha-planes) | Concrete pixels and a shared premultiplied read interface. No shared mutable subimages or dynamic format registry yet. |
| [image/gif](../src/image/gif/reader.gown) | [DecodeConfig and Decode](language.md#reading-a-gif), [GIF and DecodeAll](language.md#reading-all-gif-frames), [Encode, EncodePaletted, EncodeAll and Options](language.md#writing-gif-files) | Global palette and first frame with LZW, local colors, transparency and interlacing. Sequence metadata and owned frames. Custom quantizers and drawers remain open. |
| [image/jpeg](../src/image/jpeg/reader.gown) | [DecodeConfig](language.md#reading-a-jpeg-header), [Decode](language.md#decoding-jpeg-pixels) and [Encode, EncodeGray, EncodeYCbCr, DefaultQuality and Options](language.md#writing-jpeg-files) | Configuration and opaque RGBA64 pixels, including progressive scans, restart markers and Adobe four-channel images. Sequential baseline writing with explicit gray and planar inputs. Format and feature failures use Gown errors. |
| [image/png](../src/image/png/reader.gown) | [DecodeConfig and image.Config](language.md#reading-a-png-header), [Decode](language.md#decoding-png-pixels), [Encoder and writing functions](language.md#writing-png-files) | Owned palette and bounded conversion to straight 16-bit pixels. Use specialized functions for straight and indexed output. Automatic concrete format selection and EncoderBufferPool remain open. |
| [image/draw](../src/image/draw/draw.gown) | [Draw, DrawMask, DrawWithin, Src, Over, Op, Drawer, Image, RGBA64Image and FloydSteinberg](language.md#drawing-masks-and-indexed-pixels) | Checked RGBA64 compositing, clipped moves and error diffusion. Quantizer, overlapping masks and specialized straight-channel copies remain open. |
| [image/color](../src/image/color/color.gown) | [Color, eleven value types and models, four color constructors, four channel conversions and Palette](language.md#converting-colors-and-choosing-a-palette) | Borrowed RGBA protocol and owned four-channel tables. Dynamic Model and concrete-type shortcuts remain open. |
| [image/color/palette](../src/image/color/palette/palette.gown) | [Plan9 and WebSafe](language.md#converting-colors-and-choosing-a-palette) | Each call constructs an independent table in Go palette order. |
| [archive/zip](../src/archive/zip/struct.gown) | [NewReader, OpenReader, Reader, ReadCloser, File, FileHeader, Member, DataOffset, Open, OpenRaw, Read, Close, Store, Deflate and three errors](language.md#reading-zip-and-zip64-archives). [NewWriter, Writer, Create, CreateHeader, SetOffset, SetComment, Write, Flush and Close](language.md#writing-zip-and-zip64-archives) | Entries borrow the writer exclusively. The directory owns compressed bytes. Each member opens an independent cursor. ZIP64 single-disk input, UTF-8 names and signed or unsigned descriptors. No encrypted files, multi-volume sets or extraction. |
| [archive/tar](../src/archive/tar/common.gown) | [Header, type and format constants, NewReader, Next, Read, NewWriter, WriteHeader, Write, Flush, Close and four sentinel errors](language.md#reading-and-writing-ustar-archives) | Streaming ASCII USTAR with owned metadata and a borrowed endpoint. ModTime uses whole Unix seconds. No extraction, GNU, PAX or sparse entries. |
| [compress/zlib](../src/compress/zlib/reader.gown) | [NewReader, NewReaderDict, NewWriter, NewWriterLevel, NewWriterLevelDict, Writer, Read, Write, Flush and Close](language.md#reading-and-writing-zlib-streams). Five level constants, ErrHeader, ErrDictionary and ErrChecksum | Borrow one endpoint exclusively. Copy preset history, validate dictionary identity and verify the Adler-32 trailer at EOF. Reset remains open. |
| [compress/bzip2](../src/compress/bzip2/bzip2.gown) | [NewReader, Read and StructuralError](language.md#reading-bzip2-streams) | Exclusive source loan, bounded block workspace, concatenated files, structural causes and both checksums. Decompression only. |
| [compress/flate](../src/compress/flate/inflate.gown) | [NewReader, NewReaderDict, Read, Close and CorruptInputError](language.md#reading-raw-deflate-streams), [NewWriter, NewWriterDict, Writer, Write, Flush, Close and the five level constants](language.md#writing-raw-deflate-streams) | Stored, fixed and dynamic DEFLATE blocks. Copy dictionary history and borrow the endpoint exclusively. Both alloc and std support reading and writing. Reset remains open. |
| [compress/gzip](../src/compress/gzip/gunzip.gown) | [NewReader, Reader, Multistream, Read, NewWriter, NewWriterLevel, Writer, Write, Flush and Close](language.md#reading-and-writing-gzip-streams). Five level constants, ErrHeader and ErrChecksum | Exclusive endpoint loans, optional header checks, CRC-32 and length checks, default output headers. Header fields and Reset remain open. |
| [compress/lzw](../src/compress/lzw/lzw.gown) | [LSB, MSB, NewWriter, NewReader, Write, Read and Close](language.md#compressing-data-with-lzw) | Exclusive endpoint loans, fixed dictionary sizes and streaming for GIF and PDF conventions in alloc and std. The order is an integer. Start another handle to change streams. Reset remains open. |
| [encoding/gob](../src/encoding/gob/encode.gown) | [NewEncoder, NewDecoder, Encode and Decode](language.md#encoding-basic-values-with-gob) on bool, signed and unsigned integers, floats, strings and byte slices | Checked endpoint loans and atomic destination replacement in alloc and std. The [decoder](../src/encoding/gob/decode.gown) rejects invalid Gown text. Composite wire types, interfaces, registration and custom codecs remain open. |
| [encoding/json/v2](../src/encoding/json/v2/arshal.gown) | [Marshal, MarshalWrite, Unmarshal and UnmarshalRead](language.md#encoding-json-with-encodingjsonv2) | Strict names and UTF-8, Base64 bytes and minimal text escaping. Checked shape adapters in alloc and std. Default binding is json. Options, token streams, float targets, merge semantics and custom codecs remain open. |
| [encoding/json/jsontext](../src/encoding/json/jsontext/quote.gown) | [AppendQuote and AppendUnquote](language.md#quoting-and-unquoting-json-strings) and their string forms | Destination moves, input borrows and the result owns its bytes. UTF-8 and UTF-16 decoding with recoverable errors. [Value and AppendFormat](language.md#owning-and-formatting-json-values) support strict validation and raw formatting. [AppendFloat and Canonicalize](language.md#canonical-json-and-floating-point-numbers) require std. Kind uses integer constants. Options, tokens, streaming and typed syntax errors remain open. |
| [text/template/parse](../src/text/template/parse/node.gown) | [Tree, ListNode, Node and Term, Parse, New, IsEmptyTree and modes](language.md#parsing-text-templates) | One root with owned text, comments and flat pipelines. Delims, whitespace trimming and literal parsing also apply to text/template. Function maps, control blocks, nested pipelines and definitions remain open. |
| [text/scanner](../src/text/scanner/scanner.gown) | [Scanner, Position, TokenString, token and mode constants](language.md#reading-source-tokens-with-textscanner) | Init takes a finite io.Reader snapshot. Use ScanWith for an identifier predicate and TokenBytes for unmodified bytes. Lazy reads, stored callbacks and implicit standard error output remain open. |
| [text/tabwriter](../src/text/tabwriter/tabwriter.gown) | [NewWriter, Write, Flush, Escape and six formatting flags](language.md#aligning-text-columns-with-tabs) | Exclusive output loan, owned pending data, no recursive column traversal. Use a new writer to change the destination. The Go method Init remains open. |
| [text/template](../src/text/template/funcs.gown), [html/template](../src/html/template/escape.gown) | [HTMLEscape, HTMLEscapeString, HTMLEscaper, JSEscape, JSEscapeString, JSEscaper and URLQueryEscaper](language.md#template-escaping-functions). The text interpreter also supports the `js` action. | Explicit escaping with borrowed inputs or owned string arguments, in alloc and std. HTML context analysis and arbitrary argument types remain open. |
| [regexp](../src/regexp/regexp.gown), [regexp/syntax](../src/regexp/syntax/prog.gown) | [QuoteMeta, IsWordChar, EmptyOpContext, Inst and its three matching methods](language.md#quoting-regular-expressions-and-matching-instructions), instruction codes, flags and empty assertions | Owned quotes, borrowed instructions, integer runes and flags. Uses strings and unicode in alloc or std. [Compile, Match, MatchString, String and NumSubexp](language.md#compiling-and-matching-regular-expressions) support a pattern subset. [Find, FindAll, Longest and Split](language.md#finding-and-splitting-regular-expression-matches) provide owned results and byte offsets. [Eight capture methods](language.md#extracting-regular-expression-captures) return owned rows, bytes and offsets. [Named groups, pattern text and replacement methods](language.md#replacing-regular-expression-matches) accept synchronous callbacks and templates. Counted repetition, inline flags, POSIX classes, Unicode properties and quoted blocks remain open. |
| [encoding/csv](../src/encoding/csv/writer.gown) | [NewWriter, Write, Flush, Error, Comma and UseCRLF](language.md#writing-csv-records) | Borrow the destination exclusively and the record for reading. Use alloc or std. Invalid delimiters fail before writing. [NewReader, Read, FieldPos and InputOffset](language.md#reading-csv-records) return owned rows and expose raw positions. [ReadAll and WriteAll](language.md#reading-and-writing-csv-batches) transfer or borrow a `[][]string` batch. ParseError wrappers and ReuseRecord remain open. |
| [encoding/json](../src/encoding/json/scanner.gown) | [Valid](language.md#validating-json-syntax) checks a single JSON value, including fractions and exponents, on a shared byte slice. | [Compact, Indent, HTMLEscape and MarshalIndent](language.md#formatting-json) use checked buffers. Syntax validation is independent of the typed Marshal and Unmarshal adapters. Formatting errors omit Go's byte offset. The stack allows 10,000 levels. Streaming decoding and arbitrary destination types remain open. |
| [encoding/xml](../src/encoding/xml/xml.gown) | [EscapeText and Escape](language.md#escaping-xml-text) | Borrow an io.Writer exclusively and a byte slice for reading in alloc or std. Preserve empty writes and errors. [Name, Attr, StartElement, EndElement, ProcInst and SyntaxError](language.md#copying-xml-elements) support explicit copies, matching end names and error formatting. Token parsing, CopyToken and marshaling remain open. |
| [encoding/hex](../src/encoding/hex/hex.gown) | Go hex.go. NewEncoder, NewDecoder, AppendEncode, AppendDecode and partial results for Decode and DecodeString. | An invalid last digit takes precedence over odd length. A complete preceding pair must fit the destination. Stream adapters exclusively borrow their endpoints. Short writes without an error report io.ErrShortWrite. |

The ten Adler, CRC and FNV constructors implement binary marshaling, appending and unmarshaling. The [reference](../tests/stdlib/hashstate/main.go) prints each Go state after writing abc. The same bytes must pass the [Gown state checks](../tests/pass/go-encoding.gown). A digest validates the identifier, size and applicable CRC table checksum before changing state. No pointers or platform-dependent layout cross the boundary.

The [native acceptance checks](../tests/installed.py) verify the package list, compile every import, run the example from extracted archives, and reject local shadowing and [mutation during a shared borrow](../tests/fail/stdlib-borrow.gown). The same diagnostics must precede IR and executable generation. For Base32 the [desktop checks](../tests/desktop.py) also cover known short destinations for both encoding and decoding (E104), overlapping arguments (E201) and use after appending a moved destination (E204). A malformed block can stop before writing any bytes. Unknown input and sizes retain runtime bounds checks.

## Reproduce the map hash comparison

Go and Gown choose fresh map hash seeds in each process. The [public API cases](../tests/pass/go-maphash.gown) compare grouping, prefix appends, cloning, UTF-8 and reset behavior. The [integer reference](../tests/stdlib/maphash_reference.py) compares the pinned Go fallback with Gown in separate test programs using the same synthetic keys. It checks all lengths from 0 to 2,048 at both optimization levels. A production seed stays opaque. The Go runtime can select a different implementation on a particular CPU.

Use the [source mirror](go-language-plan.md#source-verification) under `target/go`, the project-local Go environment, `GOWN` and `GOWN_CLANG`. Run `python3 -B tests/stdlib/maphash_reference.py`. Both 2,049-value comparisons passed on Apple silicon.

## Reproduce the division comparison

The [deterministic probe](../tests/stdlib/division.gown) uses the common scalar syntax for 32,768 input sets. Only the output calls need adapting to run this probe with Go. On Apple silicon, 163,840 values matched Go 1.27.5 at each optimization level. Set `GOWN` to the native compiler under test. Use the project-local Go environment below for the comparison only.

```sh
test "$(go env GOVERSION)" = go1.27.5
mkdir -p target/stdlib-research
base=target/stdlib-research
sed -e 's|import "math/bits"|import ("math/bits"; "fmt")|' -e 's/println(/fmt.Println(/g' tests/stdlib/division.gown > "$base/division.go"
go run "$base/division.go" > "$base/expected.txt"
"$GOWN" emit-llvm tests/stdlib/division.gown > "$base/division.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/division.ll" -o "$base/division-$level"
    "$base/division-$level" > "$base/result-$level.txt"
    cmp "$base/expected.txt" "$base/result-$level.txt"
done
```

## Reproduce the variable-length integer comparison

The [wire format probe](../tests/stdlib/varints.gown) produces 8,192 unsigned and 8,192 signed inputs across the 64-bit range. Each contributes a hexadecimal encoding, decoded value and byte count. All 49,152 lines matched the pinned Go compiler at each optimization level on Apple silicon. Set `GOWN` and `GOWN_CLANG` as for the division probe and use the same project-local caches.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's|"encoding/hex"|"encoding/hex"; "fmt"|' -e 's/println(/fmt.Println(/g' tests/stdlib/varints.gown > "$base/varints.go"
go run "$base/varints.go" > "$base/varints.expected"
"$GOWN" emit-llvm tests/stdlib/varints.gown > "$base/varints.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/varints.ll" -o "$base/varints-$level"
    "$base/varints-$level" > "$base/varints-$level.txt"
    cmp "$base/varints.expected" "$base/varints-$level.txt"
    wc -l "$base/varints-$level.txt"
done
```

## Reproduce the test context comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go program](../tests/stdlib/testcontext-oracle.go) and the [Gown program](../tests/stdlib/testcontext.gown) check 1,024 pairs of retained contexts. Both handles must have the same active Done channel, then both must report cancellation during cleanup. Expect 2,048 matching lines in each configuration.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/testcontext
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/testcontext-oracle.go)"
go run tests/stdlib/testcontext-oracle.go > "$base/report.txt"
test "$(tail -1 "$base/report.txt")" = PASS
sed '$d' "$base/report.txt" > "$base/want.txt"
test "$(wc -l < "$base/want.txt")" -eq 2048
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/testcontext.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Compare the [Go tests](../tests/stdlib/testcontext-modes_test.go) and [Gown tests](../tests/stdlib/testcontext-modes_test.gown) for each outcome. The deliberate failure must produce status 1.

```sh
base=target/stdlib-research/testcontext
mkdir -p "$base"
go test -c -o "$base/reference" tests/stdlib/testcontext-modes_test.go
go_status=0
gown_status=0
"$base/reference" -test.v > "$base/go.out" || go_status=$?
"$GOWN" test -v tests/stdlib/testcontext-modes_test.gown > "$base/gown.out" || gown_status=$?
test "$go_status" = 1
test "$gown_status" = 1
for tool in go gown
do
    sed -nE 's/^--- (PASS|SKIP|FAIL): ([[:alnum:]]+) .*/\1 \2/p; /^(active|defer|canceled)$/p' "$base/$tool.out" > "$base/$tool.lines"
done
test "$(wc -l < "$base/go.lines")" -eq 16
cmp "$base/go.lines" "$base/gown.lines"
cat "$base/gown.lines"
```

Expect active, defer and canceled in that order followed by the test result. A later test must start active even if the previous one stopped early. The [native fixture](../tests/pass/go-testcontext.gown) also checks that a retained context reports cancellation after its test state is released without any registered callback.

## Reproduce the test cleanup comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go program](../tests/stdlib/testcleanup-oracle.go) starts a test with testing.Main so Go initializes its test configuration. Require the final PASS and the full line count. The [Gown program](../tests/stdlib/testcleanup.gown) registers the same 2,048 callbacks through TB. Compare their captured numbers in reverse order.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/testcleanup
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/testcleanup-oracle.go)"
go run tests/stdlib/testcleanup-oracle.go > "$base/report.txt"
test "$(tail -1 "$base/report.txt")" = PASS
sed '$d' "$base/report.txt" > "$base/want.txt"
test "$(wc -l < "$base/want.txt")" -eq 2048
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/testcleanup.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Run the [Go tests](../tests/stdlib/testcleanup-modes_test.go) and [Gown tests](../tests/stdlib/testcleanup-modes_test.gown). Both include an intentional failure.

```sh
base=target/stdlib-research/testcleanup
mkdir -p "$base"
go test -c -o "$base/reference" tests/stdlib/testcleanup-modes_test.go
go_status=0
gown_status=0
"$base/reference" -test.v > "$base/go.out" || go_status=$?
"$GOWN" test -v tests/stdlib/testcleanup-modes_test.gown > "$base/gown.out" || gown_status=$?
test "$go_status" = 1
test "$gown_status" = 1
for tool in go gown
do
    sed -nE 's/^--- (PASS|SKIP|FAIL): ([[:alnum:]]+) .*/\1 \2/p; /^(body|defer|first|second|third|later|unreachable)$/p' "$base/$tool.out" > "$base/$tool.lines"
done
test "$(wc -l < "$base/go.lines")" -eq 16
cmp "$base/go.lines" "$base/gown.lines"
cat "$base/gown.lines"
```

The 16 lines compare test bodies, deferred calls, cleanup order and results. A failure or skip still releases the test state and runs all the registered functions before the next test starts.

## Reproduce the formatted test message comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/testformat-oracle.go) and [Gown driver](../tests/stdlib/testformat.gown) format 1,024 signed inputs using direct arguments and an expanded argument slice. Each configuration must match the same 2,048 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/testformat
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/testformat-oracle.go)"
go run tests/stdlib/testformat-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/testformat.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Compare [Go test output](../tests/stdlib/testformat-modes_test.go) with [Gown test output](../tests/stdlib/testformat-modes_test.gown). Include messages, deferred cleanup and outcomes. Both drivers must report the intentional failures.

```sh
base=target/stdlib-research/testformat
mkdir -p "$base"
go test -c -o "$base/reference" tests/stdlib/testformat-modes_test.go
go_status=0
gown_status=0
"$base/reference" -test.v > "$base/go.out" || go_status=$?
"$GOWN" test -v tests/stdlib/testformat-modes_test.gown > "$base/gown.out" || gown_status=$?
test "$go_status" = 1
test "$gown_status" = 1
for tool in go gown
do
    sed -nE 's/^--- (PASS|SKIP|FAIL): ([[:alnum:]]+) .*/\1 \2/p; s/^.*(sample=.*)$/\1/p; /^(cleanup|unreachable)$/p' "$base/$tool.out" > "$base/$tool.lines"
done
test "$(wc -l < "$base/go.lines")" -eq 12
cmp "$base/go.lines" "$base/gown.lines"
cat "$base/gown.lines"
```

Expect a pass, a skip and two failures. Errorf permits subsequent messages. Fatalf still runs the deferred cleanup and stops the test. The [CLI checks](../tests/tooling.py) also verify quiet logs and the failure coordinates independently.

## Reproduce the test termination comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/testexit-oracle.go) and [Gown program](../tests/stdlib/testexit.gown) defer a number at every recursion depth and call SkipNow at the bottom. Require the same 1,024 lines in each configuration, with no normal continuation.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/testexit
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/testexit-oracle.go)"
go run tests/stdlib/testexit-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/testexit.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

The [Go tests](../tests/stdlib/testexit-modes_test.go) and [Gown tests](../tests/stdlib/testexit-modes_test.gown) intentionally include failures. Compare the ordered results and the deferred output without the host-dependent times.

```sh
base=target/stdlib-research/testexit
mkdir -p "$base"
go test -c -o "$base/reference" tests/stdlib/testexit-modes_test.go
go_status=0
gown_status=0
"$base/reference" -test.v > "$base/go.out" || go_status=$?
"$GOWN" test -v tests/stdlib/testexit-modes_test.gown > "$base/gown.out" || gown_status=$?
test "$go_status" = 1
test "$gown_status" = 1
for tool in go gown
do
    sed -nE 's/^--- (PASS|SKIP|FAIL): ([[:alnum:]]+) .*/\1 \2/p; /^(inner|outer|test|unreachable)$/p' "$base/$tool.out" > "$base/$tool.lines"
done
test "$(wc -l < "$base/go.lines")" -eq 12
cmp "$base/go.lines" "$base/gown.lines"
cat "$base/gown.lines"
```

Expect two skips, three failures and a final pass. The two calls through marked helpers print inner, outer and test in that order. The driver reports an error followed by a skip as a failure.

## Reproduce the test helper location comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/testhelper-oracle.go) and [Gown driver](../tests/stdlib/testhelper.gown) repeatedly mark functions at varying recursion depths and compare the failure latch twice for 512 fresh test states.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/testhelper
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/testhelper-oracle.go)"
go run tests/stdlib/testhelper-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/testhelper.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 1,024 identical lines per configuration. Run the [Go](../tests/stdlib/testhelper-modes_test.go) and [Gown](../tests/stdlib/testhelper-modes_test.gown) tests with their source lines aligned. All seven cases deliberately fail. The Go runner prints the location beside the message. Gown prints the saved line and column beside the assertion failure.

```sh
base=target/stdlib-research/testhelper
mkdir -p "$base"
go test -c -o "$base/reference" tests/stdlib/testhelper-modes_test.go
go_status=0
gown_status=0
"$base/reference" -test.v > "$base/go.out" || go_status=$?
"$GOWN" test -v tests/stdlib/testhelper-modes_test.gown > "$base/gown.out" || gown_status=$?
test "$go_status" = 1
test "$gown_status" = 1
sed -nE 's/^.*testhelper-modes_test.go:([0-9]+): signal$/\1/p' "$base/go.out" > "$base/go.lines"
sed -nE 's/^.*testhelper-modes_test.gown:([0-9]+):[0-9]+: assertion failed$/\1/p' "$base/gown.out" > "$base/gown.lines"
test "$(wc -l < "$base/go.lines")" -eq 7
cmp "$base/go.lines" "$base/gown.lines"
cat "$base/gown.lines"
```

Expect lines 38, 24, 16, 51, 55, 60 and 65. They cover two marked levels, a single marked level, an unmarked leaf, a previous conditional mark, recursion, the top-level test and a failure after the helper returns. A [separate test](../tests/tooling.py) imports a helper through a local mapping.

## Reproduce the test attribute comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go validation reference](../tests/stdlib/testattr-oracle.go) applies the predicates and quoted diagnostics in the tagged testing package. The [Gown driver](../tests/stdlib/testattr.gown) checks the key and value with each nonzero code point through U+00FF and checks keys across U+1FFF through U+2060. The remaining cases include U+1680, U+3000, line breaks and competing errors.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/testattr
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/testattr-oracle.go)"
go run tests/stdlib/testattr-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/testattr.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 643 identical lines per run. Use the actual [Go tests](../tests/stdlib/testattr-modes_test.go) and [Gown tests](../tests/stdlib/testattr-modes_test.gown) to compare event formatting, quoted invalid text and exit status. The malformed test must fail on both drivers.

```sh
base=target/stdlib-research/testattr
mkdir -p "$base"
go test -c -o "$base/reference" tests/stdlib/testattr-modes_test.go
for name in TestAttributes TestMalformed
do
    for verbose in false true
    do
        go_status=0
        gown_status=0
        "$base/reference" -test.run="$name" -test.v="$verbose" > "$base/go.out" || go_status=$?
        "$GOWN" test -run "$name" -v="$verbose" tests/stdlib/testattr-modes_test.gown > "$base/gown.out" || gown_status=$?
        test "$go_status" = "$gown_status"
        if test "$name" = TestMalformed
        then
            test "$go_status" = 1
            grep -q 'testattr-modes_test.gown:21:2: assertion failed' "$base/gown.out"
        else
            test "$go_status" = 0
        fi
        sed -nE '/^=== ATTR  /p; s/^.*[.]go:[0-9]+: (disallowed .*)$/\1/p' "$base/go.out" > "$base/go.events"
        sed -nE '/^(=== ATTR  |disallowed )/p' "$base/gown.out" > "$base/gown.events"
        cmp "$base/go.events" "$base/gown.events"
        wc -l "$base/gown.events"
    done
done
```

Expect zero and four events for the valid case in quiet and verbose mode. The malformed case has seven errors and one subsequent valid attribute. Only a verbose run prints that last attribute. The check removes the Go location prefix from error messages and checks the first Gown failure separately.

## Reproduce the test helper comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/testtb-oracle.go) and [Gown driver](../tests/stdlib/testtb.gown) pass 512 test states to helpers. Check the ordinary unnamed state, the first failure and repeated calls.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/testtb
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/testtb-oracle.go)"
go run tests/stdlib/testtb-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/testtb.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 2,560 identical lines per run. Compare actual test runs with the [Go cases](../tests/stdlib/testtb-modes_test.go) and [Gown cases](../tests/stdlib/testtb-modes_test.gown). Normalize the Go source prefix on log lines. Check Gown's first failure location separately. Each failed test is intentional.

```sh
base=target/stdlib-research/testtb
mkdir -p "$base"
go test -c -o "$base/reference" tests/stdlib/testtb-modes_test.go
for name in TestQuiet TestFailure
do
    for verbose in false true
    do
        go_status=0
        gown_status=0
        "$base/reference" -test.run="$name" -test.v="$verbose" > "$base/go.out" || go_status=$?
        "$GOWN" test -run "$name" -v="$verbose" tests/stdlib/testtb-modes_test.gown > "$base/gown.out" || gown_status=$?
        test "$go_status" = "$gown_status"
        if test "$name" = TestFailure
        then
            test "$go_status" = 1
            grep -q 'testtb-modes_test.gown:16:2: assertion failed' "$base/gown.out"
        else
            test "$go_status" = 0
        fi
        sed -nE 's/^.*[.]go:[0-9]+: (event .*|TestQuiet|TestFailure)$/\1/p' "$base/go.out" > "$base/go.events"
        sed -nE '/^(event .*|TestQuiet|TestFailure)$/p' "$base/gown.out" > "$base/gown.events"
        cmp "$base/go.events" "$base/gown.events"
        wc -l "$base/gown.events"
    done
done
```

Expect zero, two, five and five events. Gown accepts one string per message. These cases compare message contents, order, test names, visibility and exit status. Gown currently reports the first failure position separately from the messages.

## Reproduce the testing flag comparison

Use the [comparison setup](#reproduce-the-division-comparison) and an absolute path for `GOWN`. The [ordinary Go program](../tests/stdlib/testing-oracle.go) initializes and parses test flags without a test harness. The [Gown driver](../tests/stdlib/testing.gown) runs under the same default settings. Both inspect disabled coverage and 512 blocks with different line numbers, columns and statement counts.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/testing
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/testing-oracle.go)"
go run tests/stdlib/testing-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/testing.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 2,565 identical lines per run. Next, compare the [Go test](../tests/stdlib/testing-modes_test.go) with the [Gown test](../tests/stdlib/testing-modes_test.gown) in all four flag combinations. Compare the two output markers separately from timing and driver summaries.

```sh
base=target/stdlib-research/testing
mkdir -p "$base/checks"
cp tests/stdlib/testing-modes_test.gown "$base/checks/modes_test.gown"
go test -c -o "$base/reference" tests/stdlib/testing-modes_test.go
for short in false true
do
    for verbose in false true
    do
        "$base/reference" -test.short="$short" -test.v="$verbose" > "$base/go.out"
        (cd "$base/checks" && "$GOWN" test -short="$short" -v="$verbose") > "$base/gown.out"
        grep '^mode ' "$base/go.out" > "$base/go.flags"
        grep '^mode ' "$base/gown.out" > "$base/gown.flags"
        cmp "$base/go.flags" "$base/gown.flags"
        cat "$base/gown.flags"
    done
done
```

The mode checks must pass in full and short runs, with and without verbose reporting. Ordinary programs report false for Testing. Test programs report true. The [declarations](../upstream/go1.27.5/api/testing.json) list 104 public items. Promoted methods are counted at the TB declaration, so the existing failure latch alone adds no separate T methods to that list.

## Reproduce the atomic pointer comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/atomicptr-oracle.go) uses both a typed pointer and the standalone pointer functions. The [Gown driver](../tests/stdlib/atomicptr.gown) uses two separate pointer slots with checked Int64 targets. Each of the 1,024 rounds uses distinct counters with equal starting values and exercises nil, compare-and-swap, replacement and writes through a previously loaded handle.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/atomicptr
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/atomicptr-oracle.go)"
go run tests/stdlib/atomicptr-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/atomicptr.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 21,504 identical lines per run. The [probe](../tests/stdlib/api/sync/atomic.gown) now references 94/94 public names. Gown currently uses Int64 targets, integer Value payloads and checked pointer arguments. Arbitrary generic targets, dynamic payloads and unrestricted native addresses fall outside this measurement.

## Reproduce the atomic value comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/atomicvalue-oracle.go) and [Gown driver](../tests/stdlib/atomicvalue.gown) exercise 1,536 fresh cells. Initialize with Store, Swap or CompareAndSwap from nil, read and replace the value, and compare from zero. The Go adapter maps a nil result to zero and false.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/atomicvalue
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/atomicvalue-oracle.go)"
go run tests/stdlib/atomicvalue-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/atomicvalue.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 23,040 identical lines per run. The [worker test](../tests/scheduler/atomicvalue.gown) verifies one initialization, 1,024 conditional increments and a separate swap chain. Adding the eight previous values and the final value must recover the sum of the eight inputs.

## Reproduce the atomic counter comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/atomic-oracle.go) and [Gown driver](../tests/stdlib/atomic.gown) run 512 rounds of boolean changes, signed and unsigned addition with wrapping, bit masks, swaps and conditional exchanges. Each integer test uses a typed cell and a separate local scalar. Gown passes an exclusive borrow for a raw update and uses uint64 for the desktop uintptr width.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/atomic
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/atomic-oracle.go)"
go run tests/stdlib/atomic-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/atomic.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 37,376 identical lines per run. Check interleavings separately with [eight workers](../tests/scheduler/atomic.gown). Expect one successful election, all eight mask bits and two independent counts of 2,048.

## Reproduce the context callback comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/ctxafter-oracle.go) and [Gown driver](../tests/stdlib/ctxafter.gown) run 128 sets of independent registrations. Stop one callback before cancellation, keep another blocked while testing its stop function, and register on an already canceled context. Use channels for completion. Check a detached context and immediate expiry separately.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/ctxafter
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/ctxafter-oracle.go)"
go run tests/stdlib/ctxafter-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/ctxafter.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 1,536 lines per run. The [worker program](../tests/scheduler/ctxafter.gown) checks independent stopped and dispatched buffers. The [basic program](../tests/pass/go-ctxafter.gown) covers inert sources, deferred stops and copied handles. All 21 public context names now have compiler probes. Context values remain restricted to integers and callback stop functions have an inferred type.

## Reproduce the cancellation cause comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/ctxcause-oracle.go) and [Gown driver](../tests/stdlib/ctxcause.gown) compare 256 chains of parent, child, grandchild and detached contexts. Alternate parent-first, child-first, nil and wrapped errors. Observe the descendant before the direct child. Check explicit cancellation before a timeout, immediate expiry with a custom error and the standard fallback for a nil cause.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/ctxcause
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/ctxcause-oracle.go)"
go run tests/stdlib/ctxcause-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/ctxcause.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 4,608 identical lines per run. The [desktop check](../tests/desktop.py) also fixes the clock at zero and checks the entire sequence independently. The [worker case](../tests/scheduler/ctxcause.gown) lets eight workers race with two different errors. Every observer must see the same winner.

## Reproduce the context deadline comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go test](../tests/stdlib/ctxdeadline-oracle_test.go) uses testing/synctest to control time. The [Gown driver](../tests/stdlib/ctxdeadline.gown) advances [the test clock](../tests/data/time/ticks.c) to one nanosecond before each deadline and then to the exact boundary. Check 512 combinations of absolute and relative deadlines. Cancel every fifth child before the boundary. Codes 0, 1 and 2 denote active, canceled and deadline exceeded.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/ctxdeadline
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/ctxdeadline-oracle_test.go)"
go test -c -o "$base/oracle" tests/stdlib/ctxdeadline-oracle_test.go
"$base/oracle"
wc -l "$base/want.txt"
"$GOWN" emit-llvm tests/stdlib/ctxdeadline.gown --tasks native > "$base/ctxdeadline.ll"
sed 's/call i64 @clock.now()/call i64 @gown_test_now()/g' "$base/ctxdeadline.ll" > "$base/fake.ll"
echo 'declare i64 @gown_test_now()' >> "$base/fake.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/fake.ll" tests/data/time/ticks.c -o "$base/ctxdeadline-$level"
    "$base/ctxdeadline-$level" > "$base/result.txt"
    cmp "$base/want.txt" "$base/result.txt"
    wc -l "$base/result.txt"
done
```

Expect 3,072 identical lines per build. The three-host suite computes the expected state independently. The [ordinary clock case](../tests/pass/go-ctxdeadline.gown) checks a zero timestamp, a far future wall time, cancellation before inheritance, value wrappers and deadline visibility after cancellation.

## Reproduce the context value comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/ctxvalue-oracle.go) converts an integer type assertion to the value and presence flag returned by the [Gown driver](../tests/stdlib/ctxvalue.gown). The programs check 256 chains with repeated keys, cancellation, a detached context, a separately canceled child and an already canceled parent. The last chain has 8,192 values and checks both ends and a missing key.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/ctxvalue
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/ctxvalue-oracle.go)"
go run tests/stdlib/ctxvalue-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/ctxvalue.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 1,540 identical lines per run. The [worker case](../tests/scheduler/ctxvalue.gown) retains a shared chain in eight tasks. Each task receives the original cancellation and reads a value through a detached context. Both the original and wrapped contexts must return the same Done channel.

## Reproduce the buffer pool comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/pool-oracle.go) uses a single Go processor with automatic garbage collection disabled to keep the comparison repeatable. The [Gown driver](../tests/stdlib/pool.gown) performs 512 cycles of creation, mutation and reuse. It checks a factory call with a cached item present and exercises pool sizes from one through 64 by comparing sums. The workers run 128 increments in total.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/pool
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/pool-oracle.go)"
go run tests/stdlib/pool-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/pool.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 3,204 identical lines per run. This controlled comparison makes no guarantee about which objects Go will keep in ordinary use. The [Gown limit and cleanup test](../tests/pass/go-pool.gown) puts 80 buffers into one pool and verifies that 64 remain available. Gown supports owned byte buffers and noncapturing factories. The [sync probe](../tests/stdlib/api/sync.gown) now exercises 46 public names, including all 36 callables, eight types and two fields.

## Reproduce the shared map comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/syncmap-oracle.go) and [Gown driver](../tests/stdlib/syncmap.gown) apply 2,048 rounds of reads, conditional updates, swaps and deletions across negative, zero and positive keys. Each traversal compares an order-independent sum and count. Go's missing value becomes integer zero alongside the presence flag.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/syncmap
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/syncmap-oracle.go)"
go run tests/stdlib/syncmap-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/syncmap.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 19,863 identical lines per run. The [worker test](../tests/scheduler/syncmap.gown) checks a single winning insertion, 512 concurrent increments, a single winning removal and nested traversal with deletion. The [basic test](../tests/pass/go-syncmap.gown) also checks early termination and clearing. This implementation accepts integer keys and values. It does not expose Go's dynamically typed entries.

## Reproduce the condition comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/cond-oracle.go) and [Gown driver](../tests/stdlib/cond.gown) run 32 generations of eight waiters. A lock handoff establishes registration order. Four individual signals each release one waiter. A broadcast then releases the remainder. Compare the count and sum after the broadcast so scheduler order cannot affect the result. A further 64 rounds exercise wait and reacquisition with the read adapter of an RWMutex.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/cond
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/cond-oracle.go)"
go run tests/stdlib/cond-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/cond.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 416 identical lines per run. The [scheduler fixture](../tests/scheduler/cond.gown) also checks notification before registration and lock ownership after Wait. A Gown condition needs a concrete retained lock and disallows assignment to L. The compiler rejects attempts to persist a borrowed interface.

## Reproduce the once function comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/oncefunc-oracle.go) and [Gown driver](../tests/stdlib/oncefunc.gown) compare 128 rounds of ten calls per wrapper including aliases, paired results, errors and exact callback counts. A further 64 rounds check ten concurrent readers of a cached Boolean and the visibility of a deferred close.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/oncefunc
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/oncefunc-oracle.go)"
go run tests/stdlib/oncefunc-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/oncefunc.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 768 lines from each run. The [scheduler case](../tests/scheduler/oncefunc.gown) exercises parent return, a detached call and concurrent access through two handles to a cached pair. Stored captures use Gown task ownership. A copied scalar does not alias the caller's local. Copyable results exclude owning strings and buffers. Gown has no equivalent to replaying a recovered panic.

## Reproduce the Once comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/once-oracle.go) and [Gown driver](../tests/stdlib/once.gown) compare 256 rounds of independent initializers, deferred mutation, early returns and repeated calls with different functions. In a further 64 rounds, ten workers share one Once and verify that a deferred channel close is visible to every returning caller.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/once
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/once-oracle.go)"
go run tests/stdlib/once-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/once.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 640 lines with identical values under both schedulers at O0 and O2. The [blocking test](../tests/scheduler/once.gown) holds the winning task inside the initializer until all ten workers have reached the call site. The Go panic and recovery path has no Gown equivalent.

## Reproduce the lock comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/locks-oracle.go) and [Gown driver](../tests/stdlib/locks.gown) compare 256 rounds of exclusive, shared and nonblocking acquisition. They also exercise deferred unlocks, interface calls and read adapters. Ten workers each run 32 rounds of exclusive access with both types of lock. Only results independent of the order of execution are compared.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/locks
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/locks-oracle.go)"
go run tests/stdlib/locks-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/locks.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 2,314 lines in each output. The [scheduler case](../tests/scheduler/locks.gown) also exercises cross-task release, two simultaneous readers and a pending writer on one and three pool workers. A read adapter has its own retained reference. Pass it through a mutable borrow to a helper taking sync.Locker.

## Reproduce the wait group comparison

Follow the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/waitcount-oracle.go) and [Gown driver](../tests/stdlib/waitcount.gown) exercise 32 two-group barriers with 16 workers, then 128 batches mixing manual completion, deferred Done and automatic completion. The comparison checks the sum and channel occupancy after each Wait. It avoids assumptions about the order in which workers finish.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/waitcount
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/waitcount-oracle.go)"
go run tests/stdlib/waitcount-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/waitcount.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 289 lines and identical results at both optimization levels with native threads and the worker pool. The [scheduler test](../tests/scheduler/waitcount.gown) also checks the original eight barrier rounds with one and three pool workers.

## Reproduce the embedded zone comparison

Follow the [comparison setup](#reproduce-the-division-comparison). Reuse the [named location reference](../tests/stdlib/locationdata-oracle.go) and [lookup driver](../tests/stdlib/locationdata.gown) with an explicit blank import. The reference reads the pinned ZIP members directly. This keeps the expected results independent of host zone files.

```sh
export TZ=UTC
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/tzdata
mkdir -p "$base" target/stdlib-research/locationdata
go run tests/stdlib/locationdata-oracle.go > "$base/want.txt"
sed '/^import ($/a\
    _ "time/tzdata"
' tests/stdlib/locationdata.gown > "$base/driver.gown"
grep -F '_ "time/tzdata"' "$base/driver.gown"
"$GOWN" emit-llvm "$base/driver.gown" > "$base/tzdata.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/tzdata.ll" -o "$base/tzdata-$level"
    "$base/tzdata-$level" > "$base/result-$level.txt"
    cmp "$base/want.txt" "$base/result-$level.txt"
    wc -l "$base/result-$level.txt"
done
```

Expect 46,046 matching lines at each level across 598 locations. The [installed check](../tests/installed.py) builds two otherwise identical programs without a time lookup. Only the importing executable must contain a byte-for-byte copy of the tagged archive, exactly once.

## Reproduce the function timer comparison

Use the [comparison setup](#reproduce-the-division-comparison) on a Unix host. Both the [Go driver](../tests/stdlib/afterfunc-oracle.go) and the [Gown driver](../tests/stdlib/afterfunc.gown) coordinate the callbacks through an unbuffered channel. They repeat cancellation, rescheduling and two immediate firings 256 times. Long deadlines separate active timers from expired ones without depending on machine speed.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/afterfunc
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/afterfunc-oracle.go)"
go run tests/stdlib/afterfunc-oracle.go > "$base/want.txt"
wc -l "$base/want.txt"
for mode in native pool
do
    "$GOWN" emit-llvm tests/stdlib/afterfunc.gown --tasks "$mode" > "$base/$mode.ll"
    set --
    if test "$mode" = pool
    then
        set -- compiler/gownc/src/llvm/scheduler/runtime.c
    fi
    for level in 0 2
    do
        "${GOWN_CLANG:-clang}" -pthread -Wno-override-module -O"$level" "$base/$mode.ll" "$@" -o "$base/$mode-$level"
        GOWN_WORKERS=1 "$base/$mode-$level" > "$base/$mode-$level.txt"
        cmp "$base/want.txt" "$base/$mode-$level.txt"
        wc -l "$base/$mode-$level.txt"
    done
done
```

Expect 2,561 output lines per run. The [scheduler test](../tests/scheduler/afterfunc.gown) separately checks that a nonzero delay elapses and Reset can start a new invocation before the prior one finishes. All 145 public time names now have [compiler probes](../tests/stdlib/api/time.gown). This measures name coverage. The [package table](#implementation-order) records behavioral differences that still need review.

## Reproduce the caller supplied zone comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go driver](../tests/stdlib/zonefile-oracle.go) and [Gown driver](../tests/stdlib/zonefile.gown) open each member of the tagged archive with archive/zip. Both supply the raw TZif bytes to LoadLocationFromTZData. Gown releases the original name and bytes before using the result.

```sh
export TZ=UTC
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/zonefile
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/zonefile-oracle.go)"
go run tests/stdlib/zonefile-oracle.go > "$base/want.txt"
"$GOWN" emit-llvm tests/stdlib/zonefile.gown > "$base/zonefile.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/zonefile.ll" -o "$base/zonefile-$level"
    "$base/zonefile-$level" > "$base/result-$level.txt"
    cmp "$base/want.txt" "$base/result-$level.txt"
    wc -l "$base/result-$level.txt"
done
```

Expect 598 names and 46,046 output lines per build. This covers sixteen instants per file and four dates with calendar arithmetic. The [small fixture](../tests/pass/go-zonefile.gown) also checks partial inputs, invalid records, byte changes and a hash collision.

## Reproduce the zone boundary comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go program](../tests/stdlib/zonebounds-oracle.go) reads the transition seconds of every 64-bit block in the pinned archive. For each transition, compare one nanosecond before it, the exact boundary and one nanosecond after. Add sixteen dates per location. The [Gown driver](../tests/stdlib/zonebounds.gown) checks the location, fractional seconds, open bounds and Unix seconds.

```sh
export TZ=UTC
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/zonebounds
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/zonebounds-oracle.go)"
go run tests/stdlib/zonebounds-oracle.go > "$base/want.txt"
"$GOWN" emit-llvm tests/stdlib/zonebounds.gown > "$base/zonebounds.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/zonebounds.ll" -o "$base/zonebounds-$level"
    "$base/zonebounds-$level" > "$base/result-$level.txt"
    cmp "$base/want.txt" "$base/result-$level.txt"
    wc -l "$base/result-$level.txt"
done
```

Expect 28,288 explicit transitions and 94,432 instants. Each build must produce the same 188,864 output lines. The [host fixture](../tests/data/time/zones.gown) separately checks Local at both edges of a Pacific summer interval.

## Reproduce the named location comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go oracle](../tests/stdlib/locationdata-oracle.go) opens each of the 598 files in the [upstream archive](../src/time/tzdata/zoneinfo.zip) with LoadLocationFromTZData. The [Gown program](../tests/stdlib/locationdata.gown) loads each name. It checks abbreviations, offsets, daylight flags and wall fields at sixteen instants from 1860 to 2400. Compare four calendar dates per zone, debug text and six-month shifts. Calendar conversions use the selected rules for each instant.

```sh
export TZ=UTC
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/locationdata
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/locationdata-oracle.go)"
go run tests/stdlib/locationdata-oracle.go > "$base/want.txt"
"$GOWN" emit-llvm tests/stdlib/locationdata.gown > "$base/locationdata.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/locationdata.ll" -o "$base/locationdata-$level"
    "$base/locationdata-$level" > "$base/result-$level.txt"
    cmp "$base/want.txt" "$base/result-$level.txt"
    wc -l "$base/result-$level.txt"
done
```

Expect 46,046 lines at each optimization level. The [desktop fixture](../tests/pass/go-locationdata.gown) also covers invalid paths, exact names, a daylight transition, conversions and parsing. The archive is compiler input. Registering the separate time/tzdata import remains a later task.

## Reproduce the daylight saving comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/daylight-oracle.go) and [Gown driver](../tests/stdlib/daylight.gown) print local offsets and daylight flags every twelve hours from 2000 through 2035. Sample selected transition instants and their neighboring nanoseconds, UTC conversions and a fixed location with a daylight abbreviation.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/daylight
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/daylight-oracle.go)"
go build -o "$base/oracle" tests/stdlib/daylight-oracle.go
"$GOWN" emit-llvm tests/stdlib/daylight.gown > "$base/daylight.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/daylight.ll" -o "$base/daylight-$level"
    for zone in UTC America/New_York America/Los_Angeles Europe/Berlin Asia/Seoul Australia/Sydney Australia/Brisbane Australia/Lord_Howe
    do
        TZ="$zone" "$base/oracle" > "$base/want.txt"
        TZ="$zone" "$base/daylight-$level" > "$base/result.txt"
        cmp "$base/want.txt" "$base/result.txt"
        echo "$zone -O$level"
        wc -l "$base/result.txt"
    done
done
```

Expect 52,676 lines for each zone and optimization level on Unix hosts with the matching rules. Include both hemispheres, zones with no daylight saving time and a half-hour adjustment. Windows uses the [desktop fixtures](../tests/data/time/zones.c) for repeatable transitions.

## Reproduce the parse error comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go oracle](../tests/stdlib/parseerror-oracle.go) mutates tagged layouts at each input position and records all five fields of each ParseError and the complete Error output. The [Gown driver](../tests/stdlib/parseerror.gown) checks both detailed entry points, empty details on success and zero timestamps on failure.

```sh
export TZ=UTC
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/parseerror
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/parseerror-oracle.go)"
go run tests/stdlib/parseerror-oracle.go
"$GOWN" emit-llvm tests/stdlib/parseerror.gown > "$base/parseerror.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/parseerror.ll" -o "$base/parseerror-$level"
    "$base/parseerror-$level" > "$base/result-$level.txt"
    cmp "$base/want.txt" "$base/result-$level.txt"
    wc -c "$base/result-$level.txt"
done
```

Expect 26,616 input pairs with 19,240 valid timestamps and 7,376 failures. Compare all 1,252,695 output bytes at each level. The [ordinary calls](#reproduce-the-calendar-layout-comparison) retain their two-result interface. The copyable status alone cannot reconstruct a ParseError via errors.AsType. Request the details at the original call.

## Reproduce the duration calculation comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go program](../tests/stdlib/timecalc-oracle.go) and [Gown driver](../tests/stdlib/timecalc.gown) print the same measurements for 4,115 signed durations and 16 rounding scales, including overflow, negative ties and nonpositive scales. Compare the exact floating-point bits of all three fractional conversions. Include valid and invalid calendar names and diagnostic timestamps with UTC, Local and seven fixed zone names.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/timecalc
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/timecalc-oracle.go)"
go build -o "$base/oracle" tests/stdlib/timecalc-oracle.go
"$GOWN" emit-llvm tests/stdlib/timecalc.gown > "$base/timecalc.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/timecalc.ll" -o "$base/timecalc-$level"
    for zone in UTC America/New_York Asia/Seoul
    do
        TZ="$zone" "$base/oracle" > "$base/want.txt"
        TZ="$zone" "$base/timecalc-$level" > "$base/result.txt"
        cmp "$base/want.txt" "$base/result.txt"
        echo "$zone -O$level"
        wc -l "$base/result.txt"
    done
done
```

Expect 160,824 lines per run across three time zones and two optimization levels. [The desktop fixture](../tests/pass/go-timecalc.gown) checks independently selected limits and exact output.

## Reproduce the timer control comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go test](../tests/stdlib/timers-oracle_test.go) and [Gown driver](../tests/stdlib/timers.gown) share 4,096 time steps under a controlled clock. Alternate Stop, Reset and receive with an unchanged channel reference. Compare active flags, delivery timestamps, stopped channels, expired but unread values and period changes.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/timers
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/timers-oracle_test.go)"
go test -c -o "$base/oracle" tests/stdlib/timers-oracle_test.go
"$base/oracle"
wc -l "$base/want.txt"
"$GOWN" emit-llvm tests/stdlib/timers.gown --tasks native > "$base/timers.ll"
sed 's/call i64 @clock.now()/call i64 @gown_test_now()/g' "$base/timers.ll" > "$base/fake.ll"
echo 'declare i64 @gown_test_now()' >> "$base/fake.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/fake.ll" tests/data/time/ticks.c -o "$base/timers-$level"
    "$base/timers-$level" > "$base/result.txt"
    cmp "$base/want.txt" "$base/result.txt"
    wc -l "$base/result.txt"
done
```

Expect 11,378 lines per build. The [public fixture](../tests/pass/go-timers.gown) also exercises a zero Gown controller and a channel that outlives its original owner. The Go comparison uses initialized controllers only.

## Reproduce the recurring tick comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go test](../tests/stdlib/ticks-oracle_test.go) uses testing/synctest to control elapsed time. The [Gown driver](../tests/stdlib/ticks.gown) advances [a test clock](../tests/data/time/ticks.c) by the same amounts. Replace only the monotonic reading in the emitted module. Keep the normal selection and timer code.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/ticks
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/ticks-oracle_test.go)"
go test -c -o "$base/oracle" tests/stdlib/ticks-oracle_test.go
"$base/oracle"
wc -l "$base/want.txt"
"$GOWN" emit-llvm tests/stdlib/ticks.gown --tasks native > "$base/ticks.ll"
sed 's/call i64 @clock.now()/call i64 @gown_test_now()/g' "$base/ticks.ll" > "$base/fake.ll"
echo 'declare i64 @gown_test_now()' >> "$base/fake.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/fake.ll" tests/data/time/ticks.c -o "$base/ticks-$level"
    "$base/ticks-$level" > "$base/result.txt"
    cmp "$base/want.txt" "$base/result.txt"
    wc -l "$base/result.txt"
done
```

Compare 10,240 observations per build. The two recurring periods are 7 and 19 nanoseconds. A one-shot timer at 133 nanoseconds and the two disabled channels share the same observation sequence. An immediate second receive must find no backlog. Real-time tests for positive sleeps and competing readers run separately.

## Reproduce the timestamp encoding comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go reference](../tests/stdlib/timewire-oracle.go) and [Gown driver](../tests/stdlib/timewire.gown) generate 256 timestamps in UTC, Local and 31 fixed zones. Include the binary offset limits, both signs of sub-minute offsets, the reserved minute, and years outside the four-digit range. Compare bytes, append prefixes, encoding errors and decoded instants. For 22 separate inputs compare text, raw JSON and quoted JSON decoding, including errors and the state left in the destination.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/timewire
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/timewire-oracle.go)"
go build -o "$base/oracle" tests/stdlib/timewire-oracle.go
"$GOWN" emit-llvm tests/stdlib/timewire.gown > "$base/timewire.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/timewire.ll" -o "$base/timewire-$level"
    for zone in UTC America/New_York Asia/Seoul
    do
        TZ="$zone" "$base/oracle" > "$base/want.txt"
        TZ="$zone" "$base/timewire-$level" > "$base/result.txt"
        cmp "$base/want.txt" "$base/result.txt"
        echo "$zone -O$level"
        wc -l "$base/result.txt"
    done
done
```

Expect 65,944 lines per zone. Each build compares 25,344 timestamps and 198 additional decode attempts across three host zones. The [native regression](../tests/pass/go-timewire.gown) covers truncated binary input, bad field values and the six borrowed encoding interfaces separately.

## Reproduce the location parser comparison

On a Unix host with zone data, use the [comparison setup](#reproduce-the-division-comparison). The [Go oracle](../tests/stdlib/locparse-oracle.go) generates layout and value pairs with dates around missing and repeated hours, missing zones, explicit UTC, local and foreign abbreviations, numeric offsets with and without seconds, and invalid inputs. The [Gown driver](../tests/stdlib/locparse.gown) tries each pair with UTC, Local, two fixed meanings of AST, a fixed zone with offset seconds and an unnamed offset. Compare Unix seconds, nanoseconds, location, zone name, offset and rejection.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/locparse
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/locparse-oracle.go)"
go build -o "$base/oracle" tests/stdlib/locparse-oracle.go
"$GOWN" emit-llvm tests/stdlib/locparse.gown > "$base/locparse.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/locparse.ll" -o "$base/locparse-$level"
    for zone in UTC America/New_York America/Los_Angeles Europe/Berlin Asia/Seoul
    do
        echo "$zone -O$level"
        TZ="$zone" "$base/oracle"
        TZ="$zone" "$base/locparse-$level" > "$base/result.txt"
        cmp "$base/want.txt" "$base/result.txt"
        wc -l "$base/result.txt"
    done
done
```

Expect 16,560 accepted and 5,076 rejected inputs per host zone. Each build checks 108,180 parses and 439,380 output lines over the five zones. The reference identifies the host location as `Local` even when Go prints the platform's zone identifier.

## Reproduce the calendar arithmetic comparison

Use the [comparison setup](#reproduce-the-division-comparison) on a Unix host with zone data. The [Go reference](../tests/stdlib/calendar-oracle.go) and [Gown driver](../tests/stdlib/calendar.gown) exercise 2,048 sets of out-of-range fields in local time, UTC and a fixed offset with seconds. They also check the missing and repeated hours during the US daylight saving transitions of 2024. The reference labels the host location `Local` on every host.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/calendar
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/calendar-oracle.go)"
go build -o "$base/oracle" tests/stdlib/calendar-oracle.go
"$GOWN" emit-llvm tests/stdlib/calendar.gown > "$base/calendar.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/calendar.ll" -o "$base/calendar-$level"
    for zone in UTC America/New_York America/Los_Angeles Europe/Berlin Asia/Seoul
    do
        TZ="$zone" "$base/oracle" > "$base/want.txt"
        TZ="$zone" "$base/calendar-$level" > "$base/result.txt"
        cmp "$base/want.txt" "$base/result.txt"
        echo "$zone -O$level"
        wc -l "$base/result.txt"
    done
done
```

Expect 12,298 timestamps per zone, each with four lines for Unix seconds, nanoseconds, civil time with numeric offset and location name. Compare 49,192 lines per zone and 245,960 per build. The [desktop zone fixture](../tests/data/time/zones.gown) supplies a separate check on Windows using controlled host rules.

## Reproduce the calendar layout comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go oracle](../tests/stdlib/timelayout-oracle.go) covers common and leap years, calendar and ordinal day ranges, conflicting fields, periods and commas, explicit and optional fractions, numeric offsets, abbreviations and literal tokens. The [Gown driver](../tests/stdlib/timelayout.gown) checks success or failure, Unix seconds, fractional nanoseconds and two formatted layouts per successful parse. It also compares AppendFormat with Format after a nonempty prefix. Run the commands in a shell with UTC selected to keep abbreviation resolution reproducible.

```sh
export TZ=UTC
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/timelayout
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/timelayout-oracle.go)"
go run tests/stdlib/timelayout-oracle.go
"$GOWN" emit-llvm tests/stdlib/timelayout.gown > "$base/timelayout.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/timelayout.ll" -o "$base/timelayout-$level"
    "$base/timelayout-$level" > "$base/result-$level.txt"
    cmp "$base/want.txt" "$base/result-$level.txt"
    wc -c "$base/result-$level.txt"
done
```

Expect 18,796 accepted inputs and 2,035 rejections among 20,831 cases. Each build must match 906,859 bytes. The comparison excludes host time zone databases and exact parse error text.

## Reproduce the duration text comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [pinned Go driver](../tests/stdlib/duration-oracle.go) writes the valid UTF-8 test cases, long fractions, unit variations, spelling and boundary checks, and generated signed intervals. The [Gown driver](../tests/stdlib/duration.gown) checks acceptance, nanoseconds, canonical output and the zero value on failure. Exact error messages are outside the comparison.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/duration
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/duration-oracle.go)"
go run tests/stdlib/duration-oracle.go
"$GOWN" emit-llvm tests/stdlib/duration.gown > "$base/duration.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/duration.ll" -o "$base/duration-$level"
    "$base/duration-$level" > "$base/result-$level.txt"
    cmp "$base/want.txt" "$base/result-$level.txt"
    wc -c "$base/result-$level.txt"
done
```

Expect 40,303 accepted inputs and 191 rejections among 40,494 strings. Both builds must match 1,683,231 bytes.

## Reproduce the timestamp comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Go test](../tests/stdlib/timeunits-oracle.go) and [Gown test](../tests/stdlib/timeunits.gown) construct the same 2,048 UTC timestamps and 13 intervals. They also compare eleven signed millisecond and microsecond counts, including both int64 extrema. No locale or clock reading is needed for this comparison.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/timeunits
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/timeunits-oracle.go)"
go run tests/stdlib/timeunits-oracle.go > "$base/want.txt"
"$GOWN" emit-llvm tests/stdlib/timeunits.gown > "$base/timeunits.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/timeunits.ll" -o "$base/timeunits-$level"
    "$base/timeunits-$level" > "$base/result-$level.txt"
    cmp "$base/want.txt" "$base/result-$level.txt"
    wc -l "$base/result-$level.txt"
done
```

Expect 196,707 matching values per build. These include ISO years and weeks, days of the year, both Unix counts, rounded and truncated timestamps and elapsed durations in both directions. The [native fixture](../tests/pass/go-timeunits.gown) checks the live clock, negative half-second tie, ordinal date, layout constants and saturation.

## Reproduce the JPEG writing comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Gown writer](../tests/stdlib/jpegencode.gown) emits 936 JPEG streams with 13 quality settings, eight sizes and nine image layouts. The [pinned Go check](../tests/stdlib/jpegencode-oracle.go) independently builds the inputs, compares every output byte and decodes the Gown file to verify dimensions. Cases include clipping at both quality limits, nonzero origins, partial edges, stuffed bytes, all six YCbCr sampling ratios, alpha and multiple writes.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/jpegencode
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/jpegencode-oracle.go)"
go build -o "$base/oracle" tests/stdlib/jpegencode-oracle.go
"$GOWN" emit-llvm tests/stdlib/jpegencode.gown > "$base/jpegencode.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/jpegencode.ll" -o "$base/jpegencode-$level"
    : > "$base/cases.bin"
    "$base/jpegencode-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    "$base/oracle"
done
```

Expect 936 files with 1,689,222 identical bytes for each optimization level. The separate [Gown fixture](../tests/pass/go-jpegencode.gown) exercises invalid plane sizes and overflow before the first byte reaches the writer.

## Reproduce the JPEG pixel comparison

Use the [comparison setup](#reproduce-the-division-comparison) with the pinned mirror. The [Go reader](../tests/stdlib/jpegdecode-oracle.go) and [Gown reader](../tests/stdlib/jpegdecode.gown) compare acceptance, dimensions and all 16 bits of each RGBA channel. Cases include 30 upstream files, generated gray and color images at eight quality settings, Adobe transforms, truncation at every byte of a small stream, invalid selectors, restart sequences and bit refinement. Error text, concrete Go image types and final reader position are excluded.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/jpegdecode
mkdir -p "$base"
git -C target/go archive go1.27.5 'src/image/testdata/*.jpeg' | tar -xf - -C "$base"
test -z "$(gofmt -l tests/stdlib/jpegdecode-oracle.go)"
go run tests/stdlib/jpegdecode-oracle.go
"$GOWN" emit-llvm tests/stdlib/jpegdecode.gown > "$base/jpegdecode.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/jpegdecode.ll" -o "$base/jpegdecode-$level"
    : > "$base/result.bin"
    "$base/jpegdecode-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 240 images from 627 inputs, with 4,048,979 matching bytes per build. The two Gown allocation limits and rejection of oversubscribed Huffman codes are additional checks.

For a separate block test, combine the [Go driver](../tests/stdlib/jpegblocks-oracle.go) and the [Gown driver](../tests/stdlib/jpegblocks.gown) with their respective private transforms in the working directory. Only the temporary Go package name changes.

```sh
base=target/stdlib-research/jpegdecode
mkdir -p "$base"
git -C target/go show go1.27.5:src/image/jpeg/dct.go | sed 's/^package jpeg$/package main/' > "$base/dct.go"
cp tests/stdlib/jpegblocks-oracle.go "$base/blocks.go"
go run "$base/blocks.go" "$base/dct.go"
cat tests/stdlib/jpegblocks.gown > "$base/all.gown"
cat src/image/jpeg/dct.gown >> "$base/all.gown"
"$GOWN" emit-llvm "$base/all.gown" > "$base/blocks.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/blocks.ll" -o "$base/blocks-$level"
    : > "$base/actual.bin"
    "$base/blocks-$level"
    cmp "$base/transforms.bin" "$base/actual.bin"
    wc -c "$base/actual.bin"
done
```

Each build must match 578,560 bytes across both transforms on 1,130 blocks. The fixtures include both polarities of a single impulse at every position, uniform input and a seeded range of sparse samples.

## Reproduce the JPEG header comparison

Use the [comparison setup](#reproduce-the-division-comparison) with the pinned mirror. [The reference](../tests/stdlib/jpeg-oracle.go) reads 30 tagged JPEG fixtures and generates component layouts, metadata, fill bytes, invalid lengths and partial headers. [The Gown driver](../tests/stdlib/jpeg.gown) checks acceptance, dimensions and color model. The comparison excludes stream position and exact error text.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/jpeg
mkdir -p "$base"
git -C target/go archive go1.27.5 'src/image/testdata/*.jpeg' | tar -xf - -C "$base"
test -z "$(gofmt -l tests/stdlib/jpeg-oracle.go)"
go run tests/stdlib/jpeg-oracle.go
"$GOWN" emit-llvm tests/stdlib/jpeg.gown > "$base/jpeg.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/jpeg.ll" -o "$base/jpeg-$level"
    : > "$base/result.bin"
    "$base/jpeg-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 245 accepted configurations among 661 inputs and 3,787 identical bytes per build.

## Reproduce the GIF writing comparison

Use the [comparison setup](#reproduce-the-division-comparison) with the pinned mirror. [Gown](../tests/stdlib/gifencode.gown) re-encodes valid nonempty sequences and their first frames and converts a direct-color image with 23 different palette limits. [Go](../tests/stdlib/gifencode-oracle.go) recreates the same images independently. It opens both outputs, compares all decoded fields and counts exact file matches separately.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/gif
mkdir -p "$base"
git -C target/go archive go1.27.5 'src/image/testdata/*.gif' | tar -xf - -C "$base"
test -z "$(gofmt -l tests/stdlib/gif-oracle.go)"
go run tests/stdlib/gif-oracle.go
base=target/stdlib-research/gifall
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/gifall-oracle.go)"
go run tests/stdlib/gifall-oracle.go
base=target/stdlib-research/gifencode
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/gifencode-oracle.go)"
go build -o "$base/oracle" tests/stdlib/gifencode-oracle.go
"$GOWN" emit-llvm tests/stdlib/gifencode.gown > "$base/gifencode.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/gifencode.ll" -o "$base/gifencode-$level"
    : > "$base/cases.bin"
    "$base/gifencode-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    "$base/oracle"
done
```

Expect 181 files containing 1,141 frames and 234,885 pixels per build. All 181 files matched byte for byte on the pinned comparison.

## Reproduce the GIF sequence comparison

Use the [comparison setup](#reproduce-the-division-comparison). Generate the first-frame corpus, then add Go-generated GIFs with local and global tables, offsets, loop counts and as many as 101 frames. The [Go reference](../tests/stdlib/gifall-oracle.go) and [Gown driver](../tests/stdlib/gifall.gown) compare accepted sequences, reader position, canvas, background, repeat count, every palette, frame position, delay, disposal and index. Truncated frames must leave no partial result.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/gif
mkdir -p "$base"
git -C target/go archive go1.27.5 'src/image/testdata/*.gif' | tar -xf - -C "$base"
test -z "$(gofmt -l tests/stdlib/gif-oracle.go)"
go run tests/stdlib/gif-oracle.go
base=target/stdlib-research/gifall
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/gifall-oracle.go)"
go run tests/stdlib/gifall-oracle.go
"$GOWN" emit-llvm tests/stdlib/gifall.gown > "$base/gifall.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/gifall.ll" -o "$base/gifall-$level"
    : > "$base/result.bin"
    "$base/gifall-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
test "$("$GOWN" run tests/stdlib/gifall-limit.gown)" = ok
```

Expect 81 complete streams in 408 inputs and 206,324 identical bytes per build. The [limit check](../tests/stdlib/gifall-limit.gown) accepts 4,096 frames and rejects 4,097.

## Reproduce the GIF comparison

Use the [comparison setup](#reproduce-the-division-comparison) and pinned Go mirror. [The Go reference](../tests/stdlib/gif-oracle.go) reads the five GIF files from the tag and constructs 187 additional inputs using compress/lzw, truncation, descriptor changes and the upstream end-of-data cases. [Gown](../tests/stdlib/gif.gown) compares configuration and first-frame success independently. Each successful read checks remaining bytes, layout and palette components. Decoded frames also include every index in display order.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/gif
mkdir -p "$base"
git -C target/go archive go1.27.5 'src/image/testdata/*.gif' | tar -xf - -C "$base"
test -z "$(gofmt -l tests/stdlib/gif-oracle.go)"
go run tests/stdlib/gif-oracle.go
"$GOWN" emit-llvm tests/stdlib/gif.gown > "$base/gif.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/gif.ll" -o "$base/gif-$level"
    : > "$base/result.bin"
    "$base/gif-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 43 successful frames in 192 inputs and 118,808 identical bytes at each optimization level.

## Reproduce the PNG writing comparison

Use the [comparison setup](#reproduce-the-division-comparison). [Gown](../tests/stdlib/pngencode.gown) emits 90 files covering opaque RGB, straight RGBA, the generic premultiplied path and nine palette sizes. The [Go driver](../tests/stdlib/pngencode-oracle.go) recreates each source independently, encodes it with the matching level and opens both files using Go. It compares bounds and premultiplied pixels, then checks the metadata and every filtered scanline including padding by decompressing IDAT. DEFLATE bytes and chunk divisions can differ.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/pngencode
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/pngencode-oracle.go)"
go build -o "$base/oracle" tests/stdlib/pngencode-oracle.go
"$GOWN" emit-llvm tests/stdlib/pngencode.gown > "$base/pngencode.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/pngencode.ll" -o "$base/pngencode-$level"
    : > "$base/cases.bin"
    "$base/pngencode-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    "$base/oracle"
done
```

Expect 90 files, 15 with multiple IDAT chunks, and 150,345 matching pixels per build.

## Reproduce the PNG pixel comparison

Use the [comparison setup](#reproduce-the-division-comparison) with the pinned mirror. [The reference](../tests/stdlib/pngdecode-oracle.go) reads 48 PNG files from the tag and generates additional valid, split, interrupted, corrupt, interlaced and truncated streams. [Gown](../tests/stdlib/pngdecode.gown) compares acceptance and, for each success, reader position, dimensions and every premultiplied 16-bit component. The native fixture checks straight color at zero alpha and the two implementation limits separately.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/pngdecode
mkdir -p "$base"
git -C target/go archive go1.27.5 src/image/png/testdata | tar -xf - -C "$base"
test -z "$(gofmt -l tests/stdlib/pngdecode-oracle.go)"
go run tests/stdlib/pngdecode-oracle.go
"$GOWN" emit-llvm tests/stdlib/pngdecode.gown > "$base/pngdecode.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/pngdecode.ll" -o "$base/pngdecode-$level"
    : > "$base/result.bin"
    "$base/pngdecode-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 98 successful decodes and 96 errors in 194 files with 3,476,290 matching bytes at each optimization level. Error classification is compared as success or failure.

## Reproduce the PNG header comparison

Use the [comparison setup](#reproduce-the-division-comparison) with the pinned mirror under target/go. [The reference](../tests/stdlib/png-oracle.go) reads 48 PNG fixtures from the tag and generates 364 more inputs. It exercises chunk order, extra metadata, checksums, invalid sizes, short inputs, color depths and interlacing modes. [The Gown driver](../tests/stdlib/png.gown) compares acceptance, then unread bytes, dimensions, model names and all palette components for successful inputs. The comparison groups error outcomes together.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/png
mkdir -p "$base"
git -C target/go archive go1.27.5 src/image/png/testdata | tar -xf - -C "$base"
test -z "$(gofmt -l tests/stdlib/png-oracle.go)"
go run tests/stdlib/png-oracle.go
"$GOWN" emit-llvm tests/stdlib/png.gown > "$base/png.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/png.ll" -o "$base/png-$level"
    : > "$base/result.bin"
    "$base/png-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 412 cases with 44,828 matching bytes at each optimization level. A valid configuration can precede truncated or corrupt pixel data.

## Reproduce the planar image comparison

Use the [comparison setup](#reproduce-the-division-comparison). The [Gown driver](../tests/stdlib/ycbcr.gown) and [Go reference](../tests/stdlib/ycbcr-oracle.go) apply all six ratios and one unknown value to the 20 rectangles and four translations from TestYCbCr. The 560 cases include odd, negative and empty coordinate ranges. They compare ratio names, strides, lengths, complete buffers, opacity, offsets, native components and RGBA64 colors, including a one-pixel border.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/ycbcr
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/ycbcr-oracle.go)"
go run tests/stdlib/ycbcr-oracle.go
"$GOWN" emit-llvm tests/stdlib/ycbcr.gown > "$base/ycbcr.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/ycbcr.ll" -o "$base/ycbcr-$level"
    : > "$base/result.bin"
    "$base/ycbcr-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 2,463,048 matching bytes at each optimization level.

## Reproduce the drawing comparison

Use the [comparison setup](#reproduce-the-division-comparison). [The Gown driver](../tests/stdlib/draw.gown) and [the Go driver](../tests/stdlib/draw-oracle.go) compare all pixels after 512 ordinary and masked composites and 242 overlapping operations. They also dither into Plan9, WebSafe and a two-entry palette. The last case uses the 640 by 480 checkerboard from the upstream tests.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/draw
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/draw-oracle.go)"
go run tests/stdlib/draw-oracle.go
"$GOWN" emit-llvm tests/stdlib/draw.gown > "$base/draw.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/draw.ll" -o "$base/draw-$level"
    : > "$base/result.bin"
    "$base/draw-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 2,480,544 matching bytes at each optimization level. This comparison uses RGBA64 for the general composite. Optimized copies of straight channels between identical formats, including hidden color at zero alpha, need separate coverage.

## Reproduce the image comparison

Use the [comparison setup](#reproduce-the-division-comparison). [The Gown driver](../tests/stdlib/image.gown) and [the Go driver](../tests/stdlib/image-oracle.go) run 12 rectangles including an unordered pair of corners, 144 rectangle pairs and 20,172 point checks. For nine packed pixel formats they compare six sizes including an empty image. A one-pixel border exercises calls outside each rectangle. The comparison includes all bytes of each buffer, pixel offsets, row widths, premultiplied values, opacity and an opaque fill.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/image
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/image-oracle.go)"
go run tests/stdlib/image-oracle.go
"$GOWN" emit-llvm tests/stdlib/image.gown > "$base/image.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/image.ll" -o "$base/image-$level"
    : > "$base/result.bin"
    "$base/image-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 738,666 matching bytes at both optimization levels.

## Reproduce the color and palette comparison

Use the [comparison setup](#reproduce-the-division-comparison). [The Gown driver](../tests/stdlib/color.gown) runs the same component grids as [the Go driver](../tests/stdlib/color-oracle.go). These include 165,464 RGB and YCbCr combinations, 3,971,136 CMYK combinations, 4,096 additional samples, eleven model functions, both palettes in full and 8,192 nearest-color queries. The Go driver supplies a custom Color so both implementations use the RGBA method. This exercises conversion through an interface. Go's concrete-type shortcuts are outside the comparison.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/color
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/color-oracle.go)"
go run tests/stdlib/color-oracle.go
"$GOWN" emit-llvm tests/stdlib/color.gown > "$base/color.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/color.ll" -o "$base/color-$level"
    : > "$base/result.bin"
    "$base/color-$level" > "$base/result-$level.txt"
    test ! -s "$base/result-$level.txt"
    cmp "$base/want.bin" "$base/result.bin"
    wc -c "$base/result.bin"
done
```

Expect 15,092,216 identical bytes at each optimization level.

## Reproduce the ZIP writer comparison

Use the [comparison setup](#reproduce-the-division-comparison). [The Gown writer](../tests/stdlib/zip-writer.gown) emits prefixed archives with 28 input lengths, two payload patterns, Store and Deflate. [The Go driver](../tests/stdlib/zip-writer-oracle.go) writes independent reference archives and opens each Gown member with archive/zip. It compares every decoded byte and the header fields, allowing different compressed sizes for valid DEFLATE blocks. Store archives and a separate 65,536-entry ZIP64 archive must match Go byte for byte.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/zip
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/zip-writer-oracle.go)"
"$GOWN" emit-llvm tests/stdlib/zip-writer.gown > "$base/zip-writer.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/zip-writer.ll" -o "$base/zip-writer-$level"
    : > target/zip-writer.bin
    "$base/zip-writer-$level" > "$base/zip-writer-$level.txt"
    cat "$base/zip-writer-$level.txt"
    test ! -s "$base/zip-writer-$level.txt"
    go run tests/stdlib/zip-writer-oracle.go
    cp target/zip-writer.bin "$base/output-$level.bin"
done
cmp "$base/output-0.bin" "$base/output-2.bin"
```

Expect 112 archives, 56 each for Store and Deflate, plus the ZIP64 archive. Both optimization levels produced the same 8,481,689 bytes including the comparison framing.

## Reproduce the ZIP reader comparison

Use the [comparison setup](#reproduce-the-division-comparison) with Go 1.27.5 and the pinned repository at `target/go`. [The Go driver](../tests/stdlib/zip-oracle.go) loads the ZIP fixtures and the encoded descriptor fixture through Git. It creates additional archives for Store and five DEFLATE levels, a maximum-length archive comment, incomplete prefixes, an unsupported algorithm and corrupt checksums. It writes the input cases and independent reference results under `target`. [The Gown driver](../tests/stdlib/zip.gown) reads each entry using a changing buffer size.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/zip
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/zip-oracle.go)"
go run tests/stdlib/zip-oracle.go
"$GOWN" emit-llvm tests/stdlib/zip.gown > "$base/zip.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/zip.ll" -o "$base/zip-$level"
    : > "$base/result.bin"
    "$base/zip-$level" > "$base/result-$level.txt"
    cat "$base/result-$level.txt"
    test "$(cat "$base/result-$level.txt")" = 3632301
    cmp "$base/want.bin" "$base/result.bin"
done
```

Expect 440 input cases, 321 directory entries and 3,632,301 comparison bytes at both optimization levels. The comparisons cover file and archive comments, names, extra data, DOS dates and times, version and attribute fields, sizes, offsets, checksums, raw bytes, expanded bytes and status codes. No test extracts archive paths.

## Reproduce the USTAR comparison

Use the [comparison setup](#reproduce-the-division-comparison) and the pinned checkout at `target/go`. The [Go driver](../tests/stdlib/tar-oracle.go) and [Gown driver](../tests/stdlib/tar.gown) independently write and read 576 archives across six path shapes, twelve sizes and eight type flags. Header-only entries have empty bodies. They compare every archive byte, the result of reading or skipping all 2,049 prefixes of a small archive, and each single-byte header mutation. The Gown driver also checks all metadata and reconstructs the upstream three-entry archive.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/tar
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/tar-oracle.go)"
go run tests/stdlib/tar-oracle.go
git -C target/go show go1.27.5:src/archive/tar/testdata/writer.tar > "$base/expected.tar"
"$GOWN" emit-llvm tests/stdlib/tar.gown > "$base/tar.ll"
for level in 0 2
do
    "${GOWN_CLANG:-clang}" -Wno-override-module -O"$level" "$base/tar.ll" -o "$base/tar-$level"
    : > "$base/result.bin"
    : > "$base/result.tar"
    "$base/tar-$level" > "$base/result-$level.txt"
    head -12 "$base/result-$level.txt"
    test "$(cat "$base/result-$level.txt")" = 1135106
    cmp "$base/expected.tar" "$base/result.tar"
    cmp "$base/expected.bin" "$base/result.bin"
done
```

Each build must match both the 1,135,106-byte comparison and the 3,584-byte upstream fixture. Neither driver extracts archive entries.

## Reproduce the bzip2 comparison

Use [the comparison setup](#reproduce-the-division-comparison) and the pinned source checkout at `target/go`. [The generator](../tests/stdlib/bzip2-input.py) reads the upstream vectors and test files with Git, then uses Python's bzip2 compressor to generate more valid inputs at all nine levels. [The Go reader](../tests/stdlib/bzip2-oracle.go) supplies the decompressed bytes and final status for every input. [The Gown reader](../tests/stdlib/bzip2.gown) checks the bytes, including those produced before a failure, and the error type and message. Run from the repository root.

The 344 cases include the twelve TestReader cases, three benchmark inputs, all 52 incomplete prefixes of a short file, three data patterns at ten sizes and nine levels, six large files near block boundaries and a two-file member sequence. The Go reference produced 8,014,082 bytes with 288 successes and 56 errors.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/bzip2
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/bzip2-oracle.go)"
python3 -B tests/stdlib/bzip2-input.py target/go > "$base/inputs.bin"
go run tests/stdlib/bzip2-oracle.go < "$base/inputs.bin" > "$base/vectors.bin"
"$GOWN" emit-llvm tests/stdlib/bzip2.gown > "$base/bzip2.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/bzip2.ll" -o "$base/bzip2-$level"
    "$base/bzip2-$level" > "$base/result-$level.txt"
    cat "$base/result-$level.txt"
    test "$(cat "$base/result-$level.txt")" = 344
done
```

## Reproduce the gzip comparison

Use [the comparison setup](#reproduce-the-division-comparison). Run [the generator](../tests/stdlib/flate-oracle.go) and [the verifier](../tests/stdlib/deflate-verify.go) with `gzip` from the project root. The 792 inputs span twelve levels, two header modes, eleven sizes and three patterns. Half the Go streams start with an empty member carrying a Latin-1 name, comment and a long extra field. [The Gown program](../tests/stdlib/gzip.gown) consumes all members and writes one stream for each payload. The verifier checks the default header against Go for the single-member inputs, the full eight-byte trailer against the last Go member for every input, decoded bytes and exact input consumption.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/gzip
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/flate-oracle.go tests/stdlib/deflate-verify.go)"
go run tests/stdlib/flate-oracle.go gzip > "$base/vectors.bin"
"$GOWN" emit-llvm tests/stdlib/gzip.gown > "$base/gzip.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/gzip.ll" -o "$base/gzip-$level"
    "$base/gzip-$level" > "$base/gzip-$level.txt"
    test "$(cat "$base/gzip-$level.txt")" = 792
    go run tests/stdlib/deflate-verify.go gzip
    cp "$base/result.bin" "$base/result-$level.bin"
done
cmp "$base/result-0.bin" "$base/result-2.bin"
```

## Reproduce the zlib comparison

Use [the comparison setup](#reproduce-the-division-comparison). Pass `zlib` to [the generator](../tests/stdlib/flate-oracle.go) and [the verifier](../tests/stdlib/deflate-verify.go). [The Gown program](../tests/stdlib/zlib.gown) decodes Go streams, checks byte content and exact consumption, and encodes streams for the Go reader. Compare the two header bytes, the optional four-byte dictionary ID and the final four-byte checksum directly with Go. Check compressed payloads by decoding. The 792 combinations cover twelve levels, two dictionary modes, eleven sizes and three patterns. Run from the repository root.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/zlib
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/flate-oracle.go tests/stdlib/deflate-verify.go)"
go run tests/stdlib/flate-oracle.go zlib > "$base/vectors.bin"
"$GOWN" emit-llvm tests/stdlib/zlib.gown > "$base/zlib.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/zlib.ll" -o "$base/zlib-$level"
    "$base/zlib-$level" > "$base/zlib-$level.txt"
    test "$(cat "$base/zlib-$level.txt")" = 792
    go run tests/stdlib/deflate-verify.go zlib
    cp "$base/result.bin" "$base/result-$level.bin"
done
cmp "$base/result-0.bin" "$base/result-2.bin"
```

## Reproduce the DEFLATE writer comparison

Use [the comparison setup](#reproduce-the-division-comparison). [The Gown writer](../tests/stdlib/deflate.gown) takes the 792 source and dictionary pairs from [the reader corpus](#reproduce-the-deflate-reader-comparison). It splits each input, flushes on even levels, finishes the stream and records its length and bytes. [The Go verifier](../tests/stdlib/deflate-verify.go) decompresses each frame with the original dictionary. Check every byte and compare the two Gown builds with each other. Run from the repository root.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/flate
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/deflate-verify.go)"
go run tests/stdlib/flate-oracle.go > "$base/vectors.bin"
base=target/stdlib-research/compressor
mkdir -p "$base"
"$GOWN" emit-llvm tests/stdlib/deflate.gown > "$base/deflate.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/deflate.ll" -o "$base/deflate-$level"
    "$base/deflate-$level" > "$base/deflate-$level.txt"
    test "$(cat "$base/deflate-$level.txt")" = 792
    go run tests/stdlib/deflate-verify.go
    cp "$base/result.bin" "$base/result-$level.bin"
done
cmp "$base/result-0.bin" "$base/result-2.bin"
```

## Reproduce the DEFLATE reader comparison

Use [the comparison setup](#reproduce-the-division-comparison). [The Go generator](../tests/stdlib/flate-oracle.go) writes length-prefixed dictionaries, compressed streams and the original bytes. It covers levels −2 through 9, with and without a dictionary longer than the window, 11 lengths including 32 KiB boundaries and three data patterns. One pattern includes a flush in the middle. [The reader](../tests/stdlib/flate.gown) checks every byte, successful Close and exact consumption of each stream. Both builds decoded all 792 inputs. Run from the repository root so the reader finds its corpus.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/flate
mkdir -p "$base"
test -z "$(gofmt -l tests/stdlib/flate-oracle.go)"
go run tests/stdlib/flate-oracle.go > "$base/vectors.bin"
"$GOWN" emit-llvm tests/stdlib/flate.gown > "$base/flate.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/flate.ll" -o "$base/flate-$level"
    "$base/flate-$level" > "$base/flate-$level.txt"
    test "$(cat "$base/flate-$level.txt")" = 792
    cat "$base/flate-$level.txt"
done
```

## Reproduce the LZW comparison

Use [the comparison setup](#reproduce-the-division-comparison). [The driver](../tests/stdlib/lzw.gown) checks both bit orders and all seven literal widths. For each combination it verifies 129 small sizes, all 513 two-part splits of a 512-byte message, three sizes around 4 KiB and 120,005 bytes that force dictionary clears. Compare the entire compressed data, counts, errors and decoded equality. Go uses a named Order and receives the reader interface directly. Both builds matched 9,044 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/lzw
mkdir -p "$base"
sed 's/\&mut /\&/g;s/\&r)/r)/g;s/\&b, order/\&b, lzw.Order(order)/g' tests/stdlib/lzw.gown > "$base/main.go"
go run "$base/main.go" > "$base/lzw.expected"
test "$(wc -l < "$base/lzw.expected")" -eq 9044
"$GOWN" emit-llvm tests/stdlib/lzw.gown > "$base/lzw.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/lzw.ll" -o "$base/lzw-$level"
    "$base/lzw-$level" > "$base/lzw-$level.txt"
    cmp "$base/lzw.expected" "$base/lzw-$level.txt"
    wc -l "$base/lzw-$level.txt"
done
```

## Reproduce the gob comparison

Use [the comparison setup](#reproduce-the-division-comparison). [The driver](../tests/stdlib/gob.gown) emits the full wire bytes and verifies the decoded values. Compare small integer transitions, each unsigned width, signed extremes, floating-point bits including signed zero, infinities and NaN, both boolean values and strings. Include raw bytes up to 65,537 bytes to cross both length and chunk boundaries. The only source transformation removes Gown's exclusive loan marker. Both builds matched 2,695 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/gob
mkdir -p "$base"
sed 's/\&mut /\&/g' tests/stdlib/gob.gown > "$base/main.go"
go run "$base/main.go" > "$base/gob.expected"
test "$(wc -l < "$base/gob.expected")" -eq 2695
"$GOWN" emit-llvm tests/stdlib/gob.gown > "$base/gob.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/gob.ll" -o "$base/gob-$level"
    "$base/gob-$level" > "$base/gob-$level.txt"
    cmp "$base/gob.expected" "$base/gob-$level.txt"
    wc -l "$base/gob-$level.txt"
done
```

## Reproduce the JSON v2 comparison

Use [the comparison setup](#reproduce-the-division-comparison) and check that the pinned toolchain provides encoding/json/v2. [The driver](../tests/stdlib/json-v2.gown) writes and reads 257 binary sizes for each of six strings. It compares byte and stream APIs, field tags, integer boundaries, invalid Base64, escaped names, duplicate names, skipped fields and null values. Use fresh destinations for comparisons. Both builds matched 1,567 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/json-v2
mkdir -p "$base"
sed 's/\&string/string/g;s/\&mut /\&/g;s/raw\[i\] = (i\*113+n)%256/raw[i] = byte((i*113+n)%256)/' tests/stdlib/json-v2.gown > "$base/main.go"
go run "$base/main.go" > "$base/json-v2.expected"
test "$(wc -l < "$base/json-v2.expected")" -eq 1567
"$GOWN" emit-llvm tests/stdlib/json-v2.gown > "$base/json-v2.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/json-v2.ll" -o "$base/json-v2-$level"
    "$base/json-v2-$level" > "$base/json-v2-$level.txt"
    cmp "$base/json-v2.expected" "$base/json-v2-$level.txt"
    wc -l "$base/json-v2-$level.txt"
done
```

## Reproduce the template tree comparison

Use [the comparison setup](#reproduce-the-division-comparison). [The driver](../tests/stdlib/template-parse.gown) tries 36 inputs under four parsing modes with seven combinations of surrounding text and delimiters. Compare parse failures, positions, node kinds, normalized spelling, copies, contexts and whitespace-only trees. Both builds matched 2,780 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/template-parse
mkdir -p "$base"
sed 's/\&parse\./*parse./g;s/\&string/string/g;s/nodes := \&list.Nodes/nodes := list.Nodes/;s/n := \&nodes/n := nodes/;
s/t.Mode = mode/t.Mode = parse.Mode(mode)/;s/err := t.Parse(src, left, right)/_, err := t.Parse(src, left, right, map[string]*parse.Tree{})/;
s/report(\&c,/report(c,/' tests/stdlib/template-parse.gown > "$base/main.go"
go run "$base/main.go" > "$base/template-parse.expected"
test "$(wc -l < "$base/template-parse.expected")" -eq 2780
"$GOWN" emit-llvm tests/stdlib/template-parse.gown > "$base/template-parse.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/template-parse.ll" -o "$base/template-parse-$level"
    "$base/template-parse-$level" > "$base/template-parse-$level.txt"
    cmp "$base/template-parse.expected" "$base/template-parse-$level.txt"
    wc -l "$base/template-parse-$level.txt"
done
```

## Reproduce the text scanner comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/text-scanner.gown) covers 95 number inputs in four modes, 12 mixed inputs under all 256 combinations of the mode bits and two extra whitespace settings, every possible leading byte and long tokens with and without a leading byte order mark. Use the Go error callback to record the latest message. Compare lookahead, token kind and name, start and end positions, raw bytes, error count and message. Both builds matched 23,911 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/scanner
mkdir -p "$base"
sed 's/b \&mut bytes.Buffer/b *bytes.Buffer/;s/\&string/string/g;s/\&mut b/b/g;
s/s.Init(b)/s.Init(b); last := ""; s.Error = func(_ *scanner.Scanner, msg string) { last = msg }/;
s/s.LastError/last/g;s/s.Mode = mode/s.Mode = uint(mode)/;s/s.Whitespace = spaces/s.Whitespace = uint64(spaces)/;
s/s.TokenBytes()/[]byte(s.TokenText())/;s/b.WriteByte(i)/b.WriteByte(byte(i))/' tests/stdlib/text-scanner.gown > "$base/main.go"
go run "$base/main.go" > "$base/scanner.expected"
test "$(wc -l < "$base/scanner.expected")" -eq 23911
"$GOWN" emit-llvm tests/stdlib/text-scanner.gown > "$base/scanner.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/scanner.ll" -o "$base/scanner-$level"
    "$base/scanner-$level" > "$base/scanner-$level.txt"
    cmp "$base/scanner.expected" "$base/scanner-$level.txt"
    wc -l "$base/scanner-$level.txt"
done
```

## Reproduce the tab writer comparison

Use [the comparison setup](#reproduce-the-division-comparison). [The driver](../tests/stdlib/tabwriter.gown) covers 27 text and binary inputs with all 64 flag combinations and six layouts. Write each input in a single chunk and byte by byte. Compare output size before Flush, success and final bytes. Both builds matched 20,736 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/tabwriter
mkdir -p "$base"
sed 's/\&\[/[/g;s/\&mut /\&/g;s/ padding, padchar, flags)/ padding, byte(padchar), uint(flags))/' tests/stdlib/tabwriter.gown > "$base/tabwriter.go"
go run "$base/tabwriter.go" > "$base/tabwriter.expected"
test "$(wc -l < "$base/tabwriter.expected")" -eq 20736
"$GOWN" emit-llvm tests/stdlib/tabwriter.gown > "$base/tabwriter.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/tabwriter.ll" -o "$base/tabwriter-$level"
    "$base/tabwriter-$level" > "$base/tabwriter-$level.txt"
    cmp "$base/tabwriter.expected" "$base/tabwriter-$level.txt"
    wc -l "$base/tabwriter-$level.txt"
done
```

## Reproduce the canonical JSON comparison

Use [the comparison setup](#reproduce-the-division-comparison). [The driver](../tests/stdlib/jsontext-canonical.gown) covers all 2,048 binary64 exponent patterns, both signs and 16 significands at both formatting widths. Seven more numeric cases check nonfinite values and exponent boundaries. The 1,306 document cases check object sorting, strings, numbers, repeated canonicalization and errors. Both native builds matched 66,849 Go lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/jsontext-canonical
mkdir -p "$base"
sed 's/\&string/string/g' tests/stdlib/jsontext-canonical.gown > "$base/jsontext-canonical.go"
go run "$base/jsontext-canonical.go" > "$base/jsontext-canonical.expected"
test "$(wc -l < "$base/jsontext-canonical.expected")" -eq 66849
"$GOWN" emit-llvm tests/stdlib/jsontext-canonical.gown > "$base/jsontext-canonical.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/jsontext-canonical.ll" -o "$base/jsontext-canonical-$level"
    "$base/jsontext-canonical-$level" > "$base/jsontext-canonical-$level.txt"
    cmp "$base/jsontext-canonical.expected" "$base/jsontext-canonical-$level.txt"
    wc -l "$base/jsontext-canonical-$level.txt"
done
```

## Reproduce the JSON value comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/jsontext-value.gown) checks all 65,536 byte pairs in strings, 36 inputs with four wrappers and 225 object name pairs in the same and nested objects. Each line compares the initial kind, validity, appended result, three formatting methods, errors and unmodified original. Both native builds matched 66,130 Go lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/jsontext-value
mkdir -p "$base"
sed 's/\&string/string/g;s/\&\[/[/g;s/v.Kind()/int(v.Kind())/;s/src\[1\] = a/src[1] = byte(a)/;s/src\[2\] = b/src[2] = byte(b)/' tests/stdlib/jsontext-value.gown > "$base/jsontext-value.go"
go run "$base/jsontext-value.go" > "$base/jsontext-value.expected"
test "$(wc -l < "$base/jsontext-value.expected")" -eq 66130
"$GOWN" emit-llvm tests/stdlib/jsontext-value.gown > "$base/jsontext-value.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/jsontext-value.ll" -o "$base/jsontext-value-$level"
    "$base/jsontext-value-$level" > "$base/jsontext-value-$level.txt"
    cmp "$base/jsontext-value.expected" "$base/jsontext-value-$level.txt"
    wc -l "$base/jsontext-value-$level.txt"
done
```

## Reproduce the JSON string comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/jsontext-quote.gown) quotes and decodes every two-byte input, every four-digit UTF-16 escape and every byte prefix of 18 boundary cases. It compares appended bytes, success, unexpected EOF and a round trip for each result. Both native builds matched 131,282 Go lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/jsontext-quote
mkdir -p "$base"
sed 's/\&\[/[/g;s/src\[1\] = a/src[1] = byte(a)/;s/src\[2\] = b/src[2] = byte(b)/' tests/stdlib/jsontext-quote.gown > "$base/jsontext-quote.go"
go run "$base/jsontext-quote.go" > "$base/jsontext-quote.expected"
test "$(wc -l < "$base/jsontext-quote.expected")" -eq 131282
"$GOWN" emit-llvm tests/stdlib/jsontext-quote.gown > "$base/jsontext-quote.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/jsontext-quote.ll" -o "$base/jsontext-quote-$level"
    "$base/jsontext-quote-$level" > "$base/jsontext-quote-$level.txt"
    cmp "$base/jsontext-quote.expected" "$base/jsontext-quote-$level.txt"
    wc -l "$base/jsontext-quote-$level.txt"
done
```

## Reproduce the template escaping comparison

Use [the comparison setup](#reproduce-the-division-comparison). [The driver](../tests/stdlib/template-escape.gown) compares the HTML and JavaScript writers in both packages on all 65,536 byte pairs. It scans U+0000 through U+10FFFF in 4,352 blocks of 256 code points, encoding surrogate values as U+FFFD. Another 144 pairs of strings check both single and variadic calls. Output is hexadecimal so malformed bytes remain visible. Each native build matched 70,032 Go lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/template-escape
mkdir -p "$base"
sed 's/\&string/string/g;s/\&\[/[/g;s/\&mut /\&/g;s/p\[0\] = i/p[0] = byte(i)/;s/p\[1\] = j/p[1] = byte(j)/;s/EncodeRune(\&p\[pos:\], r)/EncodeRune(p[pos:], rune(r))/' tests/stdlib/template-escape.gown > "$base/template-escape.go"
go run "$base/template-escape.go" > "$base/template-escape.expected"
test "$(wc -l < "$base/template-escape.expected")" -eq 70032
"$GOWN" emit-llvm tests/stdlib/template-escape.gown > "$base/template-escape.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/template-escape.ll" -o "$base/template-escape-$level"
    "$base/template-escape-$level" > "$base/template-escape-$level.txt"
    cmp "$base/template-escape.expected" "$base/template-escape-$level.txt"
    wc -l "$base/template-escape-$level.txt"
done
```

## Reproduce the regular expression replacement comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/regexp-replace.gown) exercises 24 patterns, 26 templates, 12 strings and one byte input with invalid UTF-8. Each pattern also prints a line for names and pattern text. Run both priority modes. Each native build matched 16,272 Go lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/regexp-replace
mkdir -p "$base"
sed 's/\&string/string/g;s/\&regexp.Regexp/*regexp.Regexp/g;s/\&\[/[/g' tests/stdlib/regexp-replace.gown > "$base/regexp-replace.go"
go run "$base/regexp-replace.go" > "$base/regexp-replace.expected"
test "$(wc -l < "$base/regexp-replace.expected")" -eq 16272
"$GOWN" emit-llvm tests/stdlib/regexp-replace.gown > "$base/regexp-replace.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/regexp-replace.ll" -o "$base/regexp-replace-$level"
    "$base/regexp-replace-$level" > "$base/regexp-replace-$level.txt"
    cmp "$base/regexp-replace.expected" "$base/regexp-replace-$level.txt"
    wc -l "$base/regexp-replace-$level.txt"
done
```

## Reproduce the regular expression capture comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/regexp-captures.gown) compares all eight submatch methods on 50 patterns, 25 strings and one malformed byte input in both priority modes with five limits. It emits offsets and hex-encoded contents for each complete match and every capture. The nullable-star regression uses `(a*?)*` in longest mode. Each native build matched 13,000 Go lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/regexp-captures
mkdir -p "$base"
sed 's/\&string/string/g;s/\&regexp.Regexp/*regexp.Regexp/g;s/\&\[/[/g' tests/stdlib/regexp-captures.gown > "$base/regexp-captures.go"
go run "$base/regexp-captures.go" > "$base/regexp-captures.expected"
test "$(wc -l < "$base/regexp-captures.expected")" -eq 13000
"$GOWN" emit-llvm tests/stdlib/regexp-captures.gown > "$base/regexp-captures.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/regexp-captures.ll" -o "$base/regexp-captures-$level"
    "$base/regexp-captures-$level" > "$base/regexp-captures-$level.txt"
    cmp "$base/regexp-captures.expected" "$base/regexp-captures-$level.txt"
    wc -l "$base/regexp-captures-$level.txt"
done
```

## Reproduce the regular expression search comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/regexp-find.gown) checks 50 patterns against 25 text inputs and one malformed byte sequence in both priority modes with five limits. It compares the first and all match positions, matched bytes, matched strings and split pieces. Strings and bytes use hex to preserve empty fields and controls. Each native build matched all 13,000 lines. For Go, convert the borrowed expression to a pointer and remove the slice and string loan markers.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/regexp-find
mkdir -p "$base"
sed 's/\&string/string/g;s/\&regexp.Regexp/*regexp.Regexp/g;s/\&\[/[/g' tests/stdlib/regexp-find.gown > "$base/regexp-find.go"
go run "$base/regexp-find.go" > "$base/regexp-find.expected"
test "$(wc -l < "$base/regexp-find.expected")" -eq 13000
"$GOWN" emit-llvm tests/stdlib/regexp-find.gown > "$base/regexp-find.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/regexp-find.ll" -o "$base/regexp-find-$level"
    "$base/regexp-find-$level" > "$base/regexp-find-$level.txt"
    cmp "$base/regexp-find.expected" "$base/regexp-find-$level.txt"
    wc -l "$base/regexp-find-$level.txt"
done
```

## Reproduce the pattern matching comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/regexp-match.gown) compiles 90 valid and 23 invalid patterns. For each valid pattern it checks the capture count, original expression, string and byte matches for 729 input pairs, and a byte slice with NUL and invalid UTF-8. Both native builds matched 65,813 Go lines. The invalid patterns compare error presence. Exact error messages and unsupported extensions have separate coverage.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/regexp-match
mkdir -p "$base"
sed 's/\&string/string/g;s/\&\[\]string/[]string/g' tests/stdlib/regexp-match.gown > "$base/regexp-match.go"
go run "$base/regexp-match.go" > "$base/regexp-match.expected"
test "$(wc -l < "$base/regexp-match.expected")" -eq 65813
"$GOWN" emit-llvm tests/stdlib/regexp-match.gown > "$base/regexp-match.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/regexp-match.ll" -o "$base/regexp-match-$level"
    "$base/regexp-match-$level" > "$base/regexp-match-$level.txt"
    cmp "$base/regexp-match.expected" "$base/regexp-match-$level.txt"
    wc -l "$base/regexp-match-$level.txt"
done
```

## Reproduce the regular expression comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/regexp.gown) pairs 22 literal fragments, covers 16,903 pairs of adjacent runes and tests ten character sets with 269 probes each. It compares the quoted bytes, word classification, context bits, each of the six assertions, and both rune matching methods. Each native build matched all 121,495 Go lines. Convert the Gown integers to Go runes and uint32 arguments for the comparison.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/regexp
mkdir -p "$base"
sed 's/\&string/string/g;s/\[\]int/[]rune/g;s/Arg: flags/Arg: uint32(flags)/;s/Arg: mask/Arg: uint32(mask)/;s/IsWordChar(a)/IsWordChar(rune(a))/;s/IsWordChar(b)/IsWordChar(rune(b))/;s/(a, b))/(rune(a), rune(b)))/;s/OpContext(a, b)/OpContext(rune(a), rune(b))/;s/MatchRune(r)/MatchRune(rune(r))/;s/MatchRunePos(r)/MatchRunePos(rune(r))/' tests/stdlib/regexp.gown > "$base/regexp.go"
go run "$base/regexp.go" > "$base/regexp.expected"
test "$(wc -l < "$base/regexp.expected")" -eq 121495
"$GOWN" emit-llvm tests/stdlib/regexp.gown > "$base/regexp.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/regexp.ll" -o "$base/regexp-$level"
    "$base/regexp-$level" > "$base/regexp-$level.txt"
    cmp "$base/regexp.expected" "$base/regexp-$level.txt"
    wc -l "$base/regexp-$level.txt"
done
```

## Reproduce the CSV batch comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [batch driver](../tests/stdlib/csv-batch.gown) uses the same input pairs and reader settings as the [reader comparison](#reproduce-the-csv-reader-comparison) and varies CRLF output. Each build matched all 24,576 Go results, covering error identities, record counts, raw offsets, write status and the encoded bytes. In Go the input constructor returns a pointer, the output buffer needs an address and delimiter fields use runes.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/csv-batch
mkdir -p "$base"
sed 's/\&string/string/g;s/\&mut input/input/g;s/\&mut out/\&out/g;s/w.Comma = comma/w.Comma = rune(comma)/;s/r.Comma = comma/r.Comma = rune(comma)/;s/r.Comment = comment/r.Comment = rune(comment)/' tests/stdlib/csv-batch.gown > "$base/csv-batch.go"
go run "$base/csv-batch.go" > "$base/csv-batch.expected"
test "$(wc -l < "$base/csv-batch.expected")" -eq 24576
"$GOWN" emit-llvm tests/stdlib/csv-batch.gown > "$base/csv-batch.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/csv-batch.ll" -o "$base/csv-batch-$level"
    "$base/csv-batch-$level" > "$base/csv-batch-$level.txt"
    cmp "$base/csv-batch.expected" "$base/csv-batch-$level.txt"
    wc -l "$base/csv-batch-$level.txt"
done
```

## Reproduce the CSV reader comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/csv-reader.gown) combines 32 input fragments in pairs with three delimiter, comment and width settings, then toggles both space trimming and lazy quoting. Across 12,288 input configurations it checks record length, learned width, raw offsets, end of file, the three error causes, field positions and field bytes. Each build matched all 54,818 Go lines. Go's buffer constructor already returns a pointer. Drop the Gown borrow annotations and convert the two rune fields.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/csv-reader
mkdir -p "$base"
sed 's/\&string/string/g;s/\&mut //g;s/r.Comma = comma/r.Comma = rune(comma)/;s/r.Comment = comment/r.Comment = rune(comment)/' tests/stdlib/csv-reader.gown > "$base/csv-reader.go"
go run "$base/csv-reader.go" > "$base/csv-reader.expected"
test "$(wc -l < "$base/csv-reader.expected")" -eq 54818
"$GOWN" emit-llvm tests/stdlib/csv-reader.gown > "$base/csv-reader.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/csv-reader.ll" -o "$base/csv-reader-$level"
    "$base/csv-reader-$level" > "$base/csv-reader-$level.txt"
    cmp "$base/csv-reader.expected" "$base/csv-reader-$level.txt"
    wc -l "$base/csv-reader-$level.txt"
done
```

## Reproduce the CSV writer comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/csv-writer.gown) combines two fields from 20 choices with a final empty field, 16 delimiters including invalid values and both line-ending policies. It checks the immediate error, the stored error after flushing and every emitted byte. Retain the address of the Go buffer and convert Comma to a rune. Each native build matched all 12,800 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/csv-writer
mkdir -p "$base"
sed 's/\&string/string/g;s/\&mut /\&/g;s/w.Comma = comma/w.Comma = rune(comma)/' tests/stdlib/csv-writer.gown > "$base/csv-writer.go"
go run "$base/csv-writer.go" > "$base/csv-writer.expected"
test "$(wc -l < "$base/csv-writer.expected")" -eq 12800
"$GOWN" emit-llvm tests/stdlib/csv-writer.gown > "$base/csv-writer.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/csv-writer.ll" -o "$base/csv-writer-$level"
    "$base/csv-writer-$level" > "$base/csv-writer-$level.txt"
    cmp "$base/csv-writer.expected" "$base/csv-writer-$level.txt"
    wc -l "$base/csv-writer-$level.txt"
done
```

## Reproduce the JSON formatting comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/json-indent.gown) runs 59,130 inputs through Compact, Indent and HTMLEscape. It records success flags and the hexadecimal contents of each buffer including an existing prefix. A second set checks 2,048 MarshalIndent results with eight prefixes, eight indent strings, eight field values and four list lengths. The two native builds each matched all 61,178 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/json-indent
mkdir -p "$base"
sed 's/\&string/string/g;s/\&\[\]byte/[]byte/g;s/copy(\&mut /copy(/g;s/\&mut /\&/g' tests/stdlib/json-indent.gown > "$base/json-indent.go"
go run "$base/json-indent.go" > "$base/json-indent.expected"
test "$(wc -l < "$base/json-indent.expected")" -eq 61178
"$GOWN" emit-llvm tests/stdlib/json-indent.gown > "$base/json-indent.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/json-indent.ll" -o "$base/json-indent-$level"
    "$base/json-indent-$level" > "$base/json-indent-$level.txt"
    cmp "$base/json-indent.expected" "$base/json-indent-$level.txt"
    wc -l "$base/json-indent-$level.txt"
done
```

## Reproduce the JSON validation comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/json-valid.gown) checks complete strings, every proper prefix, all 256 substitutions at each position, every two-byte sequence and six depths each for arrays and objects. Convert only the borrow annotations. Each build matches 184,595 lines from the pinned Go toolchain.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/json-valid
mkdir -p "$base"
sed 's/\&string/string/g;s/\&mut //g' tests/stdlib/json-valid.gown > "$base/json-valid.go"
go run "$base/json-valid.go" > "$base/json-valid.expected"
test "$(wc -l < "$base/json-valid.expected")" -eq 184595
"$GOWN" emit-llvm tests/stdlib/json-valid.gown > "$base/json-valid.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/json-valid.ll" -o "$base/json-valid-$level"
    "$base/json-valid-$level" > "$base/json-valid-$level.txt"
    cmp "$base/json-valid.expected" "$base/json-valid-$level.txt"
    wc -l "$base/json-valid-$level.txt"
done
```

## Reproduce the XML element comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [value driver](../tests/stdlib/xml-tokens.gown) combines five namespaces with five local names and zero through 32 attributes. Replace the source before inspecting the copy and the matching end element. Check all 256 first instruction bytes and signed line numbers from -128 through 127. The Go conversion removes Gown borrow markers. Both native builds matched 29,643 Go lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/xml-tokens
mkdir -p "$base"
sed 's/\&//g' tests/stdlib/xml-tokens.gown > "$base/xml-tokens.go"
go run "$base/xml-tokens.go" > "$base/xml-tokens.expected"
test "$(wc -l < "$base/xml-tokens.expected")" -eq 29643
"$GOWN" emit-llvm tests/stdlib/xml-tokens.gown > "$base/xml-tokens.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/xml-tokens.ll" -o "$base/xml-tokens-$level"
    "$base/xml-tokens-$level" > "$base/xml-tokens-$level.txt"
    cmp "$base/xml-tokens.expected" "$base/xml-tokens-$level.txt"
    wc -l "$base/xml-tokens-$level.txt"
done
```

## Reproduce the XML text comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/xml-escape.gown) covers all 65,536 two-byte sequences. It also groups the code points from 0 through 0x10FFFF into 8,704 runs of 128, using utf8.AppendRune in both languages. Surrogate values become U+FFFD during encoding. Compare the result status, write count, byte count and escaped data. Both Gown builds matched all 74,240 output lines from Go.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/xml-escape
mkdir -p "$base"
sed -e 's/\&mut Trace/*Trace/g' -e 's/\&mut /\&/g' -e 's/\&\[\]byte/[]byte/g' -e 's/AppendRune(group, i)/AppendRune(group, rune(i))/' tests/stdlib/xml-escape.gown > "$base/xml-escape.go"
go run "$base/xml-escape.go" > "$base/xml-escape.expected"
test "$(wc -l < "$base/xml-escape.expected")" -eq 74240
"$GOWN" emit-llvm tests/stdlib/xml-escape.gown > "$base/xml-escape.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/xml-escape.ll" -o "$base/xml-escape-$level"
    "$base/xml-escape-$level" > "$base/xml-escape-$level.txt"
    cmp "$base/xml-escape.expected" "$base/xml-escape-$level.txt"
    wc -l "$base/xml-escape-$level.txt"
done
```

## Reproduce the hexadecimal stream comparison

Vary the upstream read size from 1 through 16 bytes and the destination length from 1 through 8. The [probe](../tests/stdlib/hexstream.gown) covers five inputs, including an empty stream, a short final pair and invalid digits. All 640 combinations matched Go 1.27.5 at both optimization levels. Compare 3,166 lines of counts, hexadecimal output and terminal errors with the same project-local environment used above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's|"encoding/hex"|"encoding/hex"; "fmt"|' -e 's/println(/fmt.Println(/g' -e 's/src &mut Source/src *Source/' -e 's/\&mut src/\&src/' -e 's/\&mut //g' -e 's/input \&\[\]byte/input []byte/' tests/stdlib/hexstream.gown > "$base/hexstream.go"
go run "$base/hexstream.go" > "$base/hexstream.expected"
! grep -q 'timeout' "$base/hexstream.expected"
"$GOWN" emit-llvm tests/stdlib/hexstream.gown > "$base/hexstream.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/hexstream.ll" -o "$base/hexstream-$level"
    "$base/hexstream-$level" > "$base/hexstream-$level.txt"
    cmp "$base/hexstream.expected" "$base/hexstream-$level.txt"
    wc -l "$base/hexstream-$level.txt"
done
```

## Reproduce the ASCII85 stream comparison

The [stream probe](../tests/stdlib/ascii85stream.gown) varies input length across 16 sizes and tests 13 block sizes, including the 816-byte encoder boundary. For each pair compare the encoded stream and the hexadecimal representation of the restored data. All 416 lines matched Go 1.27.5 at both optimization levels on Apple silicon.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's|"encoding/hex"|"encoding/hex"; "fmt"|' -e 's/println(/fmt.Println(/g' -e 's/\&mut sink/\&sink/g' -e 's/\&mut output/\&output/' -e 's/\&mut //g' -e 's/count != len(input)/count != int64(len(input))/' tests/stdlib/ascii85stream.gown > "$base/ascii85stream.go"
go run "$base/ascii85stream.go" > "$base/ascii85stream.expected"
test "$(wc -l < "$base/ascii85stream.expected")" -eq 416
"$GOWN" emit-llvm tests/stdlib/ascii85stream.gown > "$base/ascii85stream.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/ascii85stream.ll" -o "$base/ascii85stream-$level"
    "$base/ascii85stream-$level" > "$base/ascii85stream-$level.txt"
    cmp "$base/ascii85stream.expected" "$base/ascii85stream-$level.txt"
    wc -l "$base/ascii85stream-$level.txt"
done
```

## Reproduce the Base32 and Base64 stream comparison

The [block stream probe](../tests/stdlib/blockstream.gown) compares counts, decoded bytes and error timing with Go 1.27.5. Fourteen valid and invalid inputs, 18 source chunk sizes and 12 output sizes give 3,024 read cases. Six encodings, 16 input lengths and ten write sizes give 960 final encodings. Both optimization levels matched all 16,646 lines on Apple silicon. Use the same local Go environment as for the other probes.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's|"encoding/hex"|"encoding/hex"; "fmt"|' -e 's/println(/fmt.Println(/g' -e 's/src &mut Source/src *Source/' -e 's/\&mut src/\&src/g' -e 's/\&mut sink/\&sink/g' -e 's/\&mut //g' -e 's/\&string/string/g' -e 's/\&\[\]byte/[]byte/g' tests/stdlib/blockstream.gown > "$base/blockstream.go"
go run "$base/blockstream.go" > "$base/blockstream.expected"
test "$(wc -l < "$base/blockstream.expected")" -eq 16646
"$GOWN" emit-llvm tests/stdlib/blockstream.gown > "$base/blockstream.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/blockstream.ll" -o "$base/blockstream-$level"
    "$base/blockstream-$level" > "$base/blockstream-$level.txt"
    cmp "$base/blockstream.expected" "$base/blockstream-$level.txt"
    wc -l "$base/blockstream-$level.txt"
done
```

## Reproduce the sorting and heap comparison

The [ordering probe](../tests/stdlib/heap.gown) attaches the insertion index to each key. It compares the result of Sort, then reverses the order, performs a stable sort and exercises all five heap operations. The 27 sizes and five input shapes include empty, sorted, descending and duplicate-heavy cases. The comparison preserves the indices to detect changes in tie ordering. The two native runs matched Go 1.27.5 on 36,225 lines each. Only Stable promises to preserve ties. Use the project-local Go environment as above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's|"sort"|"sort"; "fmt"|' -e 's/println(/fmt.Println(/g' -e 's/q \&mut Queue/q *Queue/g' -e 's/q \&Queue/q *Queue/g' -e 's/\&mut q\([,)]\)/\&q\1/g' -e 's/\&mut //g' -e 's/\&\[\]int/[]int/g' -e 's/Push(x int) {/Push(v any) { x := v.(int)/' -e 's/Pop() int {/Pop() any {/' tests/stdlib/heap.gown > "$base/heap.go"
go run "$base/heap.go" > "$base/heap.expected"
test "$(wc -l < "$base/heap.expected")" -eq 36225
"$GOWN" emit-llvm tests/stdlib/heap.gown > "$base/heap.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/heap.ll" -o "$base/heap-$level"
    "$base/heap-$level" > "$base/heap-$level.txt"
    cmp "$base/heap.expected" "$base/heap-$level.txt"
    wc -l "$base/heap-$level.txt"
done
```

## Reproduce the list and ring comparison

The [container probe](../tests/stdlib/containers.gown) compares both list traversal directions after insertions, moves and removal for 40 sizes. It also tests 780 combinations of ring size and split point. Assign the result of each Go cursor movement. Gown moves its owned cursor in place. At both native optimization levels all 46,560 lines matched Go 1.27.5. Use the project-local Go environment as above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's|"container/ring"|"container/ring"; "fmt"|' -e 's/println(/fmt.Println(/g' -e 's/show(value int)/show(value any)/' -e 's/l \&list.List/l *list.List/' -e 's/e.Valid(l)/e != nil/g' -e 's/value, _ := e.Value(l)/value := e.Value/g' -e 's/e.Next(l)/e.Next()/g' -e 's/e.Prev(l)/e.Prev()/g' -e 's/r\.Next()/r = r.Next()/' -e 's/r\.Prev()/r = r.Prev()/' -e 's/r\.Move(/r = r.Move(/' -e 's/part.Next()/part = part.Next()/' tests/stdlib/containers.gown > "$base/containers.go"
go run "$base/containers.go" > "$base/containers.expected"
test "$(wc -l < "$base/containers.expected")" -eq 46560
"$GOWN" emit-llvm tests/stdlib/containers.gown > "$base/containers.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/containers.ll" -o "$base/containers-$level"
    "$base/containers-$level" > "$base/containers-$level.txt"
    cmp "$base/containers.expected" "$base/containers-$level.txt"
    wc -l "$base/containers-$level.txt"
done
```

## Reproduce the slice edit comparison

The [comparison program](../tests/stdlib/slice-edits.gown) covers 13 lengths, five amounts of spare capacity, every valid range and five replacement lengths. It also exercises both forms of compaction, filtering, clipping, growing, concatenation and repetition. Compare contents and the promised capacity bounds. Go can reserve additional space after growth. At both optimization levels 126,875 lines matched. Use the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/import "slices"/import ("slices"; "fmt")/' -e 's/println(/fmt.Println(/g' tests/stdlib/slice-edits.gown > "$base/slice-edits.go"
go run "$base/slice-edits.go" > "$base/slice-edits.expected"
test "$(wc -l < "$base/slice-edits.expected")" -eq 126875
"$GOWN" emit-llvm tests/stdlib/slice-edits.gown > "$base/slice-edits.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/slice-edits.ll" -o "$base/slice-edits-$level"
    "$base/slice-edits-$level" > "$base/slice-edits-$level.txt"
    cmp "$base/slice-edits.expected" "$base/slice-edits-$level.txt"
    wc -l "$base/slice-edits-$level.txt"
done
```

## Reproduce the iteration comparison

The [iteration probe](../tests/stdlib/iterations.gown) tests 100 input sizes, negative and positive integer keys, computed text keys and twelve chunk sizes per input. Compare per-key lookups and order-independent sums for maps. Check the exact indices and elements for backward traversal and both ends of each clipped chunk. The two native outputs each matched all 83,324 lines of Go output. Run with the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"slices"/"slices"; "fmt"/' -e 's/key \&string/key string/' -e 's/\&mut //g' -e 's/println(/fmt.Println(/g' tests/stdlib/iterations.gown > "$base/iterations.go"
go run "$base/iterations.go" > "$base/iterations.expected"
test "$(wc -l < "$base/iterations.expected")" -eq 83324
"$GOWN" emit-llvm tests/stdlib/iterations.gown > "$base/iterations.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/iterations.ll" -o "$base/iterations-$level"
    "$base/iterations-$level" > "$base/iterations-$level.txt"
    cmp "$base/iterations.expected" "$base/iterations-$level.txt"
    wc -l "$base/iterations-$level.txt"
done
```

## Reproduce the sequence consumer comparison

The [comparison program](../tests/stdlib/consumers.gown) checks 128 input lengths. It collects integers, appends to a prefix and sorts integers, bytes, text keys and values. Equal ranks exercise stable order. Sort map output before comparison. Both optimization levels matched all 65,024 Go output lines. Use the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"slices"/"slices"; "fmt"/' -e 's/println(/fmt.Println(/g' tests/stdlib/consumers.gown > "$base/consumers.go"
go run "$base/consumers.go" > "$base/consumers.expected"
test "$(wc -l < "$base/consumers.expected")" -eq 65024
"$GOWN" emit-llvm tests/stdlib/consumers.gown > "$base/consumers.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/consumers.ll" -o "$base/consumers-$level"
    "$base/consumers-$level" > "$base/consumers-$level.txt"
    cmp "$base/consumers.expected" "$base/consumers-$level.txt"
    wc -l "$base/consumers-$level.txt"
done
```

## Reproduce the NopCloser comparison

With [the comparison setup](#reproduce-the-division-comparison), compare both constructors on [512 input sizes](../tests/stdlib/nop-closer.gown). Both builds matched 2,560 lines of read counts, status checks, final positions and copied contents.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&mut src/src/g' -e 's/\&mut block/block/g' -e 's/\&mut plain/plain/g' -e 's/\&mut stream/stream/g' -e 's/\&mut /\&/g' tests/stdlib/nop-closer.gown > "$base/nop-closer.go"
go run "$base/nop-closer.go" > "$base/nop-closer.expected"
test "$(wc -l < "$base/nop-closer.expected")" -eq 2560
"$GOWN" emit-llvm tests/stdlib/nop-closer.gown > "$base/nop-closer.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/nop-closer.ll" -o "$base/nop-closer-$level"
    "$base/nop-closer-$level" > "$base/nop-closer-$level.txt"
    cmp "$base/nop-closer.expected" "$base/nop-closer-$level.txt"
    wc -l "$base/nop-closer-$level.txt"
done
```

## Reproduce the offset writer comparison

Use [the comparison setup](#reproduce-the-division-comparison) and [the trace writer](../tests/stdlib/offset.gown) with 16 bases, seven seek origins and 25 deltas. Both builds matched 15,456 lines. The Go conversion changes only the receiver, borrowed payload and pointer argument.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&mut Trace/*Trace/g' -e 's/\&mut t/\&t/g' -e 's/\&\[\]byte/[]byte/g' tests/stdlib/offset.gown > "$base/offset.go"
go run "$base/offset.go" > "$base/offset.expected"
test "$(wc -l < "$base/offset.expected")" -eq 15456
"$GOWN" emit-llvm tests/stdlib/offset.gown > "$base/offset.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/offset.ll" -o "$base/offset-$level"
    "$base/offset-$level" > "$base/offset-$level.txt"
    cmp "$base/offset.expected" "$base/offset-$level.txt"
    wc -l "$base/offset-$level.txt"
done
```

## Reproduce the discard comparison

Use [the comparison setup](#reproduce-the-division-comparison) with [512 input lengths](../tests/stdlib/discard.gown). Both builds matched 2,048 lines for empty and nonempty transfers, final errors, direct writes and formatted output. The Go driver changes only receiver, slice and pointer syntax.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&mut Source/*Source/g' -e 's/\&mut \[\]byte/[]byte/g' -e 's/\&mut a/\&a/g' tests/stdlib/discard.gown > "$base/discard.go"
go run "$base/discard.go" > "$base/discard.expected"
test "$(wc -l < "$base/discard.expected")" -eq 2048
"$GOWN" emit-llvm tests/stdlib/discard.gown > "$base/discard.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/discard.ll" -o "$base/discard-$level"
    "$base/discard-$level" > "$base/discard-$level.txt"
    cmp "$base/discard.expected" "$base/discard-$level.txt"
    wc -l "$base/discard-$level.txt"
done
```

## Reproduce the buffered split comparison

Use [the comparison setup](#reproduce-the-division-comparison) for [the four split functions](../tests/stdlib/split-funcs.gown). Test all 256 leading bytes with zero through five input bytes and all nonempty subranges of a mixed stream. Skip empty unfinished calls to ScanBytes and ScanRunes outside the Go contract. Both builds matched 32,410 output lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&\[\]byte/[]byte/g' -e 's/block\[0\] = i/block[0] = byte(i)/' tests/stdlib/split-funcs.gown > "$base/split-funcs.go"
go run "$base/split-funcs.go" > "$base/split-funcs.expected"
test "$(wc -l < "$base/split-funcs.expected")" -eq 32410
"$GOWN" emit-llvm tests/stdlib/split-funcs.gown > "$base/split-funcs.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/split-funcs.ll" -o "$base/split-funcs-$level"
    "$base/split-funcs-$level" > "$base/split-funcs-$level.txt"
    cmp "$base/split-funcs.expected" "$base/split-funcs-$level.txt"
    wc -l "$base/split-funcs-$level.txt"
done
```

## Reproduce the scanner selection comparison

The [streaming cases](../tests/stdlib/scanner-split.gown) cover every interval of a binary sample in byte, rune and word modes, line endings, and length limits on both sides of 65,536. Compare whether a retry succeeds and which bytes it returns. The 20,599 lines include the error state after the final scan. Only the shared slice spelling and reader argument change for Go.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut r/r/' tests/stdlib/scanner-split.gown > "$base/scanner-split.go"
go run "$base/scanner-split.go" > "$base/scanner-split.expected"
test "$(wc -l < "$base/scanner-split.expected")" -eq 20599
"$GOWN" emit-llvm tests/stdlib/scanner-split.gown > "$base/scanner-split.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/scanner-split.ll" -o "$base/scanner-split-$level"
    "$base/scanner-split-$level" > "$base/scanner-split-$level.txt"
    cmp "$base/scanner-split.expected" "$base/scanner-split-$level.txt"
    wc -l "$base/scanner-split-$level.txt"
done
```

## Reproduce the scanner buffer comparison

[Run all four modes](../tests/stdlib/scanner-buffer.gown) over 210 capacity and limit pairs plus three large cases. Compare the tokens, terminal state and remaining bytes after the scanner's last use. The Gown program borrows the reader exclusively, so inspect its position only after that use. Both optimization levels must match all 25,919 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut r/r/' tests/stdlib/scanner-buffer.gown > "$base/scanner-buffer.go"
go run "$base/scanner-buffer.go" > "$base/scanner-buffer.expected"
test "$(wc -l < "$base/scanner-buffer.expected")" -eq 25919
"$GOWN" emit-llvm tests/stdlib/scanner-buffer.gown > "$base/scanner-buffer.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/scanner-buffer.ll" -o "$base/scanner-buffer-$level"
    "$base/scanner-buffer-$level" > "$base/scanner-buffer-$level.txt"
    cmp "$base/scanner-buffer.expected" "$base/scanner-buffer-$level.txt"
    wc -l "$base/scanner-buffer-$level.txt"
done
```

## Reproduce the buffered writer comparison

[The trace](../tests/stdlib/buffered-writer.gown) records read and write results, flushes, buffer occupancy, requested write sizes and accumulated output across 546 cases. The sink implements only Write. Use Go pointer receivers, reader arguments and rune conversion in the reference. Both levels match 6,493 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut Sink/*Sink/' -e 's/\&mut dst/\&dst/' -e 's/\&mut r/r/' -e 's/WriteRune(code)/WriteRune(rune(code))/' tests/stdlib/buffered-writer.gown > "$base/buffered-writer.go"
go run "$base/buffered-writer.go" > "$base/buffered-writer.expected"
test "$(wc -l < "$base/buffered-writer.expected")" -eq 6493
"$GOWN" emit-llvm tests/stdlib/buffered-writer.gown > "$base/buffered-writer.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/buffered-writer.ll" -o "$base/buffered-writer-$level"
    "$base/buffered-writer-$level" > "$base/buffered-writer-$level.txt"
    cmp "$base/buffered-writer.expected" "$base/buffered-writer-$level.txt"
    wc -l "$base/buffered-writer-$level.txt"
done
```

## Reproduce the stream error comparison

Compare [25 error values](../tests/stdlib/stream-errors.gown) pairwise, directly, through a wrapper and after unwrapping it. The other lines check the new messages, empty and invalid read counts and three scans at each of 21 size limits. The Go translation changes receiver and borrow notation and sends printed errors to the same output stream. Both optimization levels must reproduce 706 lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut \[\]byte/[]byte/' -e 's/\&mut Idle/*Idle/' -e 's/\&mut src/\&src/' -e 's/\&mut r/r/' -e 's/println(/fmt.Println(/' tests/stdlib/stream-errors.gown > "$base/stream-errors.go"
go run "$base/stream-errors.go" > "$base/stream-errors.expected"
test "$(wc -l < "$base/stream-errors.expected")" -eq 706
"$GOWN" emit-llvm tests/stdlib/stream-errors.gown > "$base/stream-errors.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/stream-errors.ll" -o "$base/stream-errors-$level"
    "$base/stream-errors-$level" > "$base/stream-errors-$level.txt"
    cmp "$base/stream-errors.expected" "$base/stream-errors-$level.txt"
    wc -l "$base/stream-errors-$level.txt"
done
```

## Reproduce the buffered reader comparison

The [deterministic trace](../tests/stdlib/buffered-reader.gown) applies 70 mixed operations to each of 510 combinations of capacity and input length. Compare byte and rune values, error identities, undo, discard, remaining bytes, read-ahead and source position. The Go translation changes only borrow and pointer syntax. Each level must produce 77,389 matching lines.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut src/src/' -e 's/\&mut p/p/' tests/stdlib/buffered-reader.gown > "$base/buffered-reader.go"
go run "$base/buffered-reader.go" > "$base/buffered-reader.expected"
test "$(wc -l < "$base/buffered-reader.expected")" -eq 77389
"$GOWN" emit-llvm tests/stdlib/buffered-reader.gown > "$base/buffered-reader.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/buffered-reader.ll" -o "$base/buffered-reader-$level"
    "$base/buffered-reader-$level" > "$base/buffered-reader-$level.txt"
    cmp "$base/buffered-reader.expected" "$base/buffered-reader-$level.txt"
    wc -l "$base/buffered-reader-$level.txt"
done
```

## Reproduce the reader window comparison

Use the pinned Go installation and the same environment as the buffered reader comparison. Compare all 18,813 output lines from [the window probe](../tests/stdlib/reader-windows.gown) including every returned byte, prefix and status, final undo behavior and the number of unread bytes.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut src/src/' -e 's/\&mut p/p/' tests/stdlib/reader-windows.gown > "$base/reader-windows.go"
go run "$base/reader-windows.go" > "$base/reader-windows.expected"
test "$(wc -l < "$base/reader-windows.expected")" -eq 18813
"$GOWN" emit-llvm tests/stdlib/reader-windows.gown > "$base/reader-windows.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/reader-windows.ll" -o "$base/reader-windows-$level"
    "$base/reader-windows-$level" > "$base/reader-windows-$level.txt"
    cmp "$base/reader-windows.expected" "$base/reader-windows-$level.txt"
    wc -l "$base/reader-windows-$level.txt"
done
```

## Reproduce the owned reader comparison

Compare all 51,964 lines from [the owned reader probe](../tests/stdlib/reader-owned.gown) with the pinned Go installation. Cover binary input prefixes and suffixes, delimiter positions around refill boundaries, a split Unicode character, EOF, the remaining payload and byte counts for WriteTo and Copy.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut src/src/' -e 's/\&mut rest/\&rest/g' -e 's/\&mut b/b/g' -e 's/\&string/string/' tests/stdlib/reader-owned.gown > "$base/reader-owned.go"
go run "$base/reader-owned.go" > "$base/reader-owned.expected"
test "$(wc -l < "$base/reader-owned.expected")" -eq 51964
"$GOWN" emit-llvm tests/stdlib/reader-owned.gown > "$base/reader-owned.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/reader-owned.ll" -o "$base/reader-owned-$level"
    "$base/reader-owned-$level" > "$base/reader-owned-$level.txt"
    cmp "$base/reader-owned.expected" "$base/reader-owned-$level.txt"
    wc -l "$base/reader-owned-$level.txt"
done
```

## Reproduce the expansion comparison

Use [the comparison setup](#reproduce-the-division-comparison) and the [expansion driver](../tests/stdlib/expand.gown). Each of three positions has 20 choices. Test an unbraced name, a braced name and a name followed by another substitution. The callback surrounds its argument with angle brackets, exposing both shell-name boundaries and expansion order. Both Gown builds matched all 24,000 lines from Go.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/expand
mkdir -p "$base"
sed 's/\&string/string/g' tests/stdlib/expand.gown > "$base/expand.go"
go run "$base/expand.go" > "$base/expand.expected"
test "$(wc -l < "$base/expand.expected")" -eq 24000
"$GOWN" emit-llvm tests/stdlib/expand.gown > "$base/expand.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/expand.ll" -o "$base/expand-$level"
    "$base/expand-$level" > "$base/expand-$level.txt"
    cmp "$base/expand.expected" "$base/expand-$level.txt"
    wc -l "$base/expand-$level.txt"
done
```

## Reproduce the environment comparison

Use a POSIX shell and the pinned toolchain. Compare the 12 lines from [the environment probe](../tests/stdlib/environment.gown) with Go, including present empty and absent keys, a Unicode key and value, brace handling, and host paths. Use the same HOME and TMPDIR in each child. The [desktop tests](../tests/desktop.py) check Windows separately.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
unset GOWN_ABSENT
export GOWN_KEY=world GOWN_EMPTY="" XDG_CACHE_HOME="$PWD/$base/cache" XDG_CONFIG_HOME="$PWD/$base/config"
sed 's/\&string/string/g' tests/stdlib/environment.gown > "$base/environment.go"
go build -o "$base/environment-go" "$base/environment.go"
env GOWN_이름=값 "$base/environment-go" > "$base/environment.expected"
test "$(wc -l < "$base/environment.expected")" -eq 12
"$GOWN" emit-llvm tests/stdlib/environment.gown > "$base/environment.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/environment.ll" -o "$base/environment-$level"
    env GOWN_이름=값 "$base/environment-$level" > "$base/environment-$level.txt"
    cmp "$base/environment.expected" "$base/environment-$level.txt"
    wc -l "$base/environment-$level.txt"
done
```

## Reproduce the embedded file comparison

The matcher comparison used each sequence of one to four tokens from `a`, `b`, `π`, `?`, `*`, `[bπ]`, `[^a]` and `[a-π]`. For each of the 4,680 patterns, generate every one to four character name over `a`, `b` and `π`. Compare the [compiler matcher](../compiler/gownc/src/embed.rs) with Go `path.Match`. All 561,600 decisions agreed on this set. The [desktop tests](../tests/desktop.py) check directory traversal and the distinction between a matched name and a recursive descendant separately.

Use the pinned Go environment. The [program](../tests/pass/go-embedded.gown) should print only `ok`. Its directory, quoted name and wildcard select overlapping files. The checked table contains exactly two entries. Copy the fixture files into the isolated source directory and route the Go reference output to standard output.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
mkdir -p "$base/embed-data"
cp 'tests/pass/embed-data/a note.txt' tests/pass/embed-data/raw.bin "$base/embed-data/"
sed -e 's/import (/import ( "fmt";/' -e 's/println(/fmt.Println(/g' -e 's/\&bundle.FS/bundle.FS/' -e 's/\&string/string/' tests/pass/go-embedded.gown > "$base/embedded.go"
go run "$base/embedded.go" > "$base/embedded.expected"
test "$(cat "$base/embedded.expected")" = ok
"$GOWN" emit-llvm tests/pass/go-embedded.gown > "$base/embedded.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/embedded.ll" -o "$base/embedded-$level"
    "$base/embedded-$level" > "$base/embedded-$level.txt"
    cmp "$base/embedded.expected" "$base/embedded-$level.txt"
    wc -l "$base/embedded-$level.txt"
done
```

## Reproduce the embedded directory comparison

Two broader comparisons checked the same API. Generate every mask `(uint32(i) << 19) | 420` for `0 <= i < 8192` with name `hello.go`. The text from `fs.FormatDirEntry` and `entry.String()` matched Go's formatted entries on both builds. A second tree had 45 directories including the root, with 13 files per non-root directory. All 1,893 lines of directory names, formatted entries, modes and sizes for the 572 files and their parent directories matched Go at both levels.

Use the [pinned toolchain](#reproduce-the-division-comparison). The [directory program](../tests/pass/go-embed-dir.gown) expects the directory `a` before the file `a.b`. Its two children share one entry in the parent. Compare the names, sizes in bytes, modes, type bits, snapshots, formatted output and errors in Go and both Gown builds. Preserve LF endings for these inputs.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
mkdir -p "$base/dir-data/a"
cp tests/pass/dir-data/a.b "$base/dir-data/"
cp tests/pass/dir-data/a/*.txt "$base/dir-data/a/"
sed -e 's/import (/import ( "fmt";/' -e 's/println(/fmt.Println(/g' -e 's/\&fs.DirEntry/fs.DirEntry/' -e 's/\&string/string/' tests/pass/go-embed-dir.gown > "$base/embed-dir.go"
go run "$base/embed-dir.go" > "$base/embed-dir.expected"
test "$(cat "$base/embed-dir.expected")" = ok
"$GOWN" emit-llvm tests/pass/go-embed-dir.gown > "$base/embed-dir.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/embed-dir.ll" -o "$base/embed-dir-$level"
    "$base/embed-dir-$level" > "$base/embed-dir-$level.txt"
    cmp "$base/embed-dir.expected" "$base/embed-dir-$level.txt"
    wc -l "$base/embed-dir-$level.txt"
done
```

## Reproduce the embedded handle comparison

The [handle program](../tests/pass/go-embed-open.gown) reads an embedded file before and after seeking, requests partial data, checks both kinds of handles and exercises the direct `io/fs` helpers. The Go adapter asserts the optional interfaces exposed by the returned file. Gown borrows the concrete handle. Use the [pinned toolchain](#reproduce-the-division-comparison).

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
mkdir -p "$base/dir-data/a"
cp tests/pass/dir-data/a.b "$base/dir-data/"
cp tests/pass/dir-data/a/*.txt "$base/dir-data/a/"
sed -e 's/import (/import ( "fmt";/' -e 's/println(/fmt.Println(/g' -e 's/\&mut //g' -e 's/\&io.ReaderAt/io.ReaderAt/g' -e 's/random(f)/random(f.(io.ReaderAt))/' -e 's/position(f)/position(f.(io.ReadSeeker))/' -e 's/visit(d)/visit(d.(fs.ReadDirFile))/' tests/pass/go-embed-open.gown > "$base/embed-open.go"
go run "$base/embed-open.go" > "$base/embed-open.expected"
test "$(cat "$base/embed-open.expected")" = ok
"$GOWN" emit-llvm tests/pass/go-embed-open.gown > "$base/embed-open.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/embed-open.ll" -o "$base/embed-open-$level"
    "$base/embed-open-$level" > "$base/embed-open-$level.txt"
    cmp "$base/embed-open.expected" "$base/embed-open-$level.txt"
    wc -l "$base/embed-open-$level.txt"
done
```

An additional comparison opened `dir-data/a.b` once per origin from -1 through 3. For offsets -10 through 10 and buffer lengths 0 through 9, compare the seek result, ReadAt result, byte sum, sequential read result, second byte sum and current position. For every pair of counts from -2 through 5, read `dir-data` five times using the second count only on the second read. Compare the count, error and formatted entries. Both Gown builds matched all 5,698 Go output lines. The tagged embed implementation treats an unrecognized origin as absolute. Use the three documented origins in applications.

## Reproduce the stream writer comparison

Using [the comparison setup](#reproduce-the-division-comparison), compare [byte writes, direct calls and borrowed text writes](../tests/stdlib/io-writers.gown). Both builds matched 1,280 lines. The Go driver converts each integer in the range 0 through 255 to a byte.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\&mut Trace/*Trace/g' -e 's/\&mut io\./io./g' -e 's/\&mut /\&/g' -e 's/\&string/string/g' -e 's/\&\[\]byte/[]byte/g' -e 's/w.WriteByte(n)/w.WriteByte(byte(n))/' tests/stdlib/io-writers.gown > "$base/io-writers.go"
go run "$base/io-writers.go" > "$base/io-writers.expected"
test "$(wc -l < "$base/io-writers.expected")" -eq 1280
"$GOWN" emit-llvm tests/stdlib/io-writers.gown > "$base/io-writers.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/io-writers.ll" -o "$base/io-writers-$level"
    "$base/io-writers-$level" > "$base/io-writers-$level.txt"
    cmp "$base/io-writers.expected" "$base/io-writers-$level.txt"
    wc -l "$base/io-writers-$level.txt"
done
```

## Reproduce the directory walk comparison

Use [the comparison setup](#reproduce-the-division-comparison) and start with an empty tree. [The walk driver](../tests/stdlib/fs-walk.gown) visits 15 starting paths with three callbacks. Compare full traversal, pruning siblings or subtrees, successful early termination, permission errors and invalid roots. Both native builds matched all 129 lines from Go. Only the visitor parameter types change for Go.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/walk
mkdir -p "$base/dir-data/a" "$base/dir-data/한글"
cp tests/pass/dir-data/a.b "$base/dir-data/"
cp tests/pass/dir-data/a/*.txt "$base/dir-data/a/"
cp tests/pass/dir-data/a.b "$base/dir-data/한글/한글.txt"
mkdir -p "$base/dir-data/d/z"
for leaf in c d/x d/y d/z/u d/z/v
do
    cp tests/pass/dir-data/a.b "$base/dir-data/$leaf"
done
sed -e 's/&string/string/g' -e 's/\&fs.DirEntry/fs.DirEntry/g' tests/stdlib/fs-walk.gown > "$base/walk.go"
cp tests/stdlib/fs-walk.gown "$base/walk.gown"
go run "$base/walk.go" > "$base/walk.expected"
test "$(wc -l < "$base/walk.expected")" -eq 129
"$GOWN" emit-llvm "$base/walk.gown" > "$base/walk.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/walk.ll" -o "$base/walk-$level"
    "$base/walk-$level" > "$base/walk-$level.txt"
    cmp "$base/walk.expected" "$base/walk-$level.txt"
    wc -l "$base/walk-$level.txt"
done
```

## Reproduce the file metadata comparison

Use [the comparison setup](#reproduce-the-division-comparison) and an empty working directory for the tree. [The same program](../tests/stdlib/fs-stat.gown) enumerates 16 choices in one, two and three components. This covers the root, regular files, directories, a Korean name, missing files and invalid paths. Compare the name, size, mode, directory bit, link target and error identity. All 4,368 lines matched Go at both optimization levels.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/stat
mkdir -p "$base/dir-data/a" "$base/dir-data/한글"
cp tests/pass/dir-data/a.b "$base/dir-data/"
cp tests/pass/dir-data/a/*.txt "$base/dir-data/a/"
cp tests/pass/dir-data/a.b "$base/dir-data/한글/한글.txt"
cp tests/stdlib/fs-stat.gown "$base/stat.go"
cp tests/stdlib/fs-stat.gown "$base/stat.gown"
go run "$base/stat.go" > "$base/stat.expected"
test "$(wc -l < "$base/stat.expected")" -eq 4368
"$GOWN" emit-llvm "$base/stat.gown" > "$base/stat.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/stat.ll" -o "$base/stat-$level"
    "$base/stat-$level" > "$base/stat-$level.txt"
    cmp "$base/stat.expected" "$base/stat-$level.txt"
    wc -l "$base/stat-$level.txt"
done
```

## Reproduce the pattern comparisons

Follow [the comparison setup](#reproduce-the-division-comparison). Run [the two matchers](../tests/stdlib/path-match.gown) on 18 choices in three positions and 19 names. Each line records the match and error identity for both slash and host paths. The two Unix builds matched Go on all 110,808 lines. Check [native Windows cases](../tests/pass/go-path-match.gown) on the Windows runner.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
cp tests/stdlib/path-match.gown "$base/path-match.go"
go run "$base/path-match.go" > "$base/path-match.expected"
test "$(wc -l < "$base/path-match.expected")" -eq 110808
"$GOWN" emit-llvm tests/stdlib/path-match.gown > "$base/path-match.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/path-match.ll" -o "$base/path-match-$level"
    "$base/path-match-$level" > "$base/path-match-$level.txt"
    cmp "$base/path-match.expected" "$base/path-match-$level.txt"
    wc -l "$base/path-match-$level.txt"
done
```

[The directory comparison](../tests/stdlib/fs-glob.gown) uses 24 choices in one, two and three path components plus two depth boundaries. These inputs include a Korean file name, empty components, escapes, incomplete classes and nonexistent directories. All 14,426 lines matched the pinned Go program at both optimization levels. Each line checks the count, ordered paths, success and error identity. Start with an empty directory under `target` for this tree.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research/glob
mkdir -p "$base/dir-data/a" "$base/dir-data/한글"
cp tests/pass/dir-data/a.b "$base/dir-data/"
cp tests/pass/dir-data/a/*.txt "$base/dir-data/a/"
cp tests/pass/dir-data/a.b "$base/dir-data/한글/한글.txt"
cp tests/stdlib/fs-glob.gown "$base/glob.go"
cp tests/stdlib/fs-glob.gown "$base/glob.gown"
go run "$base/glob.go" > "$base/glob.expected"
test "$(wc -l < "$base/glob.expected")" -eq 14426
"$GOWN" emit-llvm "$base/glob.gown" > "$base/glob.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/glob.ll" -o "$base/glob-$level"
    "$base/glob-$level" > "$base/glob-$level.txt"
    cmp "$base/glob.expected" "$base/glob-$level.txt"
    wc -l "$base/glob-$level.txt"
done
```

A larger tree had seven immediate child names plus a deep branch. Each of the seven contained six directories with seven files apiece. The last branch contained 96 nested directories and one file. Both builds produced the same 17,019 bytes as Go across 16 queries over the 295 files, including hidden and Korean names.

## Reproduce the local path comparison

Using [the comparison setup](#reproduce-the-division-comparison), run the [same 8,464 cases](../tests/stdlib/local-path.gown) in both languages. The local Unix results matched for each optimization level. Include the [native device cases](../tests/pass/go-local-path.gown) for Windows.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
cp tests/stdlib/local-path.gown "$base/local-path.go"
go run "$base/local-path.go" > "$base/local-path.expected"
test "$(wc -l < "$base/local-path.expected")" -eq 8464
"$GOWN" emit-llvm tests/stdlib/local-path.gown > "$base/local-path.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/local-path.ll" -o "$base/local-path-$level"
    "$base/local-path-$level" > "$base/local-path-$level.txt"
    cmp "$base/local-path.expected" "$base/local-path-$level.txt"
    wc -l "$base/local-path-$level.txt"
done
```

## Reproduce the file mode comparison

With [the comparison setup](#reproduce-the-division-comparison), compare [1,110 paths and 8,192 modes](../tests/stdlib/fs.gown). The test combines all high flags and cycles through all 512 permission words. Both builds matched the 9,302 Go lines. Go can convert its mode directly to an integer.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed 's/\.Bits//g' tests/stdlib/fs.gown > "$base/fs.go"
go run "$base/fs.go" > "$base/fs.expected"
test "$(wc -l < "$base/fs.expected")" -eq 9302
"$GOWN" emit-llvm tests/stdlib/fs.gown > "$base/fs.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/fs.ll" -o "$base/fs-$level"
    "$base/fs-$level" > "$base/fs-$level.txt"
    cmp "$base/fs.expected" "$base/fs-$level.txt"
    wc -l "$base/fs-$level.txt"
done
```

## Reproduce the default logger comparison

With [the comparison setup](#reproduce-the-division-comparison), run [one driver](../tests/stdlib/default-log.gown) unchanged in both languages. Each build matched all 511 lines of standard output and 2,555 lines of standard error, including empty and Unicode prefixes, mixed arguments, trailing newlines and multiline messages.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
cp tests/stdlib/default-log.gown "$base/default-log.go"
go run "$base/default-log.go" > "$base/default-log.expected" 2> "$base/default-log.err"
test "$(wc -l < "$base/default-log.expected")" -eq 511
"$GOWN" emit-llvm tests/stdlib/default-log.gown > "$base/default-log.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/default-log.ll" -o "$base/default-log-$level"
    "$base/default-log-$level" > "$base/default-log-$level.txt" 2> "$base/default-log-$level.err"
    cmp "$base/default-log.expected" "$base/default-log-$level.txt"
    cmp "$base/default-log.err" "$base/default-log-$level.err"
    wc -l "$base/default-log-$level.err"
    wc -l "$base/default-log-$level.txt"
done
```

## Reproduce the logger comparison

With [the comparison setup](#reproduce-the-division-comparison), compare complete records, calls, newline handling, prefix replacement, flag values and mixed output for 511 signed values. Each build matched 32,522 lines of the [driver](../tests/stdlib/logger.gown). Check the [wall clock shape](../tests/pass/go-logger.gown) separately.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\([[:space:]]\)println(/\1fmt.Println(/g' -e 's/\&\[\]byte/[]byte/g' -e 's/import "log"/import ("log"; "fmt")/' -e 's/\&mut Trace/*Trace/' -e 's/\&mut sink/\&sink/g' tests/stdlib/logger.gown > "$base/logger.go"
go run "$base/logger.go" > "$base/logger.expected"
test "$(wc -l < "$base/logger.expected")" -eq 32522
"$GOWN" emit-llvm tests/stdlib/logger.gown > "$base/logger.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/logger.ll" -o "$base/logger-$level"
    "$base/logger-$level" > "$base/logger-$level.txt"
    cmp "$base/logger.expected" "$base/logger-$level.txt"
    wc -l "$base/logger-$level.txt"
done
```

## Reproduce the FlagSet comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/flag-numbers.gown) compares 524 typed declarations, including negative zero, extreme integers, bases, infinity, NaN and a subnormal float. Both native builds match 2,620 Go lines. Failed updates and the caller's control over process exit are tested [separately](../tests/pass/go-flag-numbers.gown).

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"flag"/"flag"; "fmt"/' -e 's/println(/fmt.Println(/g' -e 's/\&string/string/g' -e 's/entry, _ :=/entry :=/' -e 's/entry.Value)/entry.Value.String())/' -e 's/FormatInt(n,/FormatInt(int64(n),/g' tests/stdlib/flag-numbers.gown > "$base/flag-numbers.go"
go run "$base/flag-numbers.go" > "$base/flag-numbers.expected"
test "$(wc -l < "$base/flag-numbers.expected")" -eq 2620
"$GOWN" emit-llvm tests/stdlib/flag-numbers.gown > "$base/flag-numbers.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/flag-numbers.ll" -o "$base/flag-numbers-$level"
    "$base/flag-numbers-$level" > "$base/flag-numbers-$level.txt"
    cmp "$base/flag-numbers.expected" "$base/flag-numbers-$level.txt"
    wc -l "$base/flag-numbers-$level.txt"
done
```

## Reproduce the output comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/fmt-output.gown) prints the writer's bytes, counts and calls, appended output, mixed argument spacing and console text. Both signed endpoints and the interval from −256 to 256 matched all 48,139 lines at each level.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/\([[:space:]]\)println(/\1fmt.Println(/g' -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut Sink/*Sink/' -e 's/\&mut dst/\&dst/g' tests/stdlib/fmt-output.gown > "$base/fmt-output.go"
go run "$base/fmt-output.go" > "$base/fmt-output.expected"
test "$(wc -l < "$base/fmt-output.expected")" -eq 48139
"$GOWN" emit-llvm tests/stdlib/fmt-output.gown > "$base/fmt-output.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/fmt-output.ll" -o "$base/fmt-output-$level"
    "$base/fmt-output-$level" > "$base/fmt-output-$level.txt"
    cmp "$base/fmt-output.expected" "$base/fmt-output-$level.txt"
    wc -l "$base/fmt-output-$level.txt"
done
```

## Reproduce the numeric append comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [numeric driver](../tests/stdlib/append-numbers.gown) preserves binary prefixes and covers all supported bases, both signed endpoints, powers of two and decimal widths. Each build matched 103,994 lines. Gown handles unsupported formats in a [separate test](../tests/pass/go-append-numbers.gown).

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/import "strconv"/import ("strconv"; "fmt")/' -e 's/println(/fmt.Println(/g' -e 's/\&\[\]byte/[]byte/g' -e 's/signed(n, base)/signed(int64(n), base)/' tests/stdlib/append-numbers.gown > "$base/append-numbers.go"
go run "$base/append-numbers.go" > "$base/append-numbers.expected"
test "$(wc -l < "$base/append-numbers.expected")" -eq 103994
"$GOWN" emit-llvm tests/stdlib/append-numbers.gown > "$base/append-numbers.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/append-numbers.ll" -o "$base/append-numbers-$level"
    "$base/append-numbers-$level" > "$base/append-numbers-$level.txt"
    cmp "$base/append-numbers.expected" "$base/append-numbers-$level.txt"
    wc -l "$base/append-numbers-$level.txt"
done
```

## Reproduce the quoting comparison

With the same setup, the [quote driver](../tests/stdlib/quotes.gown) packs pairs of IsPrint and IsGraphic decisions for every code point from U+0000 through U+10FFFF. It also exercises rune encoding, quoting, prefix extraction, decoding and rejection. The native builds each matched 272,674 Go lines. Test Gown's text restrictions [separately](../tests/pass/go-quotes.gown).

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"strconv"/"strconv"; "fmt"/' -e 's/println(/fmt.Println(/g' -e 's/\&string/string/g' -e '/strconv\./s/(r)/(rune(r))/g' -e 's/AppendRune(buf, r)/AppendRune(buf, rune(r))/' tests/stdlib/quotes.gown > "$base/quotes.go"
go run "$base/quotes.go" > "$base/quotes.expected"
test "$(wc -l < "$base/quotes.expected")" -eq 272674
"$GOWN" emit-llvm tests/stdlib/quotes.gown > "$base/quotes.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/quotes.ll" -o "$base/quotes-$level"
    "$base/quotes-$level" > "$base/quotes-$level.txt"
    cmp "$base/quotes.expected" "$base/quotes-$level.txt"
    wc -l "$base/quotes-$level.txt"
done
```

## Reproduce the error inspection comparison

Use [the comparison setup](#reproduce-the-division-comparison). The [driver](../tests/stdlib/error-inspection.gown) tests nil and plain errors, then changes every byte in eight positions for each of four codecs. It checks original and wrapped identities, single-cause removal, mismatches and zero offsets. Each native build matches 93,893 Go output lines. Gown's JSON path and single-prefix rules are covered separately.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/println(/fmt.Println(/g' -e 's/\&mut //g' -e 's/src\[pos\] = i/src[pos] = byte(i)/' tests/stdlib/error-inspection.gown > "$base/error-inspection.go"
go run "$base/error-inspection.go" > "$base/error-inspection.expected"
test "$(wc -l < "$base/error-inspection.expected")" -eq 93893
"$GOWN" emit-llvm tests/stdlib/error-inspection.gown > "$base/error-inspection.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/error-inspection.ll" -o "$base/error-inspection-$level"
    "$base/error-inspection-$level" > "$base/error-inspection-$level.txt"
    cmp "$base/error-inspection.expected" "$base/error-inspection-$level.txt"
    wc -l "$base/error-inspection-$level.txt"
done
```

## Reproduce the entry and part comparisons

The [probe](../tests/stdlib/iter-entries.gown) compares a map's count, key and value associations and total without relying on order. It exercises reversed text, byte chunks, ten part producers, terminal empty items, incomplete UTF-8 and early stops. Both optimization levels matched all 26,623 lines from Go. Use the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"slices"/"slices"; "fmt"/' -e 's/println(/fmt.Println(/g' -e 's/\&string/string/g' -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut //g' -e 's/r int)/r rune)/' tests/stdlib/iter-entries.gown > "$base/iter-entries.go"
go run "$base/iter-entries.go" > "$base/iter-entries.expected"
test "$(wc -l < "$base/iter-entries.expected")" -eq 26623
"$GOWN" emit-llvm tests/stdlib/iter-entries.gown > "$base/iter-entries.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/iter-entries.ll" -o "$base/iter-entries-$level"
    "$base/iter-entries-$level" > "$base/iter-entries-$level.txt"
    cmp "$base/iter-entries.expected" "$base/iter-entries-$level.txt"
    wc -l "$base/iter-entries-$level.txt"
done
```

## Reproduce the slice pull comparison

The [probe](../tests/stdlib/iter-pull.gown) interleaves five independent cursors. It varies lengths from 0 through 32, stops at every position and tests repeated stops and calls beyond the end. Both native builds matched all 193,765 lines on Apple silicon. Use the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"slices"/"slices"; "fmt"/' -e 's/println(/fmt.Println(/g' -e 's/\&\[\]int/[]int/g' -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut //g' -e 's/= 255-n/= byte(255-n)/' tests/stdlib/iter-pull.gown > "$base/iter-pull.go"
go run "$base/iter-pull.go" > "$base/iter-pull.expected"
test "$(wc -l < "$base/iter-pull.expected")" -eq 193765
"$GOWN" emit-llvm tests/stdlib/iter-pull.gown > "$base/iter-pull.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/iter-pull.ll" -o "$base/iter-pull-$level"
    "$base/iter-pull-$level" > "$base/iter-pull-$level.txt"
    cmp "$base/iter-pull.expected" "$base/iter-pull-$level.txt"
    wc -l "$base/iter-pull-$level.txt"
done
```

## Reproduce the special case and comparison checks

The [case probe](../tests/stdlib/special-case.gown) visits every code point plus −1 and 1,114,112. It compares the two tables and prints changed or out-of-range results. It also tests repeated Unicode text and all subranges of 20 bytes with malformed encodings and a NUL. The [Or probe](../tests/stdlib/cmp-or.gown) compares individual values and slices for 2,197 triples, with integers, strings, booleans and typed empty calls. Both native optimization levels matched 20,898 case lines and 10,987 choice lines. Use the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"strings"/"strings"; "fmt"/' -e 's/println(/fmt.Println(/g' -e 's/\&string/string/g' -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut //g' -e 's/r int)/r rune)/' -e 's/scalar(i)/scalar(rune(i))/' tests/stdlib/special-case.gown > "$base/special-case.go"
go run "$base/special-case.go" > "$base/special-case.expected"
test "$(wc -l < "$base/special-case.expected")" -eq 20898
"$GOWN" emit-llvm tests/stdlib/special-case.gown > "$base/special-case.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/special-case.ll" -o "$base/special-case-$level"
    "$base/special-case-$level" > "$base/special-case-$level.txt"
    cmp "$base/special-case.expected" "$base/special-case-$level.txt"
    wc -l "$base/special-case-$level.txt"
done
```

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/import "cmp"/import ("cmp"; "fmt")/' -e 's/println(/fmt.Println(/g' tests/stdlib/cmp-or.gown > "$base/cmp-or.go"
go run "$base/cmp-or.go" > "$base/cmp-or.expected"
test "$(wc -l < "$base/cmp-or.expected")" -eq 10987
"$GOWN" emit-llvm tests/stdlib/cmp-or.gown > "$base/cmp-or.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/cmp-or.ll" -o "$base/cmp-or-$level"
    "$base/cmp-or-$level" > "$base/cmp-or-$level.txt"
    cmp "$base/cmp-or.expected" "$base/cmp-or-$level.txt"
    wc -l "$base/cmp-or-$level.txt"
done
```

## Reproduce the builder and replacer comparison

The [program](../tests/stdlib/builders.gown) tries 49 input sizes with 65 initial space requests each. It compares length and growth guarantees, UTF-8 writes, snapshots across resets and eight sets of replacement rules. Both native builds matched all 17,101 lines from Go on Apple silicon. The [Gown-specific cases](../tests/pass/go-builder.gown) cover empty keys on multibyte input and partial writes. Use the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"strings"/"strings"; "fmt"/' -e 's/println(/fmt.Println(/g' -e 's/\&string/string/g' -e 's/r strings\.Replacer/r *strings.Replacer/g' -e 's/\&mut /\&/g' tests/stdlib/builders.gown > "$base/builders.go"
go run "$base/builders.go" > "$base/builders.expected"
test "$(wc -l < "$base/builders.expected")" -eq 17101
"$GOWN" emit-llvm tests/stdlib/builders.gown > "$base/builders.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/builders.ll" -o "$base/builders-$level"
    "$base/builders-$level" > "$base/builders-$level.txt"
    cmp "$base/builders.expected" "$base/builders-$level.txt"
    wc -l "$base/builders-$level.txt"
done
```

## Reproduce the string and byte cut comparison

The [program](../tests/stdlib/cuts.gown) compares first and last matches, affixes, containment, substitution and malformed UTF-8 repair. It includes overlapping and empty matches and every subrange of 23 bytes with valid and invalid runes. Both optimization levels matched 216,784 lines on Apple silicon. Use the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"strings"/"strings"; "fmt"/' -e 's/println(/fmt.Println(/g' -e 's/\&string/string/g' -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut //g' -e 's/r int)/r rune)/' tests/stdlib/cuts.gown > "$base/cuts.go"
go run "$base/cuts.go" > "$base/cuts.expected"
test "$(wc -l < "$base/cuts.expected")" -eq 216784
"$GOWN" emit-llvm tests/stdlib/cuts.gown > "$base/cuts.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/cuts.ll" -o "$base/cuts-$level"
    "$base/cuts-$level" > "$base/cuts-$level.txt"
    cmp "$base/cuts.expected" "$base/cuts-$level.txt"
    wc -l "$base/cuts-$level.txt"
done
```

## Reproduce the string and byte iteration comparison

The [program](../tests/stdlib/parts.gown) varies input lengths, empty and multibyte separators, whitespace, terminating newlines and predicates. It also tests every contiguous subrange of 19 bytes that include malformed encodings, a NUL byte, U+20AC and U+AC00. Compare yielded lengths, contents and clipped byte capacities. All 153,434 lines matched at each optimization level. Use the project-local Go environment above.

```sh
test "$(go env GOVERSION)" = go1.27.5
base=target/stdlib-research
sed -e 's/"slices"/"slices"; "fmt"/' -e 's/println(/fmt.Println(/g' -e 's/\&string/string/g' -e 's/\&\[\]byte/[]byte/g' -e 's/\&mut //g' -e 's/r int)/r rune)/' tests/stdlib/parts.gown > "$base/parts.go"
go run "$base/parts.go" > "$base/parts.expected"
test "$(wc -l < "$base/parts.expected")" -eq 153434
"$GOWN" emit-llvm tests/stdlib/parts.gown > "$base/parts.ll"
for level in 0 2
do
    "$GOWN_CLANG" -Wno-override-module -O"$level" "$base/parts.ll" -o "$base/parts-$level"
    "$base/parts-$level" > "$base/parts-$level.txt"
    cmp "$base/parts.expected" "$base/parts-$level.txt"
    wc -l "$base/parts-$level.txt"
done
```

## Implementation order

Keep one work list for the pinned version. Resolve a required dependency before the package that needs it. Reuse already verified behavior. Track the importable subset separately from the individual APIs and their behavior.

| Step | Work | Acceptance and boundary |
|---|---|---|
| 01 | Verify the official tag, the three public inventories and source identities | Reject tag or directory drift and a different module name |
| 02 | Move the library to `src` and share one catalog across imports and [CLI](cli.md) | List every ordinary import, reject shadowing, verify standalone archives |
| 03 | Port `unicode/utf16`, `sort`, `math/bits` and scalar math | Check Unicode boundaries, ordered searches, widths, overflow and exclusive writes |
| 04 | Port non-cryptographic checksums and byte encodings | Check published vectors, empty input, splits, malformed data and borrowed buffers |
| 05 | Expand strings, bytes, containers, iterators, maps and slices | Compare edge cases, stable iteration where promised, moves and invalidated views |
| 06 | Expand errors, formatting, flags, logging and conversions | Check text, wrapped causes, invalid input, rounding and declared limits |
| 07 | Expand streams, files, paths, embedding and OS operations | Verify cancellation, cleanup, permissions, partial I/O and each desktop host |
| 08 | Expand structured encodings, Unicode, regular expressions and templates | Round-trip valid data, reject malformed input and prevent dangling views |
| 09 | Port compression, archives, images, drawing and color | Verify standard fixtures, size bounds, truncation and resource cleanup |
| 10 | Expand clocks, synchronization, contexts, atomics and testing | Verify deadlines, handoff and thread safety across hosts |
| 11 | Expand networking, MIME, HTTP, RPC and databases | Test loopback and offline drivers, cancellation and protocol errors |
| 12 | Integrate standard cryptographic interfaces with established implementations | Check published interoperability vectors, errors and resource lifetimes |
| 13 | Adapt reflection, runtime, tools, parser, debug data and host-specific APIs | Document differences imposed by ownership, native execution and supported systems |
| 14 | Audit every remaining inventory path and API, then qualify the distribution | Compare the pinned tests, check all three installed bundles and the public tap |

A step can contain several independently tested commits. Check off a package only after documenting supported symbols, dependencies, adapted Go source and tests, and outstanding differences. Mark runtime-specific behavior explicitly. Never satisfy the inventory with empty packages or a Go runtime fallback. Keep source notices and the [Go license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). Standard packages use the same ownership and borrowing rules as applications.

## Updating the inventory

Check the [official feed](https://go.dev/dl/?mode=json), fetch the exact stable tag in the project mirror and compare the tag, commit, tree and VERSION with [the compiler pin](../scripts/go_source.py). Review source and test changes for each affected package before updating the pin. Preserve the published Gown tag and archives.

For the current pin, use Go 1.27.5 for inventory generation only. From the repository root, keep the tool cache and intermediate files under `target`. The script reads the original Go package directories through Git and accepts a bare or checked-out mirror. CI rechecks the committed identities without requiring a Go installation for Gown.

```sh
test "$(go env GOVERSION)" = go1.27.5
mkdir -p target/stdlib-research
export GOPATH="$PWD/target/stdlib-research/gopath" GOCACHE="$PWD/target/stdlib-research/cache"
export GOENV=off GOTOOLCHAIN=local GOPROXY=off
for host in darwin-arm64 linux-amd64 windows-amd64
do
    GOOS="${host%-*}" GOARCH="${host#*-}" CGO_ENABLED=1 go list -json=ImportPath,Imports,Standard std > "target/stdlib-research/$host.json"
done
python3 -B scripts/stdlib_inventory.py --mirror target/go --write-from target/stdlib-research
python3 -B scripts/stdlib_inventory.py --mirror target/go
```

Use [the progress log](go-release-progress.md) to resume. Keep the library baseline, active work and published release evidence separate.
