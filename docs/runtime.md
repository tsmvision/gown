# Runtime and standard package design

## Current behavior

The [host backend](../compiler/gownc/src/llvm/mod.rs) uses the C functions `printf`, `puts` and `putchar` for `println`. It includes a [buffer implementation](../compiler/gownc/src/llvm/buffer.ll) for owned `[]int` and `[]byte` storage when required. The [slices package](../src/slices/slices.gown) implements in-place integer sorting and independent cloning in Gown. The host also supports binary file reads and writes, stream copies and line scanning. Programs with worker launches can use the [bounded scheduler](scheduler.md). The Rust compiler's internal `Vec` and `String` belong to the compiler process.

The implemented subset and longer-term contracts support the [Go-style API design](go-api.md). Users should see ordinary package paths such as `import "bytes"` while build settings determine available dependencies.

Use [pinned Go implementations and tests](go-reuse.md) wherever their dependencies and behavior fit the target layer. Document changes to allocation, ownership, blocking, error propagation and cleanup.

## Runtime layers

| Layer | Features | Allowed dependencies | Evidence |
|---|---|---|---|
| `core` | Fixed-size values, arithmetic, references, arrays and allocation-free views | Target primitives | `NoAlloc` result and link map, location of `HeapInCore` rejection |
| `alloc` | Owned dynamic strings, slices and maps, explicit cloning | `core` and the selected allocator | Fault injection, paired allocation and release, live views during growth |
| `std` | Files, networking, clocks and host services | Platform APIs and `alloc` as needed | Error paths, partial success, close counts and offline tests |
| Optional concurrency | Threads, channels and asynchronous execution | Explicitly selected runtime resources | Task completion, cancellation, ownership transfer and escaping borrows |

The [case suite](../tests/contracts/go-api.json) names `core` and `std` profiles. The compiler also supports `alloc`. Select a profile with `--profile` on `check` and `emit-llvm`. In the current subset, `core` excludes dynamic buffers, C imports and output. `alloc` permits strings, maps, buffers and the bundled `bytes`, `encoding/binary`, `encoding/json`, `io`, `bufio`, `slices`, `strconv` and `strings` packages. `std` adds host C imports, file reads and output. These settings check compiler-generated dependencies. Audit the final link separately.

The [Go binary functions](go-reuse.md#integer-operations) process 16-, 32- and 64-bit unsigned integers. A shared read touches 2, 4 or 8 bytes. A writer checks the highest required index with its first store. An append moves the owner and adds the same number of bytes. The [packet example](../examples/packets.gown) covers all 18 entry points. The following examples describe the 32-bit case.

The [32-bit decoders](../src/encoding/binary/binary.gown) in `encoding/binary` accept an `&[]byte` and return a `uint32`. They use shifts and bitwise OR to combine four bytes directly in a `uint32`. The [Go source adaptation](go-reuse.md#integer-operations) retains byte-by-byte access. This works at any byte offset and does not depend on the host byte order. They allocate nothing, retain no reference and require the `alloc` or `std` profile for the input buffer.

The [word writers](../examples/write-word.gown) `LittleEndian.PutUint32` and `BigEndian.PutUint32` take `(&mut []byte, uint32)`. Neither allocates or retains a borrow. Both write index 3 first, so the highest required index is checked before any store. The other three indices are then within the same unchanged descriptor. Like the readers, both require `alloc` or `std`.

The [word append operations](../examples/append-word.gown) `LittleEndian.AppendUint32` and `BigEndian.AppendUint32` take `([]byte, uint32)` and return `[]byte` in `alloc` or `std`. They transfer ownership and append four individual bytes in order. Four spare slots avoid any allocation. Each full buffer grows to twice its capacity plus one, so a short buffer can grow several times. The returned owner releases the final allocation on its last exit. Allocation failure and excessive capacity trap without unwinding. A provable capacity overflow fails with `E105` before code generation.

### External allocation hooks

Select `--allocator external` on the host with `alloc` or `std`. The generated IR then requires the following host C ABI. The default `--allocator system` uses the C runtime. Do not declare these reserved symbols as Gown functions.

```c
#include <stdint.h>
void *gown_alloc_zeroed(uint64_t count, uint64_t width);
void *gown_resize(void *old, uint64_t bytes);
void gown_release(void *allocation);
```

Return suitably aligned zeroed storage or null. Resizing a null pointer allocates fresh storage. A successful resize preserves the existing prefix and consumes the old pointer. A failed resize must leave the old allocation intact. The consuming buffer append releases this allocation through the same provider before trapping. Release each live allocation once using its matching provider. The [test provider](../tests/memory.c) counts calls and supports failure injection.

## Owned buffers and allocators

- [Writable views](../examples/mutable-slices.gown) share the checked descriptor representation. Writes use the adjusted base and the length of the selected region. An exclusive view owns no storage and needs no release.
- [Subranges](../compiler/gownc/src/llvm/slice.ll) check both endpoints with unsigned comparisons before calculating the new pointer. The existing allocation limit keeps the byte offset representable. Empty inputs permit only `[0:0]` and need no data access. Each descriptor carries the remaining capacity and borrows all its storage.
- [Borrowed results](../tests/pass/view-results.gown) copy a descriptor into caller storage. Only the owner releases the allocation. This also applies to `bytes.Buffer.Bytes` and `bufio.Scanner.Bytes`. No view stores the address of a descriptor in a finished call frame.
- An owned buffer records an initialized length, capacity and data pointer. The host uses `calloc`, `realloc` and `free`. Integers occupy eight bytes and bytes occupy one. Sizes are checked before multiplication. Invalid sizes known at compile time fail with `E105`. The current runtime traps on invalid dynamic sizes or allocation failure. On failed growth, `buf.append` still owns the original descriptor. It calls `buf.drop` before the trap. There is no release on a null descriptor and no unwinding of unrelated owners.
- [`slices.Clone`](../src/slices/slices.gown) and [`bytes.Clone`](../src/bytes/bytes.gown) allocate space for exactly the selected elements and call `copy` once. An empty input returns a zero buffer without allocating, even when it has spare capacity. Neither clone retains a loan of its source.
- [Buffer copy](../compiler/gownc/src/llvm/copy.ll) reads both lengths and skips all data access when either is zero. Distinct owners allow one non-overlapping transfer of one byte per `byte` or eight bytes per `int`. Neither descriptor changes. A string source uses the same byte path. Its logical length excludes the trailing zero. String literals use static descriptors and an owned result from a nested call is released immediately after the copy.
- `a = append(a, x)` transfers the old owner and returns a new owner. A view used afterward blocks the transfer regardless of spare capacity. `AppendWhileBorrowed` captures this condition.
- [`bytes.Buffer`](../compiler/gownc/src/llvm/bytes.ll) uses a byte descriptor. `b.WriteString("ok")` appends two bytes and `b.Bytes()` produces a shared view. Reset keeps the existing allocation. Use `bytes.Clone(b.Bytes())` to keep data across `b.Reset()`. `Snapshot` checks that a clone retains the bytes `ok`.
- `slices.BinarySearch(a &[]int, value int) (int, bool)` accepts a shared sorted buffer or view in the `alloc` and `std` profiles. It returns a copy of the first insertion index and a flag for an exact match. It assumes ascending order, including ties. The search halves the remaining interval at each step, uses constant extra space and performs no allocation. The call retains no reference.
- [Pairwise callbacks](../examples/compare-func.gown) receive two integer values in argument order. The shared inputs may overlap. `slices.CompareFunc` visits the common prefix until the first nonzero result. `slices.EqualFunc` checks lengths before visiting any pair. Neither operation allocates or stores its callback.
- [Predicate searches](../examples/predicate-search.gown) take a shared integer owner or view. `slices.IndexFunc` calls the predicate once per visited element until the first match. `slices.ContainsFunc` tests whether the index is nonnegative. Both use constant working space without allocating or retaining either argument. The predicate may have its own effects.
- [`cmp.Compare` and `cmp.Less`](../src/cmp/cmp.gown) take two integer values of the same width in every profile. `Compare` uses two ordered comparisons to avoid subtraction overflow. Both functions are allocation-free and can be passed as typed callbacks.
- [Integer extrema](../examples/extrema.gown) take a shared buffer or view and return a copy. `slices.Min` and `slices.Max` use integer ordering. The `Func` variants replace a candidate only on strict improvement. A nonempty input of length `n` requires `n - 1` comparisons and no additional storage. The initial read enforces the nonempty precondition at runtime.
- [Comparator operations](../examples/comparator.gown) accept a synchronous `func(int, int) int`. `SortFunc` and [`SortStableFunc`](../examples/stable-sort.gown) borrow the buffer exclusively. For up to 16 elements, `Sort` and `SortFunc` use binary insertion. On larger inputs they check for an existing order, then use an in-place heap sort if needed. Each extraction moves the largest remaining element to the end and restores the heap along one path. Comparisons and moves are both bounded by O(n log n). The stable operation uses binary insertion after equal elements. Already sorted input takes one comparison per adjacent pair. The worst case takes O(n log n) comparisons and O(n²) element moves. `IsSortedFunc` compares adjacent elements and `BinarySearchFunc` finds the first equivalent element or its insertion position. Both read a shared owner or view. These operations use constant working space and retain no storage or function pointers. The comparator can have its own costs. The default comparator uses relational tests to avoid subtraction overflow.
- [Shared byte operations](../src/bytes/bytes.gown) accept two independent or overlapping views. Comparison, equality, prefix and suffix checks, search and containment use constant extra space. `Index` checks candidate positions from left to right. `LastIndex` starts at `len(data) - len(part)` and works backwards, returning `len(data)` for an empty pattern. Both can compare the entire pattern at each position and treat embedded zeros as data.
- `bytes.Count(data, part &[]byte) int` borrows both inputs in `alloc` and `std`. A match consumes the full nonempty pattern. An empty pattern matches at each Unicode boundary, including the end. The scanner advances one byte on incomplete, overlong or otherwise invalid UTF-8 and tries again at the next byte. Both paths retain no borrow and allocate nothing.
- Pair every allocation with its allocator. Define the release unit and lifetime of arenas and pools. Never keep an arena borrow after release or silently promote it to the heap. Consider reference counting only for explicitly shared handles.

## Owner collections

[Arrays and slices of owners](language.md#collections-of-owners) store a pointer, length and capacity. A fixed array reserves its full length and never grows. A slice starts with an empty prefix or a fully initialized literal. The [growth helper](../compiler/gownc/src/llvm/owners.ll) checks capacity times element stride before allocating. It doubles small capacities and transitions toward 1.25 times the old capacity starting at 256. Reallocation transfers the live prefix. Removing an element keeps capacity and shifts the tail with an overlap-safe move.

A failed allocation traps. The [replacement probe](../tests/pass/owner-replace.gown) verifies the old slot before the test harness takes over trap cleanup. Terminal traps have no unwinding guarantee. Early returns take the ordinary cleanup path. `slices.Clone` is explicit and costs one allocation for nonempty outer storage plus one for each nonempty payload.

## Dynamic maps

The [typed emitter](../compiler/gownc/src/llvm/maps.rs) picks one map representation across a module. A module using runtime keys, new value types, entry iteration or `maps.Take` uses [groups of eight](../compiler/gownc/src/llvm/map_groups.ll). Each group starts with an eight-byte control word. The low seven bits of the hash select candidate slots, then a full equality check distinguishes collisions. Live slots form a dense prefix. A lookup may scan every group. This design favors small maps and has linear worst-case time.

String keys use a descriptor with a private marker for static bytes. Numeric keys store their canonical bits in the length field. Values follow the key with target-specific padding. Growing a map uses the checked owner growth helper. Deletion moves the last live slot, replaces its control byte and clears the old tail. A missing lookup points to an immutable typed zero. Each [map operation](../compiler/gownc/src/sema/maps.rs) enforces ownership before lowering. The [count map helpers](../compiler/gownc/src/llvm/map_api.ll) duplicate dynamic keys only for explicit copies.

## Literal-key maps

Modules using only literal-key `map[string]int` operations without entry iteration or `Take` retain the compact representation below.

The [map implementation](../compiler/gownc/src/llvm/map.ll) stores alternating key IDs and signed values in one owned integer buffer. The compiler assigns equal decoded string literals the same ID across the module. Maps cannot cross a C boundary. The first insertion grows the buffer through the selected allocator. Overwrite and deletion reuse storage. Removal fills the gap with the last pair. Dropping the owner releases the allocation once.

`maps.Clone` allocates exactly the live number of words and copies the pairs in linear time. Unused capacity and deleted pairs stay behind. An empty source produces a zero map even after deletions. A failed allocation traps before the copy starts.

`maps.Equal` passes an integer equality predicate to `maps.EqualFunc`. The shared implementation compares lengths first, then looks up each left key in the right map and checks both presence and value. The predicate runs only after a successful lookup and a false result stops the loop. The comparison itself uses constant extra space with no allocations. A user predicate can allocate independently. Equal maps with `n` entries require up to quadratic work because each lookup scans the right map.

`maps.Copy` visits each source entry once and uses the normal insertion or replacement path in the destination. An empty source requires no work. New keys can grow the destination through the resize hook. Both inputs retain their storage on success. If the literal-key map's destination buffer fails to grow, append releases that buffer before trapping. The source remains outside this cleanup path.

Lookups and updates scan the pairs in linear time. This implementation targets small maps. The [map fixture](../tests/pass/map-keys.gown) covers escaped and non-ASCII keys, missing entries, a stored zero, replacement, deletion and ownership transfer.

## Explicit time zone database imports

A reachable `time/tzdata` import records an archive requirement on the checked MIR program, including when only a dependency imports it. [LLVM emission](../compiler/gownc/src/llvm/zoneinfo.rs) places the same constant used by named lookups in llvm.used so optimization and linking retain it. An import without time calls adds no allocator, host clock, startup code or extra reader. Profiles below std reject it. Unreachable mappings have no effect.

## Function timer ownership

[AfterFunc](language.md#running-a-function-after-a-delay) schedules one waiter per armed function timer. The compiler evaluates the delay once and checks a named function or a literal with no parameters or results. Each capture must be a transferable copy or a shared handle. Borrowed values, live method receivers and unique owners cannot survive repeated or overlapping invocations. Gown reports the offending capture before emitting code.

A private slot holds the deadline, state, launch adapter and typed capture values. It stays inaccessible through the nil C field. Under the selection lock the waiter distinguishes an active timer, an idle timer and a stopped timer awaiting retirement. Reset can reuse an existing waiter. An expired waiter marks the timer idle and releases the lock before starting the callback. A new invocation retains each shared handle independently. The waiter holds a share even after the user discards the timer. Last release drops the stored handles.

The pool uses its timed suspension path. Native mode uses a waiting thread per pending function timer. Both check deadlines at approximately one millisecond intervals and may run later under load. Channel timers keep their demand-driven behavior. A program that returns from main can end before unfinished callbacks run.

## Storage for caller supplied time zones

[The reader](../src/time/zonefile.gown) checks the TZif version, section lengths, type and abbreviation indices and abbreviation width before publishing the name and bytes. A Location carries a numeric key. The upper 31 bits of a dynamic address select an entry and the low 32 bits select a byte in its length-prefixed payload. The payload including two lengths must fit in 4,294,967,295 bytes. Archive offsets fit in the low word alone.

[The table](../compiler/gownc/src/llvm/zonefile.ll) uses 256 buckets. Publication compares all bytes, retries after a competing insertion and releases an unused copy. One bucket can hold 8,388,607 distinct payloads. Full buckets return an error. An entry is immutable after publication and stays live for the whole program. Unbounded distinct inputs grow retained memory. This tradeoff keeps Location and Time copyable across channels without exposing storage addresses.

The program owns the first share. Each scheduled worker takes a share before submission and releases it on return. The last release destroys each retained buffer through the configured allocator. Library modules use a destructor for their share. Programs without a dynamic loader call omit the table and its task hooks.

## Time zone intervals

[ZoneBounds](../src/time/bounds.gown) uses the transition lookup already used by Zone and IsDST. Closed lower and open upper edges are whole-second wall times in the source location. An infinite edge has the zero time. The named-path code reads the immutable archive and makes no allocations for a bounds query. The compiler includes that archive when either LoadLocation or ZoneBounds is referenced.

The Local path uses the previous, current and next year's rules on Windows. Unix tries an ASCII TZ name, including a leading colon, and checks the offset, label and daylight bit against the host before accepting named rules. The fallback samples one day at a time over 370 days in each direction and bisects the first differing interval. A short excursion between samples or an older transition may be missed. Named locations avoid this fallback.

## Named location lookup

[The archive loader](../src/time/zoneinfo.gown) recognizes the stored ZIP entries in the pinned Go archive. A location uses a negative key below the reserved Local and anonymous offset values. The key identifies a local ZIP header in read-only storage. No pointer, file handle or loan survives lookup. A copied timestamp retains this key. Converting an instant to a different zone and adding calendar components resolve the requested rules separately.

Use the large timestamp block of TZif versions 2 and 3. Find the latest transition at or before the requested second by binary search. Handle instants before the first transition with the first eligible standard zone. [The POSIX footer reader](../src/time/tzset.gown) covers all recurring rules in this archive, including reversed seasons, non-hour offsets and transition times outside the nominal day. The loader reads the pinned archive exclusively. An invalid name returns UTC and an error.

## Daylight saving flag

[Local lookup](../src/time/zone.gown) returns offset, abbreviation and daylight status together. The eighth word from [the Unix adapter](../compiler/gownc/src/llvm/clock-posix.ll) holds the signed tm_isdst from the same localtime_r result. Only positive values indicate daylight saving time. [Windows](../compiler/gownc/src/llvm/clock-windows.ll) leaves this word zero and supplies recurring transition rules. Use the daylight interval for the requested timestamp, even if the machine currently observes standard time. UTC, fixed zones and failed host lookups report false.

## Timestamp parse diagnostics

The [parser](../src/time/parse.gown) records the layout interval, the value offset and a reason on failure. The ordinary path keeps only a copyable status. The [detail path](../src/time/fault.gown) copies strings while the inputs are borrowed. An ordinary mismatch uses the pre-token offset, a range failure uses the first byte after the consumed token and a failed literal retains the complete layout prefix. Calendar checks run after the last token.

The [ParseError record](../src/time/parseerror.gown) has the same nominal identity in every importer. Its fields have ordinary Gown string ownership and the Error method only reads the record. If two non-ASCII literals share the first byte of a rune and differ later, the Gown suffix starts at the rune boundary to preserve UTF-8. Go may retain a suffix starting inside that rune.

## Duration arithmetic and debug strings

[Duration calculations](../src/time/interval.gown) use signed nanoseconds. A positive scale makes remainder safe at the smallest signed value. Compare distances to the adjacent multiples before adding or subtracting. Check the limit before rounding outward. The fractional conversions divide the whole part first and convert the remainder separately.

Month and weekday diagnostics use unsigned decimal for invalid values. GoString borrows the timestamp, formats local calendar fields and escapes control and non-ASCII bytes of fixed location names. Returned strings own their storage.

## Timer controller lifetime

A Timer or Ticker owns a reference to the scheduled channel. Controllers move between bindings and may move into a worker. C is a read-only field. [Reading C](../compiler/gownc/src/sema/channels.rs) takes a shared borrow for the read and returns a retained receive handle. A controller does not own a thread. Releasing it leaves the schedule usable through a surviving channel. A deferred Stop uses its owner slot at exit.

[Stop and Reset](../compiler/gownc/src/llvm/time.ll) require exclusive controller access. The channel lock serializes them with receive and select. Stop removes an unread delivery and suppresses future deliveries without closing the channel. Reset removes any unread delivery, preserves the channel and sets the next deadline from the current monotonic reading. A one-shot is active until a receive commits or Stop cancels it. A zero controller has a nil C and Stop is a no-op. Reset initializes it. Ticker periods must be positive.

## Sleep and recurring tick delivery

[Sleep](../src/time/tick.gown) receives once on an After channel for a positive delay. A pooled task can park and let another task run. A native receiver uses the normal channel wait path. Nonpositive sleeps allocate nothing.

[Timer observation](../compiler/gownc/src/llvm/time.ll) runs under the selection lock. A negative cause word encodes the negated positive period. The channel holds at most one scheduled timestamp. A probe that loses a select keeps that timestamp for another receive. At a late observation, advance the deadline by the remaining part of the current period with saturating addition. This skips missed intervals in constant time and keeps the original phase. No dedicated timer thread or extra owner survives the last handle.

## Timestamp encoding and receiver permissions

[Binary timestamps](../src/time/binary.gown) are 15 or 16 bytes long. Store the version, seconds from year 1, nanoseconds, signed minutes and an optional signed remainder in seconds. Reserve -1 minute for UTC. A decoded offset matching the host at the decoded instant selects Local. Otherwise reconstruct an unnamed fixed offset. Validate the whole frame, including nanoseconds below one billion and a remainder from -59 to 59, before replacing the receiver. The last two checks deliberately reject malformed fields accepted by the Go decoder.

[Text and JSON](../src/time/text.gown) share the RFC 3339 layout. A JSON null succeeds without modifying the receiver. Reject a non-string JSON value before modifying it. On invalid timestamp text, replace the value with zero. Binary append failure returns the original prefix, while text append failure returns an empty buffer. No method retains the input. Interface calls use the same receiver permission and argument modes as direct calls.

## Location lookup while parsing

[Parse and ParseInLocation](../src/time/parse.gown) use one scanner. The first defaults to UTC and resolves explicit zones in Local. The second uses its supplied location for both decisions. A numeric offset takes precedence. An abbreviation with no numeric offset is checked at the candidate instant. To detect an out-of-season abbreviation on the host, check both sides of the date at one, 91 and 183 days. This bounded search may miss historical or short-lived abbreviations. When no match is found, preserve the name in a fixed location. Parsing retains neither input string.

## Calendar location values

A [time.Location](../src/time/date.gown) holds two signed words packed in an opaque LLVM value. The low word identifies UTC (zero), the host (-1), an unnamed offset (-2) or a short zone name. The high word holds seconds east of UTC for fixed locations. Only the time package can pack and unpack locations. No location owns a heap pointer. The zero value is UTC. The host selection remains dynamic, so calendar operations repeat the lookup on the destination date. Time.In and calendar construction discard the monotonic reading. Time.In preserves the instant, while AddDate constructs the new civil time in the original location.

## Calendar layout buffers

[Time.AppendFormat](../src/time/format.gown) borrows the timestamp and layout, consumes the destination and returns its new owner. Time.Format starts with an empty buffer and returns independent text. The [parser](../src/time/parse.gown) keeps at most nine fractional digits while consuming additional digits. It checks the date before constructing a timestamp. Zone names are packed into at most seven ASCII bytes. No borrowed layout or value string survives the call.

## Duration text ownership

[ParseDuration](../src/time/duration.gown) borrows the UTF-8 input for the call and returns scalar nanoseconds. It compares unit bytes directly. The magnitude and decimal accumulator stay unsigned until the sign and range checks succeed. FormatDuration produces a separate owned string using the existing calendar digit and fraction helpers. The returned text has no connection to the input or any running timer.

## Timestamp comparison and arithmetic

A time.Time holds whole seconds since year 1, fractional nanoseconds, offset, zone, monotonic ticks and a validity flag. The instant methods use the monotonic clock when both readings are valid, otherwise wall time. Equality operators compare all six words. UTC, Local, Round and Truncate clear both monotonic fields. Add preserves the reading within the pinned 33-bit second range starting in 1885 if the tick sum fits. Since and Until read the clock and share [Sub](../src/time/time.gown), which saturates at either signed duration limit. The compiler exposes the clock and shift operations only to the bundled time package.

## JPEG output

[The writer](../src/image/jpeg/writer.gown) borrows one destination exclusively and one input image for reading. It keeps a 64-sample transform block, four tiles for each chroma plane, fixed tables and a byte buffer. After each complete group of tiles it drains the buffer if it has reached 4 KiB. Partial bytes carry over to the next group. A short write without a writer error becomes io.ErrShortWrite. A writer error propagates immediately. Earlier writes remain visible. No background task keeps either loan.

## JPEG scan storage

[Decode](../src/image/jpeg/decode.gown) borrows the input exclusively and releases it on return. Tables are bounded to eight Huffman and four quantization tables. The reader consumes only the requested entropy bits without looking ahead into a restart marker. For each component it reserves one byte per padded sample in contiguous 8 by 8 tiles. Sequential scans reuse a single coefficient block. Progressive scans keep one signed Gown int per padded sample across scans. The 33,554,432 sample limit includes edge tiles and all components. On a 64-bit host this allows up to 256 MiB of progressive coefficients, 32 MiB of samples and 128 MiB for the 16,777,216 pixel RGBA64 image, plus scratch and input storage. The dimension check precedes allocation. On error all temporaries are released and the returned image has no pixels.

## JPEG metadata

[The JPEG configuration reader](../src/image/jpeg/reader.gown) wraps a temporary exclusive loan in a buffered reader. A 512-byte scratch buffer reads short headers and skips larger segments in pieces. The decoder stores at most four component descriptors. No destination pixels or coefficient arrays are needed. The returned image.Config owns its model name and survives the input.

## GIF output storage

[EncodeAll](../src/image/gif/encode.gown) checks all frames before writing the screen header. Global and local palettes are padded with black. [The block writer](../src/image/gif/writer.gown) compresses one frame at a time, skips row padding and splits the bytes into GIF sub-blocks. Generic Encode builds a separate indexed image, while EncodePaletted reads an existing palette through a shared reference. All writes use an exclusive destination. A short write or stream error can leave partial output.

## GIF sequences

[DecodeAll](../src/image/gif/animation.gown) owns each decoded image in a growing collection. Delay entries are hundredths of a second. Disposal uses control extension codes. The logical screen retains a separate global palette. Each frame debits the remaining pixel budget before allocation. At most 4,096 frames are retained. A bad later frame or missing trailer releases all images and temporary collections before returning an error.

## GIF first-frame storage

[The header reader](../src/image/gif/reader.gown) reads the screen descriptor and at most 768 global color bytes. A configuration owns the converted palette. [The frame reader](../src/image/gif/frame.gown) checks screen bounds before allocating a pixel buffer. Each frame gets its own palette, including transparent entries added for an out-of-range transparent index. Compressed storage is bounded by MaxDataBytes. Interlaced frames use one extra index buffer while reordering rows. The caller keeps the reader and any remaining bytes.

## PNG output storage

[The encoder](../src/image/png/writer.gown) borrows the image for reading and the writer exclusively. Four row buffers hold the current row, the preceding row, a trial filter and the best candidate. [The palette path](../src/image/png/palette.gown) packs indices into one reusable row. The writer stages compressed bytes in a local buffer. It applies the framed size limit before emitting IDAT in blocks of at most 32 KiB. A failed write stops the stream and can leave partial output. The caller retains both arguments.

## PNG pixel storage

[Decode](../src/image/png/decode.gown) validates the chunks through IEND using a 4 KiB scratch buffer. Consecutive nonempty IDAT chunks retain their length prefixes. A gap terminates the compressed stream. MaxDataBytes bounds the stored framing and payload. The temporary buffer and a private copy backing the inflater can coexist. The output has eight bytes per pixel up to MaxPixels. Two scanlines per pass hold the filtered data and previous row. These limits apply to individual data structures. They do not cap total process memory. Failure returns a zero image. Success yields a fresh NRGBA64 that outlives all input borrows.

## PNG metadata

[DecodeConfig](../src/image/png/reader.gown) borrows the stream exclusively. A 4 KiB buffer handles metadata and skipped chunks. The decoder checks header dimensions using the eight-byte pixel bound, validates checksums and reads at most 768 palette bytes and 256 alpha entries. [Config](../src/image/config.gown) owns the model name and its converted table. There is no pixel allocation during this operation. Errors release temporary buffers and return an empty configuration.

## Planar image storage

[YCbCr](../src/image/ycbcr.gown) gives Y, Cb and Cr distinct allocations. NYCbCrA embeds that owner and adds a full-resolution alpha plane. The constructors check the combined size before allocating. Bad dimensions use the allocation trap. Coordinates are divided before subtracting the scaled minimum, including for negative bounds. Pixel reads check the actual buffer lengths and strides. The offset methods return unchecked indices. Opaque ignores padding in alpha rows.

## Drawing and palettes

[Paletted](../src/image/paletted.gown) owns a table and an index buffer. The table moves once at construction. [Uniform](../src/image/names.gown) stores four 16-bit values inline. The generic [drawing path](../src/image/draw/draw.gown) clips before reading or writing and uses integer premultiplied channels. Sources and masks are read-only. DrawWithin uses a single exclusive loan and chooses the scan direction from the relative source and destination origins. [Dithering](../src/image/draw/floyd.gown) retains two rows of errors with a guard pixel at each end. All temporaries end at the call boundary.

## Image storage

[New image buffers](language.md#images-pixels-and-rectangles) allocate a single zeroed byte slice. Constructor checks cover coordinate ordering, signed subtraction, multiplication by channel width and total byte count. The checked allocator handles invalid sizes before acquiring storage. PixOffset gives an arithmetic result only. Accessors validate the coordinate, stride, column and remaining row capacity before indexing. The 16-bit formats store the high byte first. Padded rows are supported. Opaque skips padding and checks both bytes of a 16-bit alpha.

## Color and palette ownership

[Colors](language.md#converting-colors-and-choosing-a-palette) are value records. Operations on a shared Color interface read premultiplied RGBA channels without retaining the caller. Each Palette owns one buffer with four integers per entry. A nonpositive size or a size that exceeds the checked buffer limit yields an empty table. Set takes an exclusive reference and copies the channel values. At and Convert return independent RGBA64 values with a success flag. Index compares squared distances including alpha and keeps the first tie. The standard palettes are rebuilt on each call so one caller cannot change another's table.

## ZIP writer lifetimes

A [ZIP writer](language.md#writing-zip-and-zip64-archives) holds an exclusive destination loan. The returned entry holds a second exclusive loan on the writer until the last entry use. This applies through an io.Writer adapter or another stream layered on the entry. A name or comment loan ends at the call. A moved FileHeader keeps its owned fields until the member is finalized or abandoned.

Only the active member needs compression state. The default DEFLATE level is five. The writer processes at most 65,535 input bytes per step and stores directory records in a growing buffer until Close. It retains the first output failure and checks partial writes. The caller closes the archive explicitly or registers a deferred Close. Releasing an unfinished writer frees its buffers and header fields without additional I/O.

## ZIP member lifetimes

[NewReader](language.md#reading-zip-and-zip64-archives) borrows ReaderAt only while validating the archive and saving compressed bytes. The directory count must fit the available region before reading entries. Each allocation for a variable-size body grows from actual input in chunks of at most 32 KiB. Claimed uncompressed sizes never drive allocation. The directory, compressed data and temporary storage still consume memory proportional to actual input. The file convenience function also reads the complete host file.

An opened Member owns a copy of the compressed bytes. A DEFLATE stream adds its bit state and rolling 32 KiB window. Read keeps the compressed cursor, expanded length and CRC-32 across calls. Raw reads skip checksum validation. Closing a member releases the buffers and subsequent reads return fs.ErrClosed. Closing a ReadCloser releases the directory and its member snapshots. There is no shared mutable cursor.

## Tar entry boundaries

[Tar streams](language.md#reading-and-writing-ustar-archives) own two counters and one 512-byte block. Input and output stay exclusively borrowed to last use, including any deferred writer cleanup. The reader discards unread payload in chunks of at most one block. It checks the checksum, field bounds and ASCII bytes before constructing owned strings. Next transfers a Header value that can outlive the reader. Use its fields only on success.

The writer formats a borrowed Header into its private block. It can accept a corrected header after validation fails. An overlong body writes the allowed prefix and returns ErrWriteTooLong. Missing bytes prevent Flush. Close attempts final padding and two zero blocks and invalidates the writer. Always check the result when the destination matters. No entry allocates storage proportional to its declared size.

## Bzip2 block storage

[The bzip2 reader](language.md#reading-bzip2-streams) owns 904,480 integer slots and 32,768 bytes. The integer workspace holds 900,000 transform rows, six decoding trees, the symbol list, checksum table and counters. The selector buffer reserves one byte for input scratch. Every file header sets a block limit in units of 100,000 rows. A smaller advertised block still enforces that limit. The reader never stores the full expanded output unless the caller requests it with a helper such as io.ReadAll.

Transform rows combine a byte with the next row index. Repeated bytes are emitted directly to the destination. Match counts and checksums survive short reads. The block CRC covers the expanded bytes, and the file checksum combines the expected CRC of each block. A valid file may be followed immediately by another. Storage is released after the reader's last use and the caller keeps the source.

## Gzip member boundaries

[Gzip](language.md#reading-and-writing-gzip-streams) uses the same workspace and endpoint loans as zlib. Each member starts with an empty DEFLATE history, a zero CRC and a zero byte count. Only the low 32 count bits are stored in the trailer. The reader reuses the window for header bytes before starting a member and for the trailer after finishing one. Name and comment fields include their terminating byte in the header CRC and have a 512-byte limit each. A long extra field consumes several bounded reads.

A failed checksum or size ends reading even if some bytes were delivered. Read through EOF to validate all members. In single-member mode EOF leaves the source positioned immediately after the trailer. Close reports an underlying DEFLATE failure. The writer emits a portable OS byte of 255 and a zero modification time. Its first output error prevents any further use of the sink. A successful Close emits the trailer once and permits a later Close or Flush to return nil.

## Zlib framing and storage

[Zlib](language.md#reading-and-writing-zlib-streams) adds a running Adler-32 value to each DEFLATE state. The writer also records a pending header and optional dictionary ID. The digest starts at one and covers the uncompressed data. The reader checks the compression method, window size, header check and any dictionary ID before allocating the DEFLATE history. Input errors survive a simultaneous final DEFLATE byte. Once inflation ends, the reader reuses the window for the big-endian trailer. Further reads return the terminal status without touching subsequent bytes.

Construction borrows the endpoint until the stream's last use. A discarded or failed stream releases its own storage. Dictionary loans end during construction. Closing a reader early leaves the trailer unchecked. Successful writer Close emits a single trailer. Dropping the writer only releases its workspace.

## DEFLATE writer storage

[Raw DEFLATE writers](language.md#writing-raw-deflate-streams) use the compressed stream layout with an exclusive sink reference, an integer workspace, a byte workspace and a retained error. The integer workspace grows with the level's needs. Stored blocks skip the token and match tables. The Huffman-only mode skips the hash chains. The byte workspace separates a 32 KiB history, a block of up to 65,535 input bytes and output space for the block and framing. A preset dictionary contributes at most one history window. Valid construction finishes copying it before returning.

A fallible constructor returns the owned workspace and status together. Only a bound writer retains the loan. Failed constructors keep the error and empty workspaces. Flush emits a byte-aligned empty stored block. Close marks that block final. The first output error persists and prevents further writes to the sink. Destruction releases the buffers without invoking the sink. A deferred Close or Flush keeps the sink borrowed through scope exit.

## DEFLATE reader storage

[The raw DEFLATE reader](language.md#reading-raw-deflate-streams) owns a circular 32 KiB history with one extra input byte and a table of state, code lengths and canonical symbols. A preset dictionary contributes only its last window of bytes. Its loan ends when the constructor returns. The source remains borrowed exclusively. Decoding checks each distance against initialized history before copying. A byte copied by an overlapping match can supply a later byte in the same match. Short destinations suspend the remaining length and distance.

The reader consumes no trailer bytes, preserves an input error delivered with data and retains the terminal status for subsequent reads and Close. The caller keeps ownership of the source. Close returns nil for EOF and preserves read failures. Use a finite destination or a bounded reader when the expanded size is unknown.

## LZW stream storage

[A reader or writer](language.md#compressing-data-with-lzw) owns an integer slice for its state and dictionary, a byte slice for scratch space and an exclusive loan of the endpoint. The writer keeps 16,384 hash slots with a 4 KiB output buffer. It validates all literals in a call before accepting them. A clear code resets the dictionary without reallocating it. The reader uses 4,096 entries, an 8 KiB expansion buffer and a single input byte. It expands each code iteratively, delivers buffered output before an error and keeps a read error delivered with a byte until that byte has been processed.

Close never closes the underlying stream. A deferred Close runs before automatic buffer release and extends the endpoint loan through cleanup. Automatic release alone does not emit the writer's final code. The reader stores its own error separately from the source error so a valid end code in a final byte can complete the stream. Limit output when decompressing data of unknown size.

## Gob storage and stream lifetimes

[Each gob handle](language.md#encoding-basic-values-with-gob) keeps a pointer to a borrowed stream interface. The handle cannot escape its scope, transfer to a worker or alias the endpoint while live. A method reborrows that interface for one call. The Gown encoder writes one owned length-prefixed message. The decoder consumes one declared frame at a time. It rejects lengths of 8 GiB and above, reads in chunks of at most 32 KiB and grows storage only as input arrives. The final payload can still require substantial memory. Bound untrusted streams separately with io.LimitReader.

The decoder checks the wire type, singleton field, value bounds, text validity and end of the message before assignment. Only the two private byte and string decoders may replace an owned destination through their second parameter. Callers must supply a whole owner or its owned field. A failed decode leaves the value intact. Neither handle closes the underlying stream.

## JSON v2 storage

[The four operations](language.md#encoding-json-with-encodingjsonv2) use checked Gown adapters. The decoder validates the entire input with jsontext before extracting fields. Unknown members can therefore be skipped without a second recursive parser. Decoding into temporary owners keeps the caller's value valid on syntax, shape or read failure. Null initializes a fresh zero value. Assignment transfers ownership only after the final delimiter. MarshalWrite releases the encoded buffer on success and on write failure. UnmarshalRead releases all bytes collected from a finite reader on either path.

## Template tree storage

The [template parser](../src/text/template/parse/lex.gown) records byte positions before trimming. A tree owns its original text, root list, nodes and terms. Each explicit copy owns fresh storage. The interpreter compiles offsets from a private tree and discards that tree once it has checked every operation. Editing an unrelated tree supplied by an application cannot change the executable offsets. Delimiter changes apply to future parses. A failed parse releases temporary storage and preserves the last compiled program.

## Text scanner storage

[Scanner.Init](../src/text/scanner/scanner.gown) reads through io.ReadAll. The source loan ends when Init returns, including on partial reads with errors. The scanner owns the resulting bytes, file name and last error message. Private byte indices track the start, end and lookahead position independently of user edits to the public Position. TokenBytes, TokenText and Pos return independent owners. Initializing again drops the previous byte buffer and error text. A custom identifier predicate runs synchronously and has no stored state.

## Tab writer storage

The [adapter](../compiler/gownc/src/llvm/tabwriter.ll) stores a bytes.Buffer, a destination reference and seven integers inline. It checks numeric options before constructing the writer. Each call borrows the integer array for its duration. The [formatter](../src/text/tabwriter/tabwriter.gown) groups consecutive tab-terminated cells in adjacent rows, counts code points and emits padding in chunks. Its temporary text and cell tables belong to the call. Flush clears the pending block even on error. Dropping the writer releases its buffer without writing.

## Canonical JSON storage

[Canonicalize](../src/encoding/json/jsontext/canonical.gown) validates the complete input and builds a temporary result. Decimal conversion uses the std services. Two explicit stacks store object boundaries and member positions. When an object closes, sort indices by the decoded UTF-16 key bytes. Objects already in order skip the final copy. A reordered object occupies the same byte range, so outer offsets remain valid. Assign the completed result only after success. Repeated sorting of nested objects can copy a value once per enclosing object.

## Raw JSON value storage

A [JSON value](../src/encoding/json/jsontext/value.gown) owns a byte buffer and remembers whether any nonempty input has been stored. A fresh value marshals as null. Reloading it after a nonempty value can produce an empty but present encoding. The validation pass compacts input into scratch space. A second pass decodes and minimally quotes strings. Each object receives its opening byte offset as an identifier. A map holds the identifier and quoted name together, so an escaped NUL cannot terminate a key and equal names in distinct objects remain independent. The scanner and this pass each use an explicit stack. Scratch storage grows with the document and its decoded names. A failed format preserves the original owner.

## JSON string buffers

[JSON string quoting](../src/encoding/json/jsontext/quote.gown) transfers the destination owner on entry, even when the operation fails. The byte source stays shared. The text wrappers copy a string into a local buffer before invoking the byte path. The decoder reads up to six bytes of lookahead per UTF-16 unit. When the second unit is malformed, it emits U+FFFD for the first and resumes at the second. A truncated but otherwise possible pair returns the replacement with `io.ErrUnexpectedEOF`. Invalid UTF-8 in a complete string produces replacement bytes and an error. Syntax errors can supersede earlier encoding errors.

## Template escape writers

The [HTML and JavaScript helpers](../src/text/template/funcs.gown) hold an exclusive writer loan until the last write. Each writer borrows unchanged spans directly. HTML entities use five bytes of scratch space. JavaScript rune escapes use up to eight bytes for a backslash, u and four to six uppercase hexadecimal digits. ASCII control characters emit the prefix and each hex digit in separate calls. Even an empty trailing span reaches the writer. The functions ignore short writes and errors. Applications that need to check delivery can escape to an owned string and check the subsequent write.

## Regular expression name storage and replacement

Character classes grow from the front of the compiled table. Name offsets occupy two integers per capture from the back. Each pair points into the owned pattern. [SubexpNames](../src/regexp/names.gown) clones the names. Reloading compiles a temporary expression before replacing the owner.

[Replacement](../src/regexp/replace.gown) collects match positions before calling any mapper. Storage includes one row per match. Only templates with a dollar sign request capture rows. Numeric references consume ASCII digits. A longer sequence of Unicode letters, digits and underscores forms a single name. Duplicate names select the first participating capture.

## Regular expression capture storage

The [compiler](../src/regexp/compile.gown) records opening and closing offsets with instruction arguments `2*k` and `2*k+1` for group k. A capture cannot change which path matches. [Submatch search](../src/regexp/submatch.gown) first locates the complete match and then follows the same priorities once per group. Each replay starts at the known byte boundary with the preceding rune available for context. The queues store one offset pair per dense entry and one per pending branch. Reusing them limits scratch space to the program size. Search time grows with the number of groups. Output storage grows with the number and size of the returned captures.

## Regular expression compilation and execution

[Compile](../src/regexp/compile.gown) reserves at most three instructions per pattern byte plus the fail, empty and success slots. Each instruction occupies three integer words for operation, destination and argument. The class buffer reserves two words per pattern byte. A group stack holds seven integers per open group, including a capture number and two flags for empty matches. Compilation rejects input above 65,536 bytes or 1,000 open groups and releases partial storage on a syntax error.

[Search](../src/regexp/exec.gown) borrows the expression and either a byte slice or a string. Two queues alternate on decoded rune boundaries. Each stores a dense list of instructions and match starts, a sparse map from instruction index to list position and a stack for pending alternatives. Clearing the count invalidates stale positions. Even an empty cycle visits each instruction at most once per input boundary. Add the start instruction at each boundary until there is a candidate. A boolean search can then return immediately.

The first successful thread discards lower priority paths while earlier ones continue. Longest retains all candidates with the same or an earlier start. [Repeated searches](../src/regexp/find.gown) reuse the queues and inspect the preceding rune at each restart. Skip an empty match that immediately follows the previous result. Advance by one decoded character after an empty match at the current position, including a single invalid byte. Both queues are released on return.

## Regular expression instructions

[QuoteMeta](../src/regexp/regexp.gown) only splits at ASCII metacharacters. A string builder copies the plain prefix and escapes the remaining text. The returned string always owns its storage. [Instruction matching](../src/regexp/syntax/prog.gown) borrows the rune buffer. Each singleton with FoldCase follows unicode.SimpleFold until it returns to the original value. Up to four pairs use a linear scan. Larger tables use binary search. Positions count pairs. Empty assertions inspect adjacent code points without consuming either one.

## CSV batches

[ReadAll and WriteAll](../src/encoding/csv/batch.gown) use the same buffered state as Read and Write. Each accepted record moves into the output slice. An error releases all accumulated rows and any partial record. An empty input returns an empty slice with no error. WriteAll iterates over shared row references and returns immediately on a failed Write. Otherwise it flushes even for zero records and returns the writer's error.

## CSV input

[Read](../src/encoding/csv/reader.gown) consumes whole physical lines, keeps original byte counts and normalizes CRLF even in quoted fields. EOF with pending bytes completes a line. An incomplete quoted field produces ErrQuote unless LazyQuotes allows the abrupt end. A malformed field leaves the completed prefix available. A field count error retains the complete row. An underlying read failure remains observable with any completed fields. Lines, fields and rows release their temporary storage on every return.

The [reader wrapper](../compiler/gownc/src/llvm/csv-reader.ll) owns its buffered reader and the last position table. Each entry stores a line and byte column. FieldPos checks the index before multiplying by two. InputOffset reflects consumed bytes, excluding unread bytes in the buffered reader. Resetting or closing the caller's input is outside the reader's responsibilities.

## CSV output

[NewWriter](../compiler/gownc/src/llvm/csv-writer.ll) wraps the existing 4,096-byte buffered writer and initializes Comma to 44 and UseCRLF to false. [Write](../src/encoding/csv/writer.gown) validates the delimiter first and borrows each UTF-8 field through the call. The first buffer failure remains observable through Error. Flush forwards pending bytes and keeps the failure for inspection. Dropping the wrapper releases its own buffer without an implicit flush or a close of the caller's destination.

## JSON formatting

[Compact and Indent](../src/encoding/json/indent.gown) share the input and borrow the output exclusively. Both run Valid first. An error leaves the caller's accumulated bytes untouched. An input from the same buffer conflicts with the write even if there is spare capacity. The formatter copies quoted strings verbatim. HTMLEscape accepts arbitrary input including NUL and malformed UTF-8, so use Buffer.Bytes for binary output. MarshalIndent shares the typed input, prefix and indentation for the call. It moves temporary encoded bytes into the formatter and returns independent storage.

## JSON syntax validation

[Valid](../src/encoding/json/scanner.gown) borrows its input and retains no views. It pushes one closing byte per nonempty container, reuses slots across siblings and releases the stack on every exit. The input length bounds the scan. Nesting never grows the native call stack. The scanner consumes number spellings without conversion and checks string escapes without constructing decoded strings.

## XML element snapshots

[StartElement.Copy](../src/encoding/xml/tokens.gown) copies the two name strings and clones the attribute slice. The clone includes every attribute name and its value. End retains only the matching name. ProcInst.Copy duplicates the target and its arbitrary instruction bytes. All three methods borrow their receiver and return independent owners. SyntaxError.Error returns an owned line-numbered message.

## XML text output

[EscapeText](../src/encoding/xml/xml.gown) scans a borrowed byte slice with utf8.DecodeRune. Literal runs are borrowed directly for each Write, including the empty run before a leading escape and after a trailing escape. The first replacement allocates one five-byte scratch slice. Each subsequent call borrows only the populated prefix. A valid encoded U+FFFD remains part of its source run. Invalid bytes and excluded XML characters each emit a replacement character. A write error releases the scratch owner and reaches the caller immediately.

## Error values and JSON decoding

An `error` is a copyable status with `nil` for success. `errors.New` accepts a literal and returns a reference to static message storage. A call site can reuse the same message. Compare against `nil` to check the status. The [error helpers](../compiler/gownc/src/llvm/error.ll) store a static cause, an optional literal prefix and an optional input position. `fmt.Errorf` replaces the prefix and retains both the cause and position. `errors.Is` compares the cause pointers and positions. Dynamic messages and full chains remain open.

The bundled [integer decoder](../src/encoding/json/json.gown) is written in Gown. `json.Unmarshal(data, &mut n)` borrows the input and updates `n` after validating the entire token. It accepts the signed 64-bit minimum by accumulating a negative value. For [unsigned outputs](../examples/json-uint32.gown), the decoder rejects a leading minus before scanning and checks the upper bound before conversion. A negative sign on zero is an error for `uint32`. A malformed or out-of-range integer leaves the old destination untouched. The decoder uses no additional heap allocation.

The [object scanner](../src/encoding/json/object.gown) decodes JSON escapes, checks UTF-8 and rejects embedded NUL. The [typed adapters](../compiler/gownc/src/sema/json.rs) construct nested records, arrays and string-key maps with independent owners. All input must be valid before the destination is replaced. A failed conversion releases partial strings, records, buffers and map entries. Fixed arrays must have the exact destination length. A top-level collection requires an owned destination. A limited view cannot release or replace its backing allocation.

The [encoder](../src/encoding/json/encode.gown) emits integer digits using negative magnitudes to cover the minimum integer. Quoting escapes control characters, HTML delimiters and both Unicode line separators. It uses an owned output buffer. Sorting a map copies each key, creates an array of indexes and insertion-sorts it by unsigned UTF-8 bytes. Worst-case sorting takes quadratic comparisons. Empty maps and slices encode as empty objects and arrays.

A [typed cause](../compiler/gownc/src/llvm/issues.rs) associates a static message address with a kind and a schema path. `errors.As` checks the cause of the original or wrapped error against these addresses and copies the descriptor pointer into a `json.DecodeError` on success. A same-text message from user code cannot impersonate it. `Path()` returns a fresh owned string. `Kind()` and `errors.As` allocate nothing. This first typed target handles schema locations. Runtime array indexes and map key names are absent from paths.

The [ASCII85 and Base64 decoders](language.md#base64-buffers-and-strings) store the original input byte position in the status. [Typed extraction](../compiler/gownc/src/llvm/codec-error.ll) compares the corresponding private cause, writes the zero-based offset through an exclusive borrow and returns true. A failed match preserves the target. The status owns no buffer and retains no input loan.

### Signed decimal conversion

[`strconv.Atoi(text &string) (int, error)`](../src/strconv/strconv.gown) reads the complete input once, uses constant space and retains no borrow. Both failure paths use static error messages. The decoder accumulates a nonpositive integer, checks the next digit against the appropriate limit and stops arithmetic on overflow. It continues checking the remaining bytes so malformed syntax takes priority. Invalid syntax returns zero. A range failure returns the nearest signed 64-bit endpoint.

### Borrowed string subranges

Every [UTF-8 slice](../examples/text-slices.gown) uses a borrowed descriptor. A capacity greater than the byte length means that a trailing zero is available. Only a slice ending at the source's end can inherit that property. The [print helper](../compiler/gownc/src/llvm/print_text.ll) uses `puts` for terminated strings and emits exactly the selected bytes followed by a newline otherwise.

The [file adapter](../compiler/gownc/src/llvm/file.ll) passes terminated paths directly to `fopen`. For an empty path it passes a static empty C string. A nonempty path ending before the terminator needs a temporary NUL-terminated copy for this C call. The adapter saves the error number before releasing this storage on failure. It also releases the copy on success. Ordinary slice creation, comparison, printing and forwarding have no allocation cost.

### Explicit string copies

[`strings.Clone(text &string) string`](../src/strings/strings.gown) returns the zero string for an empty input. Otherwise the runtime copies the input bytes into one new allocation with a trailing zero. The caller owns the result, and the call retains no borrow. Allocation failure follows the buffer trap path. The private helper in this package accepts only a shared string. Users cannot call it or pass unvalidated bytes.

### Unicode white space

[`strings.TrimSpace`](../src/strings/strings.gown) reads from both ends, skipping the 25 code points in the Unicode 17.0.0 `White_Space` table. It preserves U+180E. The [width helper](../src/internal/space.gown) checks at most three bytes per candidate. A four-byte character always ends the scan on its side. The result is a shared string slice. The implementation uses constant space and examines only the edges up to the first non-space character on each side.

[`bytes.TrimSpace`](../src/bytes/bytes.gown) uses the same width helper. Invalid UTF-8 remains in the result. The reverse scan consumes a suffix only if its complete byte count equals the width of a recognized space. The view can start at the input end when every byte belongs to a space. Neither trimming function allocates.

### Single-byte searches

[`IndexByte` and `LastIndexByte`](../examples/index-byte.gown) borrow a string or byte buffer for one scan. An integer needle must fit in one byte, even on empty input. The functions return the first or last byte offset, or −1. They make no allocations and need constant auxiliary space. Both packages support `alloc` and `std`.

### Shared string searches

Search functions in the [`strings` package](../src/strings/strings.gown) accept two `&string` arguments in `alloc` and `std`. Either argument can refer to the same owner. First and last search return an `int` byte offset. Containment, prefix and suffix checks return a `bool`. Calls keep no reference and use constant extra space. The substring searches compare each candidate byte window and may examine the full pattern at each position. Empty patterns match both ends.

`strings.Compare(a, b &string) int` compares unsigned bytes until a difference or the end of an input. Equal prefixes are ordered by length. It returns `-1`, `0` or `1` without allocating or retaining a reference. The comparison stops before indexing past the shorter string.

`strings.Count(text, part &string) int` advances by the full pattern length after a match and one byte after a miss. With an empty pattern it counts each UTF-8 leading byte and adds one for the end. Valid strings need no separate decoding buffer. Both paths allocate nothing.

## Owned strings and host file reads

[Owned strings](../compiler/gownc/src/llvm/string.ll) store UTF-8 bytes followed by a zero outside their logical length. A direct literal argument to `&string` uses static storage. A named owner moves like a buffer. Embedded NUL is rejected. Printing, equality, length and indexing only read the string.

[`os.ReadFile`](../compiler/gownc/src/llvm/read-file.ll) reads binary bytes from a borrowed path with `fopen` and `fgetc`. A failed open requires no close. Each successful open has one `fclose` after reading. A read or close error releases partial storage and returns an empty buffer. The caller owns a successful result. Missing files produce `os.ErrNotExist`. A wrapped missing-file error still matches this sentinel. Host file support targets Windows, Linux and macOS. The [platform notes](platform-abi.md#release-hosts) describe how each C runtime reports errors. Windows currently uses narrow C paths, so use names representable in the active system code page. Allocation failure still traps.

## Embedded data

Every embedded binding uses a private constant descriptor. Functions in the same package share its address. The [FS record](../src/embed/embed.gown) borrows immutable tables of name and byte descriptors. Dispatch a read by binary search and clone only the matched data. No runtime file operation is required. The compiler never schedules cleanup for static storage. The caller owns each successful ReadFile result.

[ReadDir](../src/embed/embed.gown) finds the first path with the requested prefix. Only the matching range contributes children. The temporary map stores byte lengths for files and a negative marker for directories. Sorting the collected names handles a directory such as `a` before a file such as `a.b`. The returned slice owns its entries and each [metadata snapshot](../src/io/fs/readdir.gown) owns its name. The listing reads sizes from descriptors without copying file contents.

A missing non-root path in an empty FS cannot have descendants. Return immediately before building a directory prefix. This keeps the [embedded binary and text test](../tests/pass/go-embedded.gown) at three acquisitions and releases in each native build.

An [open embedded file](../src/embed/open.gown) stores a copy of its bytes. A directory stores sorted names and sizes. The cursor belongs to the handle. An empty name marks the invalid zero value. The seek implementation checks both bounds before adding the offset, including large positive and negative deltas. A valid handle can be closed repeatedly. Scope cleanup releases the owned buffers. No host path is reopened.

[Embedded metadata](../src/embed/open.gown) uses the same name lookup as Open. A regular file lends its byte descriptor to the size helper. A directory only needs a prefix lookup. Move the newly allocated base name into FileInfo. A directory entry or open handle that still needs its name supplies an explicit clone instead. Looking up the root of an empty FS succeeds. All other missing paths return ErrNotExist. The [borrowed interfaces](../src/io/fs/stat.gown) can also represent providers where Stat follows a link and Lstat reports the link itself.

[WalkDir](../src/io/fs/walk.gown) borrows the provider, path and visitor. Each recursive call keeps its directory listing alive until its last child returns or a visitor stops the walk. The callback can inspect an entry without a copy. A failed Stat supplies a zero entry. A failed ReadDir calls the same visitor again before descending into any partial results. A visitor can stop with either of the two distinct package errors. Skipping a file ends the sibling loop. Provider names must be single valid children. Traversal assumes a finite tree and uses one native call frame per level.

[Directory globbing](../src/io/fs/glob.gown) holds a shared provider and pattern for one call. It checks syntax before reading a directory. The iteration retains the current paths and builds the next level one directory at a time. Ignore entries returned together with a read error. Drop each listing after using it and release the previous level on replacement. The final slice owns every result. The 10,000-level check applies to separators following the first pattern operator, including escapes. Traversal never calls itself recursively.

## Environment lookup

[os.Expand](../src/os/env.gown) scans the borrowed input once. It lends a UTF-8 slice for each shell name. Each returned replacement has its own owner, including when the mapper returns an independent copy of the name. The replacement is released after its bytes have been appended. No shell runs and no recursive expansion occurs. ExpandEnv supplies Getenv as the callback.

The [POSIX binding](../compiler/gownc/src/llvm/env-posix.ll) materializes a terminated copy of the exact key slice and copies the value before returning. The [Windows binding](../compiler/gownc/src/llvm/env-windows.ll) converts a key to UTF-16, queries the needed space, rejects an enlarged second result and returns UTF-8 bytes. The empty internal key requests GetTempPathW. Public lookup rejects an empty key. The [os package](../src/os/env.gown) validates text before returning an owner. Never retain a host pointer. No setter runs in these paths.

## Binary file output

[File writes](../compiler/gownc/src/llvm/write-file.ll) use binary C streams. `os.Create` opens with `w+b`. `Write` borrows the source and sends exactly its length to `fwrite`. An empty slice needs no system call. The method returns a partial count on a short write and prefers a stream error over the count mismatch. A successful buffered write may still fail at `Close`. A consumed handle will never reach `fclose` again, including during automatic cleanup.

[WriteFile](../src/os/file.gown) accepts decimal creation permissions and attaches a binary write stream to the opened descriptor. A failed attachment releases the descriptor. It closes after a failed write and prefers the earlier error. It claims no atomicity. A failed operation can leave a truncated or partial file. As with reads, the Windows adapter expects paths representable in the system code page. File contents can contain arbitrary bytes.

The [path package](../src/path/path.gown) processes slash-separated UTF-8 names in memory. Cleaning uses a byte buffer bounded by input length. The result copies whole elements into an independent string. The extension is a shared view.

## Resources and errors

The [FirstLine example](../examples/first-line.gown) uses [host file handles](../compiler/gownc/src/llvm/file.ll).

1. A failed `os.Open` returns an error and an inactive handle. No close is attempted.
2. After acquisition, register `defer f.Close()` on the owned local. An [owned record](../examples/deferred-cleanup.gown) may also reserve its designated fallible method.
3. `bufio.NewScanner(&mut f)` borrows the file. After `Scan`, `Text` returns an owned string that can survive the function. The view from `Bytes` must reach its last use before the next scan.
4. On success and error returns, prepare results and end borrows. Destroy dependent objects first, run deferred calls in reverse order and release remaining active owners. Skip handles that were explicitly closed.
5. Check a fallible close directly if its result affects success. Use the outer function block for both file and record reservations. A deferred call discards the result and uses the final state of the reserved owner.

For [user-defined owners](../examples/cleanup.gown), `@drop(Method)` schedules a shared method on each initialized value. The method can return a single `error` or have no result. The name `Close` alone has no special effect. Let the method handle an inactive or partially initialized resource by inspecting the fields. After it returns, the compiler closes remaining file fields and releases strings. The method cannot consume the receiver or move out its owned fields. To observe an error, [call the fallible method directly](../examples/fallible-cleanup.gown) on an owned local. The call returns the method's status after releasing all fields. As in automatic cleanup, later file-field close errors are discarded. A failed call consumes the same resources as a successful one. A trap can interrupt cleanup and has no recovery path.

The [interface adapter](../compiler/gownc/src/llvm/interfaces.rs) stores a borrowed receiver followed by a pointer per method in sorted name order. Its lifetime is local to the caller. Adapting a larger interface to a subset selects existing method pointers and the same receiver. A direct reborrow of the same interface reuses its table. Each call uses one indirect function pointer. No heap storage or clone is needed for dispatch.

The [copy loop](../src/io/copy.gown) requires a nonempty scratch buffer. It checks the read count before slicing, writes only the returned prefix and counts completed bytes. Invalid counts and short writes are errors. A write failure takes precedence over a simultaneous read error. A hundred consecutive empty reads without error report a stalled reader. `io.Copy` allocates 32 KiB of scratch storage per invocation and releases it after the copy. `io.CopyBuffer` borrows caller storage instead.

The [buffered reader](../src/bufio/reader.gown) owns a fixed read window. Track the unread interval, the last byte, the previous rune size and a pending error. A short read can deliver data and an error together. Return buffered bytes first. A large read bypassing an empty window delivers its status immediately. Invalid counts fail before indexing. Refills stop after 100 consecutive empty reads.

Peek, ReadSlice and ReadLine return offsets into that storage. The runtime constructs a checked view and passes the status and optional prefix flag separately. Only the reader releases the underlying storage. A borrow of the view keeps the reader and its input live. Refill can slide unread bytes to the front after the last use of the view.

ReadBytes stores full fragments in owned buffers and copies the last fragment directly into the sized result. ReadString validates the joined bytes before constructing text. WriteTo consumes exactly the bytes accepted by the destination. It resets both undo markers, drains buffered bytes and returns a pending read error before attempting a further read. The constructor records whether the source has a checked second method slot for WriteTo. A plain Reader never calls through that slot.

The [buffered writer](../src/bufio/writer.gown) owns its storage, queued byte count and first output failure. A single exclusive sink loan survives until the last use. An outer deferred flush keeps the writer and destination live across returns. The compiler rejects a close scheduled to run first. Releasing the writer only frees its storage. This lets callers handle flush errors before close.

The [scanner](../src/bufio/stream.gown) owns one byte buffer and stores offsets into it. Start at 4,096 bytes on demand or move a supplied slice into the scanner before the first scan. Its capacity becomes the initial read window. Move unread bytes down before growing, double the window up to the configured limit and release previous storage. A full window with a complete token needs no growth. A read can return several tokens with a terminal error. Drain those tokens first. Invalid counts and 101 consecutive empty reads set an error.

The [split rules](../src/bufio/scan.gown) produce a token interval. Byte mode preserves binary data. Rune mode can lend a static U+FFFD encoding. Line mode strips a trailing CR and validates text. Word mode handles Unicode separators. `Bytes` borrows the token until the last use. `Text` validates and copies it. The [configuration check](../compiler/gownc/src/borrowck/mod.rs) rejects a buffer or split change reachable after the first scan of that instance.

`ReadPartial` preserves both three bytes and `io.EOF`. `LoadUser` distinguishes malformed JSON from a missing file and returns strings that outlive the input. `UserName` reports single-row query errors at `Scan`.

## Offline HTTP dispatch

The [path matcher](../src/net/http/http.gown) compares method and path bytes in registration order. A [recorder](../compiler/gownc/src/llvm/http.ll) stores a status, one Content-Type, an optional redirect Location and a growing body. The mux owns its table. Each entry contains a static pattern pointer and a function pointer. Only file mounts append a second pair for the prefix and root. The recorder drops Location after dispatch. The server takes ownership and validates it before transmission. `PathValue` copies a bounded range of the path. Header replacement releases the previous value. After the callback, the recorder transfers the header, copies the body into a terminated string and releases its byte buffer. The [language guide](language.md) lists the supported signatures. [HTTP services](#http-services) reuse the recorder. Query parsing, URL decoding and general header maps remain open.

## Single-row test driver

The [SQL adapter](../compiler/gownc/src/llvm/sql.ll) stores the query and optional command function pointers in a copyable `sql.DB`. The query driver runs synchronously and receives a shared context, a shared query string and an integer. A zero database produces a missing-driver error. Results pair an owned string and an error. `Scan` consumes the pair and transfers the string only on success. Discarding a row or scanning a failed row releases its storage. The driver controls query interpretation. There is no SQL parser, database connection, cancellation service or connection pool.

A command callback borrows the query and a transient integer buffer. The caller evaluates arguments in order. The conversion helper keeps the first error. `Exec` tests this status before loading the callback. The buffer is released once on the common return path, including conversion failure, missing driver and driver failure. A copyable `sql.Result` holds two signed counts and the error. Its methods borrow the result. See [SQL conversion checks](testing.md#go-101-sql-commands).

### Files owned by records

An `os.File` field owns its handle. The field and any scanner borrowing it use the same host adapter as an independent file. Replacing or discarding a record closes each remaining active handle. Automatic closes discard their status, including on an error path. Keep a file as a standalone owner and use an explicit `Close` when the caller must handle a close failure.

## Reviewing public APIs

Record each API review with its acceptance and rejection tests. If a live service is unavailable, verify the independent contracts with local fixtures and identify what still requires a live service. Follow the [continuous workflow](../AGENTS.md#continuous-roadmap-work) for the remaining packages.

| Question | Example |
|---|---|
| Do names and calls feel familiar to a Go developer? | `slices.Sort(&mut ids)` and `db.QueryRowContext(ctx, q, id).Scan(&mut name)` |
| Who owns each argument and who may write? | `json.Unmarshal(data, &mut u)` reads `data` and changes `u`. |
| May callers retain the result? | Distinguish a `Bytes` view from an owned `Text` string. |
| What are the allocation, copy and failure costs? | Specify clone independence and whether a failed close may be retried. |
| What runtime is required? | Prohibit implicit heap fallback in `core`. |
| Can work outlive a request? | Reject lending a local response writer to detached work in `WriterEscape`. |

## Channel storage

A [channel](../compiler/gownc/src/llvm/channel.ll) has eight header words for the reference count, lock, capacity, head, count, closed flag, stride and optional cleanup function. Scalar slots use one word. A string or buffer occupies three words. A struct reserves one per integer field, three per string field and one for a custom cleanup flag when needed. Queue slots store descriptors directly, so transfer never duplicates a string or buffer allocation. The compiler and runtime check capacity against the slot width.

The sender and receiver use one aligned scratch slot per active function. At capacity zero the selection runtime transfers a value directly between two registered endpoints. The per-channel implementation uses a handoff slot and an acknowledgement. A pooled task keeps its scratch storage while parked. Native callers yield the host thread while waiting. Releasing the last handle walks only the occupied slots from the current head, including wraparound. Previously received slots hold no live owners. A drained receive starts with an inactive zero value.

A copy retains a handle. Operations retain the selected handle through argument evaluation. A close preserves queued values. The final release frees the queue through the selected allocator. The compiler emits these helpers only in modules that use channels.

## Selection

A module with no pooled launch, `select`, context or timer uses [per-channel locking](../compiler/gownc/src/llvm/blocking.ll). All other channel modules use the [selection runtime](../compiler/gownc/src/llvm/select.ll) for every send and receive so direct calls can rendezvous with waiting cases. One lock protects readiness tests, communication and registration. One registration on a blocked task's stack covers all its cases. A pooled task publishes the wait before unlocking and switches back to its scheduler after unlocking. The original worker can accept a wake even before the switch. Native callers yield before checking again. A matching task sets one winner, disabling the entire registration. The owner unlinks it under the lock before retrying or returning. Cleanup runs after unlocking. No references to an expired stack frame may remain in the list.

The compiler reserves scratch slots in the function entry block. Their space depends on the largest selection in that function. A seeded pseudo-random draw chooses among ready cases using reservoir sampling. The initial native-thread implementation serializes selection and scans waiting tasks. It makes no starvation or throughput guarantee.

## Cancellation and time

The [timer runtime](../compiler/gownc/src/llvm/time.ll) allocates a single channel with inline metadata for each derived context or timer. The root needs no storage. A child retains its parent. The cancellation function and each `Done` result retain the same state. The final release walks the parent chain iteratively. Dropping the last timer handle discards a pending tick without starting a thread.

Under the selection lock, observation checks the earliest ancestor event or local deadline. A canceled context closes its signal once. A due timer stores one timestamp and remains open after delivery. A scheduled waiter releases its worker until a peer commits a handoff or its timed retry becomes eligible. An unscheduled caller yields. Readiness depends on the monotonic clock. [Linux and macOS](../compiler/gownc/src/llvm/clock-posix.ll) sample the calendar separately with `CLOCK_REALTIME` ([Linux](https://github.com/torvalds/linux/blob/master/include/uapi/linux/time.h#L45), [Darwin](https://github.com/golang/sys/blob/master/unix/zerrors_darwin_arm64.go#L232)). [Windows](../compiler/gownc/src/llvm/clock-windows.ll) combines millisecond ticks and [GetSystemTimeAsFileTime](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getsystemtimeasfiletime). Convert [FILETIME](https://learn.microsoft.com/en-us/windows/win32/api/minwinbase/ns-minwinbase-filetime) from its 1601 epoch before storing a timestamp. Durations use nanoseconds on all hosts and resolution varies with the system clock.

[Windows zone lookup](../compiler/gownc/src/llvm/clock-windows.ll) reads [TIME_ZONE_INFORMATION](https://learn.microsoft.com/en-us/windows/win32/api/timezoneapi/ns-timezoneapi-time_zone_information) from [GetTimeZoneInformation](https://learn.microsoft.com/en-us/windows/win32/api/timezoneapi/nf-timezoneapi-gettimezoneinformation). Decode the recurring [SYSTEMTIME](https://learn.microsoft.com/en-us/windows/win32/api/minwinbase/ns-minwinbase-systemtime) fields explicitly. [Unix zone lookup](../compiler/gownc/src/llvm/clock-posix.ll) reads the offset and copies the printable abbreviation returned by `localtime_r` on [Linux](https://man7.org/linux/man-pages/man3/tm.3type.html) and [macOS](https://github.com/apple-oss-distributions/Libc/blob/main/include/_time.h). A host lookup failure gives UTC. Neither path exposes a host pointer to Gown.

## Detached calls

A checked [worker launch](../compiler/gownc/src/llvm/tasks.rs) transfers arguments to a typed packet. The compiler uses the host layout for its size and alignment. The caller retains channel arguments before launch. The worker reads the packet, frees it before calling the function and releases unused results on return. An empty packet needs no allocation. Borrowed arguments fail with `E207`. Unsupported launches fail with `E303`.

Only programs with launches need task support. Host builds use the [bounded scheduler](scheduler.md). Standalone IR and `--tasks native` use `task.start` with [POSIX threads](../compiler/gownc/src/llvm/threads-posix.ll) on Linux and macOS and [Win64 threads](../compiler/gownc/src/llvm/threads-windows.ll) on Windows. Each native launch costs one detached native thread and at most one packet allocation. A custom allocator must support concurrent calls and releases from a different thread. Allocation, start or detach failure traps. Returning from `main` ends the process and can interrupt pending operations and worker cleanup.

## Deferred calls

An unconditional registration keeps evaluated values in the current frame. For a registration in a nested block the [compiler](../compiler/gownc/src/sema/defer/queue.rs) builds a checked function taking only the saved values. The [runtime stack](../compiler/gownc/src/llvm/defer.ll) stores a link, the entry point, the number of earlier unconditional registrations and the argument values in a single allocation. Each return drains newer nested calls before each unconditional call, then drains the remainder. It releases each packet and any unused result once. A function without nested registrations needs no such stack.

## Test context ownership

The first [Context call](../src/testing/testing.gown) creates a cancellable context on the test's private slot. [The runtime](../compiler/gownc/src/llvm/test_context.ll) transfers the returned context to the caller and stores the cancel reference in the test. Subsequent calls retain the same context. A state that never requests Context allocates no signal. Lazy creation requires exclusive access to the test.

[Dropping the state](../src/testing/cleanup.gown) cancels the context before invoking registered callbacks and releases the cancel reference. Callers, child contexts and cleanup closures can retain their own references. The channel closes once, even when no callback was registered. Test process deadlines are separate from context cancellation.

## Test cleanup lifetime

[Cleanup](../compiler/gownc/src/sema/tasks.rs) validates a zero-argument function with no results and creates a one-shot owner for its captures. The [private test stack](../src/testing/cleanup.gown) takes that reference. Only the compiler can pass opaque handles between this code and the [invocation routines](../compiler/gownc/src/llvm/test_cleanup.ll). A borrowed TB and its T register on the same stack. An owned payload moves into its callback. A shared handle retains a reference. Capturing a local borrow or the test's mutable borrow is an error.

The test returns through ordinary defer processing. The [driver](../compiler/gownc/src/testing.rs) saves the outcome and ends the state scope before writing the result trailer. Dropping the state invokes the callbacks from last to first, releases each callback owner and then drops the stack. A function cannot keep a borrowed reference to its own registering test for another registration during cleanup. The first implementation requires direct registration.

## Formatting test diagnostics

The compiler recognizes the bundled T and TB receiver types, supplies the failure position to Errorf and Fatalf and packs arguments with the existing variadic call rules. The [methods](../src/testing/testing.gown) transfer the argument buffer to fmt.Sprintf. Each method borrows the rendered string for the corresponding ordinary operation, then releases it. The normal log buffer, helper attribution and termination paths handle both kinds of message. User methods with the same names keep their declared signatures.

## Returning from stopped tests

[FailNow, Fatal, Skip and SkipNow](../src/testing/testing.gown) record a stop request in the exclusively borrowed state. Failure and skip are independent flags. The [compiler](../compiler/gownc/src/sema/test_exit.rs) checks the state after the request and after direct helpers with a mutable test argument. The exit edge runs deferred calls and ordinary releases. TB borrows refer to the same concrete state. A function that could return a missing result through these calls fails with E205, including indirect calls.

The generated test entry always reads the state and sends the line, column and skip bit to the [driver](../cmd/gown/src/testing.rs). The driver validates all three fields. A failure wins over a skip. A skip alone succeeds and gets a SKIP line in verbose mode. Each subsequent test starts with its own state.

## Tracking marked test helpers

When the compiler sees a call to the bundled Helper method, [checked MIR](../compiler/gownc/src/mir/mod.rs) records the concrete and interface types. [LLVM lowering](../compiler/gownc/src/llvm/test_helpers.rs) brackets direct user calls taking exclusive borrows of either type. Each call stores a function number, line and column in the [test state](../src/testing/helper.gown). A borrowed TB supplies its already checked concrete receiver. The generated test entry and bundled library calls stay outside the trace.

Helper marks the current function for this state. A first failure walks outward through marked functions until it reaches an unmarked caller or the top-level test. Returning from a call restores the prior depth. The marks survive for subsequent invocations in the same test. The state owns and drops its buffers, including after recursive growth. No thread-local state or stack addresses are stored.

## Test attributes

[Attr](../src/testing/testing.gown) scans each UTF-8 key by code point using unicode.IsSpace. Values exclude CR and LF. Validation runs before checking verbosity. An invalid pair passes a quoted message and the call site to the existing failure latch. A valid pair prints one attribute line only under verbose testing. Attribute order has no semantic significance.

## Borrowed test helpers

A [test state](../src/testing/testing.gown) owns its pending output. A quiet success drops its log at scope exit. The first failure prints buffered messages before the failing message and preserves its call site. Subsequent messages print immediately. Verbose mode streams messages throughout. The [test driver](../compiler/gownc/src/testing.rs) supplies the selected name as a checked literal for that test binary. An ordinary program has no selected name.

The borrowed TB interface shares the concrete test state. The compiler recognizes only the bundled nominal types and supplies source coordinates for Fail and Error. Another package cannot provide a lookalike implementation or forge those arguments. The normal lifetime checks apply across forwarded interface calls.

## Testing mode

The [test driver](../compiler/gownc/src/testing.rs) compiles the same [testing package](../src/testing/) for ordinary and test programs. For a test build it sets three private constants on the bundled module before type checking, including when a dependency imported the package first. Constants belong to a single compilation. Standard source diagnostics use the original file and line. Local dependencies retain the same package indices for all commands.

The CLI parses flags before running tests, so Init can be repeated without registering or resetting any state. Short mode is advisory. The harness never silently removes a test because of this flag. There are no coverage counters yet. CoverMode and Coverage report the disabled state.

## Atomic pointer lifetimes

[Atomic pointer operations](../compiler/gownc/src/llvm/atomic_pointer.ll) retain an Int64 state in word two of a shared synchronization record. The caller's slot address is valid for the duration of the call. A literal nil has no slot. A non-nil target receives stable heap identity at first publication or worker capture. A read borrows the slot and holds its gate across both the atomic load and the reference increment. Replacement can then release the prior target safely. The gate is released before cleanup.

Swap transfers the old reference to its result. Store releases that reference. CompareAndSwap compares the shared states, releases the displaced reference on success and rolls back the offered reference on failure. An uninitialized counter with no shared state cannot match a literal nil. The final pointer release drops the remaining counter. A pointer cannot target another pointer, so this graph has no cycles.

## Atomic value publication

An [atomic.Value](../compiler/gownc/src/llvm/atomic_value.ll) uses a marker in word two and an integer in word three of a retained synchronization state. The first writer claims the empty marker, writes the data and sets the marker to present. The claimant executes no callbacks or scheduler calls between those steps. Competing first writers retry until publication. A reader can observe an empty cell before the first writer completes.

After publication, Store, Swap and CompareAndSwap update only the payload. Load and Swap return an integer and a presence flag. All integer bit patterns remain available. Only a literal nil in the comparison position selects the first-store operation. Nil replacements and noninteger stores fail type checking.

## Atomic counters

[Typed atomics](../compiler/gownc/src/llvm/atomic.rs) use the [reference-counted synchronization state](../compiler/gownc/src/llvm/sync.ll). A read of an untouched local returns zero. The first update or worker capture allocates a zeroed state. Capture retains it before starting the worker. Each task owns its local handle and releases it on exit. Only the aligned payload at word two is shared for scalar updates. The lifetime fields use separate words.

Loads, stores, compare-and-exchange and read-modify-write instructions use sequential consistency. Bool uses Gown's i64 representation. Arithmetic wraps at the declared width. Add returns the new sum and the bit operations return the old word. The standalone integer functions operate directly on a borrowed scalar. They cannot make a borrowed stack address outlive its owner.

## Context callbacks

[AfterFunc](../compiler/gownc/src/llvm/afterfunc.ll) retains the supplied context and a typed packet. A registration on an inert root or across a cancellation barrier needs no waiter. A cancelable registration schedules one waiter through the selected scheduler. A pool waiter yields while a native waiter sleeps between checks. Pending registrations live until a stop, cancellation or expiry. Keep a stop function or cancel the context when finished.

The waiter and stop function observe cancellation under the same selection lock. Only one can take the pending registration. A completed cancellation wins even if the waiter has yet to dispatch its worker. The waiter drops the lock before launching a callback. A stop never joins the callback. Repeated stop calls see the same state through retained handles.

A timer can reuse its captures when reset. A context registration runs at most once, so the [worker adapter](../compiler/gownc/src/llvm/afterfunc.rs) can also transfer unique owners. After a launch the worker owns those values. On a stopped registration the last reference releases them. The adapter retains a separate share of each shared handle during dispatch.

## Cancellation causes

The first observed [cancellation](../compiler/gownc/src/llvm/context.ll) fixes both a standard status and a copyable error. A timeout or deadline may supply an expiry error. Explicit cancellation wins if the timer has yet to expire and overwrites the pending cause. A zero error selects the standard status. Cause observes Err under the selection lock before reading the frozen error. Value wrappers share that source. WithoutCancel hides it.

The metadata stores the full error with its cause pointer, prefix and input offset. The pointers refer to immutable messages. An atomic sequence number breaks ties for explicit calls on hosts with coarse clock readings. Propagation copies both the winning error and its sequence to the child. Later calls cannot change either. A deferred cancel retains its original handle and evaluates the error at registration. Workers can copy an error status alongside the retained cancel handle. A borrow of a local error still cannot escape to a worker.

## Context deadlines

A [context deadline](../compiler/gownc/src/llvm/context.ll) has an immutable timestamp and a separate mutable event time. The former retains the caller's zone and any valid monotonic reading for Deadline. The latter records when cancellation or expiry wins. Timeout first constructs an absolute timestamp using Time.Add. If the parent already has a strictly earlier deadline, a regular cancelable child inherits it. Lookup stops at the closest deadline or a cancellation barrier.

Registration projects the timestamp onto the same monotonic clock as [socket deadlines](../compiler/gownc/src/llvm/net.ll). Widening wall-clock subtraction prevents an extreme date from wrapping. A zero time clears a socket deadline. An explicitly supplied zero context deadline is already expired. Clamping a past deadline to registration time preserves any earlier parent cancellation.

## Context values and cancellation barriers

A [context wrapper](../compiler/gownc/src/llvm/context.ll) retains one parent and stores an immutable kind, key and value alongside the [timing metadata](../compiler/gownc/src/llvm/time.ll). The two root handles are inert. Done and Err follow value wrappers to their original source. WithoutCancel stops that walk. A child with its own cancellation source observes only ancestors up to that barrier.

Value walks the original parent chain even across a cancellation barrier. The first matching key wins. Both lookup and final release use loops so deep chains do not consume a recursive stack. An integer result and presence flag leave the lookup without exposing any pointer into the parent. Worker captures retain ordinary context handles.

## Buffer pools

A [pool](../compiler/gownc/src/llvm/pool.ll) shares the reference count and metadata gate used by the other sync primitives. Its private state holds a lazily allocated array of 64 descriptors, a count and a static factory pointer. Put consumes an owned byte buffer. A null pointer carries no allocation and is ignored. If the array is full, Put releases the incoming allocation after unlocking. Otherwise it transfers the descriptor into the cache.

Get removes a descriptor and clears its slot under the gate before returning the new owner. On an empty pool it copies the current factory pointer, releases the gate and only then calls the factory. No factory means a zero buffer. Direct New calls bypass the cache. The compiler rejects provably absent factories and validates the argument and return types. An unknown factory is checked at runtime. Worker publication retains the pool. The last release drains all remaining descriptors and frees the array and shared state.

## Concurrent integer maps

A [sync.Map](../compiler/gownc/src/llvm/sync_map.ll) uses the shared reference count and metadata gate followed by the grouped map descriptor. A read on an uninitialized map returns a miss without allocating. A worker gets a retained handle before publication. Each update holds the gate across lookup, comparison and any change, including growth. Only the copied integer result and flag leave this critical section. Clear detaches the table while holding the gate and releases its storage after unlocking. The last handle drops any remaining table.

Range clones the table under the gate before starting the visitor. This costs space proportional to the table and gives each visit a stable snapshot. Go permits a range of behaviors during concurrent writes. Gown keeps the initial snapshot even if a visitor deletes entries or clears the live map. The visitor borrows its captures synchronously. It may reenter the same map because the gate has already been released. Both early termination and normal exhaustion release the copy.

## Condition variables

A [condition](../compiler/gownc/src/llvm/cond.ll) retains its associated lock and the original reader or writer mode. It carries its own reference count, metadata gate and issued and notified ticket counts. An extracted L handle retains the condition. A new condition made from that handle retains only the original lock and starts with no waiters.

Wait reserves a ticket under the gate before releasing the associated lock. Signal advances the notified count by one when a waiter exists. Broadcast advances it to the current issued count. With no waiters neither operation stores credit for later calls. A waiter tests the signed difference between the notification count and its ticket to tolerate wraparound. The gate protects this comparison and publishes updates before a caller resumes. Tasks yield or pause without holding the gate. Each notified caller must reacquire the original lock before returning.

The compiler follows known private lock modes through construction, direct L operations and Wait. An escaped handle, an unknown mutation or a worker capture invalidates this knowledge. Runtime release checks still reject missing locks or incompatible modes.

## Stored initializers and cached results

An [initializer adapter](../compiler/gownc/src/llvm/oncefunc.rs) constructs a single allocation holding a reference count, a destructor, the Once phase, a typed entry point, the result cache and transferred captures. A wrapper copy or worker launch retains this allocation. A separate construction always has an independent phase and cache even when the entry point is shared. The compiler tracks the result types for every handle and rejects mismatched assignments.

The first caller takes the captures into an ordinary Gown function. The adapter stores its result before publishing completion. Waiting callers acquire that publication before reading the cache. The typed adapter preserves Boolean conversion at the callback boundary and both fields of a paired result. Repeated calls do not allocate new storage for results.

On [last release](../compiler/gownc/src/llvm/oncefunc.ll), a never-started wrapper drops its captures in reverse order. An initializer that already ran cleaned up those arguments itself. An active caller keeps the wrapper alive. A group worker releases the wrapper before releasing its completion ticket.

## Waiting for one initialization

A [Once](../compiler/gownc/src/llvm/once.ll) shares the synchronization header across captures. A third word holds the phase. Zero means unstarted, one means running and two means complete. The first caller to change zero to one runs the initializer. Another caller that sees one waits with the same scheduler pause or native yield as a lock waiter. It can only return after observing two with acquire ordering.

The [call checker](../compiler/gownc/src/sema/tasks.rs) emits a normal synchronous call on the winning path. A literal takes ordinary local values by exclusive borrow, preserves the mode of existing references and receives shared handles by value. Nested initializers preserve those bindings. The initializer completes deferred work and local cleanup before the caller publishes two with release ordering. The once state never stores borrowed frame addresses. Releasing the last reference frees the allocation.

## Exclusive locks and shared readers

The [synchronization header](../compiler/gownc/src/llvm/sync.ll) allocates shared state on first use. A retained reference keeps it alive across a worker handoff or read adapter. The metadata gate uses acquire and release operations. Its holder never runs application code or waits for a user lock inside the gate.

The [lock runtime](../compiler/gownc/src/llvm/mutex.ll) tracks the next writer ticket, the ticket being served and the holder count. Zero means free. A writer sets the count to −1. Each reader increments it. A pending writer prevents new readers from entering. Writers advance in ticket order. Waiting tasks release the gate, yield or pause, then recheck their condition. TryLock and TryRLock attempt the gate only once and can fail during contention, even before seeing the holder count. A failed try grants no access.

Unlock can run on a different task. It checks the held mode and advances the writer queue or releases one reader. Shared state is freed on the last reference. The compiler checks known local modes and forgets them when a helper, retained handle or dynamic try could change the state. A shared lock cannot by itself justify transferring an ordinary borrow between tasks.

## Manual and automatic worker registration

The [wait group runtime](../compiler/gownc/src/llvm/group.ll) lazily allocates one shared state on the first registration or worker capture. Its five words hold the reference count, lock, manual count, managed count and waiter count. A zero group, Add(0) and an empty Wait need no allocation. Workers capture a retained state pointer before publication. No pointer to an enclosing stack slot crosses the task boundary.

Add and Done affect the manual count. Each Go call registers one managed worker whose private completion guard is released last, after its deferred calls, locals and other captures. The guard retires both its count and its reference under the same lock. Manual Done cannot prematurely release a managed worker. A manual worker can complete its registered work before it exits. The final reference releases the allocation even when the original owner already returned.

Wait observes both counters under the lock and returns when both reach zero. A pooled worker parks between checks for up to one scheduler tick. A native caller yields. A positive addition to a drained group while a previous waiter is still registered traps. Code that reuses the group must first wait for every Wait to return. A known invalid manual count is a compile-time error. Unknown counts retain runtime range checks.

## Queue storage and slot replacement

The [generic queue](../examples/local/demo/queue.gown) allocates eight slots on first use and doubles the capacity when full. The compiler selects the integer or buffer layout before emitting native code. Both use the same circular indices. During growth, `slices.Exchange` installs a zero value in each old slot and returns its previous contents. Moving a buffer transfers its descriptor. The payload stays in its original allocation. Releasing the old storage therefore leaves the moved payloads alive. When a queue goes out of scope, cleanup releases any elements still in it.

## Scheduling and future I/O

The [concurrency proposal](concurrency.md) separates shareable channel handles from transferable message owners. It defines send, receive, close and selection behavior and specifies which operations synchronize. Scoped borrows still need proof that the task ends before the owner. A cancellation request alone cannot release a pending I/O buffer.

The [host scheduler](../compiler/gownc/src/llvm/scheduler/runtime.c) starts workers lazily. Each live task reserves a fixed 256 KiB stack. A sequential program needs no scheduler. [TCP streams](#tcp-streams) reuse the same task and cancellation rules.

## TCP streams

The [host implementation](../compiler/gownc/src/llvm/net.c) opens nonblocking IPv4 sockets. A read returns the first available span. A write repeats after a short send, stopping at the first error and returning the completed count. An operation rechecks context state and its absolute deadline before each attempt and after a readiness wait. Cancellation on a pending call leaves a usable connection. Failed setup closes any descriptor already opened. The listener's address is copied to an owned string. Zero handles cannot operate. See the [API and address rules](language.md#tcp-streams).

## HTTP services

The [transport](../src/net/http/transport.gown) runs over owned TCP sockets. One accepting task starts at most 16 active requests. Each worker owns one connection and closes it before subtracting from the active count. The socket deadline covers reading the header and writing the response. The server stops accepting when shutdown cancels the private context. Existing handlers run until they return. The caller's shutdown context bounds its wait. A zero server cannot serve. A stopped server cannot restart.

[Shared state](../compiler/gownc/src/llvm/server.ll) contains an immutable router, an accept context, a single-use flag and an atomic active count. The last handle releases the route table and cancellation context. The recorder checks network limits before growing its body. The client rejects malformed responses, duplicated length fields, oversized input and invalid UTF-8. Its caller receives independent strings and a status or an error with empty values. See [wire limits](language.md#http-services).
