# Borrow checking and ownership

[Go code adapted for Gown](go-reuse.md) follows the same ownership rules as every Gown program. A shared borrow grants read access, an exclusive borrow permits mutation and transfer invalidates use by the prior owner. Reject a provable lifetime violation at compile time, including one accepted in the original Go implementation. No implicit copy or alternative language mode relaxes these checks.

## Nested worker captures

Every launch transfers values at its own source location. In [the nested example](../tests/pass/nested-capture.gown), the outer worker must own `data` even though only its child reads the bytes. The channel handle is retained and `delta` is copied. The buffer moves twice and is dropped exactly once. No task holds a pointer to either caller's stack.

A [use after launch](../tests/fail/nested-capture-owner.gown) reports E204 on line 10 and identifies the move on line 5. An [escaping borrow](../tests/fail/nested-capture-borrow.gown) reports E207 at the first unsafe launch on line 6, with notes for the binding on line 5 and use on line 8. A loan created inside the parent is checked when that parent starts the child. The compiler checks these paths before emitting code, regardless of whether the caller later receives a result.

## HTTP request scope

The router owns its registration table and stores static patterns and function pointers. A registered handler cannot capture locals. A file route additionally stores two string literals for prefix removal and directory lookup. Neither can refer to local storage. An opened file closes on every return. The recorder creates a fresh writer and request for each call. Both are borrow-only parameters. The [header conflict](../tests/fail/http-header.gown) shows that the writer cannot be reused while the header is still needed. Path values and the two output strings have independent ownership.

A detached call has no join that limits the lifetime of a borrow. In [this handler](../tests/fail/writer-escape.gown), a write could race with the end of the request. The checker follows aliases and views to their original storage and rejects borrowed arguments at `go`. A synchronous call used to compute a value argument finishes within the caller. Only the arguments to the outer call cross the task boundary.

A [send](../examples/channel-transfer.gown) consumes a buffer, string or owning record. The worker argument packet, a blocked sender, the queue, the receiver and cleanup each have a distinct lifetime. Exactly one of them owns the payload at a time. The [moved sender](../tests/fail/channel-moved.gown) fails with `E204` at its next use and the [live view](../tests/fail/channel-loan.gown) fails with `E201` at transfer. Channel handles can be shared. References, channels and files cannot be enqueued. The [selection example](concurrency.md#selection) shows when an owned value remains available on a branch.

## Decimal text

[Parsing](../src/strconv/float.gown) borrows a string for one call. The converter reads the selected interval, adds a private terminator, and releases its temporary buffer before returning a number. The caller receives a new owned string from formatting. The [shortest decimal path](../src/strconv/uscale.gown) writes ASCII bytes and transfers their buffer directly through a private helper. User code cannot call the helper to relabel arbitrary bytes as UTF-8. In the [ownership example](../tests/pass/float-owner.gown) the original string, two parse copies and the formatted output account for four allocations and four releases. Verify both counts with the [memory checks](../tests/memory.py).

## Current guarantees

Integers, floating-point scalars, Booleans, fixed integer arrays and integer-field structs without `@drop` copy by value. A copied integer changes independently. `r := &a` and `p := &mut a` borrow the same storage with different permissions. The following table applies to overlapping locations.

| Live borrow | Original read or new shared borrow | Original write or new exclusive borrow | Through the existing reference |
|---|---|---|---|
| None | Allowed | Allowed | No reference |
| One or more shared | Allowed | Rejected | Read only |
| One exclusive | Rejected | Rejected | Read, write and reborrow for a call |

A reference is live on paths to its next use. After the last reachable use, the owner is available again even if the reference name remains in scope. Instructions on the same line still have a distinct order.

### Why moving one statement matters

| Step | [Rejected](../tests/fail/alias.gown) | [Accepted](../tests/pass/alias-end.gown) |
|---|---|---|
| 1 | `n := 40` | `n := 40` |
| 2 | `r := &n` | `r := &n` |
| 3 | `n = 42` gives `E201` | `println(*r)` performs the last read |
| 4 | A later `println(*r)` still needs the borrow | `n = 42` is allowed |
| 5 | No executable | `println(n)` prints `42` |

Two shared reads can overlap. A new exclusive borrow must be legal at creation even when it is never used. A reference cannot be copied, rebound or stored inside another reference. Only shared buffer views can cross a return.

## How the checker decides

1. [Semantic analysis](../compiler/gownc/src/sema/mod.rs) distinguishes value, shared and exclusive access. `Bind` creates a local reference. `Argument::Borrow` describes a call-only borrow. Writes through shared references and missing mutation permissions are diagnosed here.
2. [Borrow checking](../compiler/gownc/src/borrowck/mod.rs) takes the union of live borrows at successor instructions, removes a binding's definition and adds current uses. Repeat until loop back edges stop changing the result. A return has no successor.
3. Resolve references to original places. The whole object overlaps every subobject. Distinct fields and distinct literal indices are disjoint. A computed index can overlap any element. Conflicting access through another path gives `E201` when either side requires exclusive access.
4. Compare all borrowed call arguments, including the receiver. [Swapping separate fields](../examples/fields.gown) is valid. [Borrowing one field twice for mutation](../tests/fail/same-field.gown) fails even if both arguments came through the same reference.

### Argument evaluation and reborrowing

Value arguments are computed before simultaneous call borrows begin. In `add(&mut n, n)` the second argument is a copy. If its parameter were `&int`, that argument would overlap the exclusive borrow. Passing an existing `&mut int` to a shared parameter lends read permission for that call. The caller may resume using its exclusive reference afterward. Shared access can never grant write permission.

## Ownership across packages

An [imported struct](../examples/local/tickets.gown) keeps its move and cleanup obligations under aliases and across function results. In the [caller](../examples/local/records.gown), `consume(first)` transfers both the label and the cleanup obligation. A live borrow of `first.ID` blocks an exclusive call to `first.Use()` because the receiver covers the entire struct. Reusing `first` after the transfer fails even when only a copyable field is read.

### Discarded results

The [partial discard example](../examples/discard-results.gown) returns two records and a buffer from one call. `_, values, _ := produce()` keeps the buffer. It runs cleanup for the last record and then the first before reaching the next statement. Passing an owner by value still consumes it even if the returned owner is discarded. [File tests](../tests/discard-files.gown) check immediate close, failed acquisition and a retained file with a deferred close.

## Variadic strings

A final `args ...string` has the ownership rules of `args []string`. Passing separate values builds one argument slice in source order. Each element moves once. Expanding a slice transfers the existing owner. Reading a moved element owner or expanded slice gives `E204`. Moving an input before the last use of a loan gives `E201`. [The path examples](../tests/pass/go-path-join.gown) cover forwarding, replacement and explicit cloning to retain a name. The [compiler tests](../compiler/gownc/tests/variadic.rs) cover rejected reuse and overlapping loans.

## String concatenation

Borrow both inputs until the result owns its bytes. For `s += s` and `s += s[:n]`, finish copying before releasing the original. For a [map update](../tests/pass/go-string-ops.gown), evaluate the key once, borrow the old value and end the loan before the store can move the map. A separate outstanding view still forbids replacement. Ordered comparisons have the same lifetime rules as equality.

## Strings returned to a comparison

Equality and inequality borrow both inputs. A returned view remains tied to its source through the call to `string.equal`. Each fresh string result enters a temporary owner slot. Release these slots once in reverse evaluation order as soon as the comparison finishes. Neither owner is needed for the Boolean result. The [move case](../tests/fail/string-result-move.gown) rejects a right operand that consumes a name still required by the comparison. The [loop](../tests/pass/string-results.gown) repeats this cleanup for two fresh results per iteration.

## Moves and full views

The [move analysis](../compiler/gownc/src/borrowck/moves.rs) tracks possibly moved owners forward along reachable edges. A move adds a slot. Full initialization removes it. At a join, union the possibly moved slots from incoming paths. This requires initialization on every path before a use. The analysis includes the previous loop iteration. If a path returns, its state cannot reach a later join. See [buffer tests](../compiler/gownc/tests/buffers.rs).

- `b := a` transfers an owned `[]int` or `[]byte` to `b`. Reading `a` before reinitialization gives `E204`. No clone is inserted.
- [Writable subranges](language.md#writable-subranges) use an exclusive loan. A child reborrow suspends the parent until the child’s last use. The checker treats the whole owner as borrowed even for nonoverlapping intervals. A mutable view permits element updates and can never free, replace or grow the allocation.
- [Shared subranges](language.md#shared-subranges) keep a shared loan on the original owner, including through nested views and returns. The data pointer advances by the lower bound times the element width. Each view has its own length and remaining capacity. A relative index alone cannot prove that a write to the owner is disjoint.
- [Range loops](language.md#range-loops) borrow the input once. A repeated test keeps this borrow live on any path back to the header. Integer elements are copied. Owning elements are borrowed. Fixed integer arrays use the same loan rule even though ordinary assignment copies every integer. A path ending in `break` or `return` can stop using the source early. Each iteration releases its local owners before continuing, breaking or returning.
- [Buffer copy](../examples/copy.gown) needs exclusive access to the destination and shared access to the source during one call. Last-use checks cover both named and inline views. A live element reference into the destination blocks the call. The operation transfers no ownership. Copying a string into a byte buffer borrows the original string. The same rule protects a field inside a record. A returned string stays live through the call and is then released.
- [`binary.BigEndian.AppendUint32(a, word)`](../tests/fail/binary-append-loan.gown) and its little-endian counterpart consume `a` at the first argument. Any live borrow conflicts with this move, regardless of spare capacity. Rebind the result to keep the extended buffer.
- `v := a[:]` borrows a full read-only view. `a = append(a, x)` takes ownership even if there is spare capacity. A later use of `v` or an element reference blocks the append. See [view.gown](../tests/fail/view.gown).
- A result of type `&[]int` or `&[]byte` must trace to exactly one borrowed parameter, including a receiver. Each returned view keeps that original borrow live through its last use. A caller owns the descriptor slot while the original owner retains the underlying allocation. Returning a local view, moving through a borrow or claiming a borrowed result as owned gives `E205`. [Regression tests](../compiler/gownc/tests/views.rs) cover named and inline views.
- The checker supports one field or index projection. Partial moves, nested aggregates, multiple borrowed result origins and arbitrary resource types remain open. The [ownership contracts](ownership-contracts.md) and [API cases](../tests/contracts/go-api.json) specify future tests.

## Multiple results

Returning several values evaluates each expression in order. Returning the same owner twice is a move error. Normal exits release only owners left in the function. The caller takes ownership of each returned buffer or map and releases any discarded owners. [Result tests](../compiler/gownc/tests/results.rs) and [allocation probes](../tests/memory.py) cover successful returns, error returns and ignored results.

## Moving collection storage

[Growing a slice of owners](../tests/pass/owner-relocate.gown) relocates its live descriptors. A view into the old storage must end before the append. Moving a slice into a generic record preserves the entire initialized prefix. `slices.Exchange` transfers the prior payload, a map replacement releases the displaced owner, and `maps.Take` returns ownership to the caller. The [allocation check](testing.md#relocation-and-single-ownership) forces a new address on every growth. A second move from the same fixed slot requires reinitialization.

## Record slices in fields

A record can own a slice of an earlier or imported owning record without files or custom cleanup. Every element and its descendants have one owner. A shared borrow of a field prevents moving or overwriting the parent. A live exclusive borrow prevents copying the parent. To relinquish an element through an exclusive borrow, exchange it for another initialized value. A [deep copy](../tests/pass/go-xml-tokens.gown) keeps independent name, attribute and byte owners. The field cannot participate in a C layout.

## Owner elements

A [record](language.md#collections-of-owners) holds string and buffer descriptors in declaration order within their storage class. Field types determine permitted access. A buffer with arbitrary bytes cannot be used as a string. Nested records are stored inline. Drain nested fields in reverse order before the enclosing descriptors. This includes exported fields whose types originate in another package. For example, moving an image.Paletted transfers both the pixel buffer and the palette. A live borrow of either field prevents that transfer. Move an owner as a unit. Use a borrow for individual fields.

The [initialization analysis](../compiler/gownc/src/borrowck/initialized.rs) marks vacant fixed slots at declaration and after a move. A literal-index assignment clears the corresponding bit. A branch join unions all potentially vacant slots. A dynamic write cannot prove which slot it initialized. A dynamic read, shared iteration or whole-array operation requires all slots to be initialized. Unknown loop counts include the zero-trip path. A moved fixed slot is zeroed so cleanup safely skips its payload.

A slice has no holes in its live prefix. A live element borrow conflicts with growth and with removal, which shifts later elements. [Range lowering](../compiler/gownc/src/sema/range.rs) gives the element a shared reborrow and keeps the source live along back edges. `slices.Take` transfers the removed value to its caller and clears the trailing storage. A replacement evaluates the new value before releasing the old one. A fresh cloned element owns every nonempty payload independently.

### Tracing a vacant element

In the [branch example](../tests/pass/owner-paths.gown) both branches put an owned buffer in `slots[0]`. The negative branch consumes it and returns. Each loop iteration moves the value out, changes one byte and puts the value back before the next iteration. All paths reaching the final read have an initialized element. For inputs −1, 0, 1 and 2 the outputs are 17, 17, 42 and 43.

In the [failing program](../tests/fail/owner-path.gown) the branch removes the buffer on line 9. The read on line 12 can therefore fail. E209 points to the read, a move that can reach it and the declaration on line 6. Initialization on another branch cannot restore this slot. Reassign it on the path that moved it or return from that path.

Whole-owner moves and vacant elements have separate dataflow analyses. Compare the two first invalid uses by instruction order in MIR. On a failed element read only, trace the same array and literal index forward from reachable takes, stopping on definite replacement, declaration or return. A possible dynamic write cannot prove restoration. Identify an earlier loop iteration when the path comes back to the same instruction. [Regression tests](../compiler/gownc/tests/owners.rs) check both diagnostic orders and exclude moves followed by a refill or return.

## Owned maps

A map owns its table, runtime string keys and noncopyable values. Writes move those keys and values. A repeated key releases the previous pair. A lookup and `range` lend owners with a shared loan rooted at the entire map. The compiler keeps an entry's length separate from the map count. An attempted [insertion](../tests/fail/map-entry.gown) or [removal](../tests/fail/map-take.gown) before the last use fails with `E201`. Changing a [borrowed value](../tests/fail/map-value.gown) fails with `E202`. Reusing a [transferred key](../tests/fail/map-key-moved.gown) fails with `E204`.

`maps.Take(&mut m, key)` consumes the selected slot and releases its key. The caller owns the value. Discarding that result also runs cleanup. `delete` releases both key and value on a hit. A missing owner is a read-only zero on lookup and an independently usable zero after `Take`. [Cloning](../examples/map-clone.gown) a string count map creates an independent table and copies dynamic key bytes. A live [exclusive borrow](../tests/fail/map-clone-loan.gown) prevents this read.

`maps.Copy(&mut dst, src)` keeps the entire source under a shared borrow while the destination can grow. [Overlapping arguments](../tests/fail/map-copy-alias.gown) fail with `E201` at the call and notes at both arguments. To keep an independent copy of a single map, use `maps.Clone`.

A [switch](language.md#switch-statements) can skip later tests, including a [move inside an alternative](../tests/fail/switch-move.gown). Reusing an owner after a switch requires it to remain initialized on every path that reaches that point. A clause releases its own locals before a `break`. Header owners live until the switch exit. A `continue` toward an outer loop also releases the header and the enclosing loop body's locals.

A [short-circuit expression](../examples/short-circuit.gown) can skip a transfer. A subsequent use must be valid on every path. The [conditional move](../tests/fail/short-move.gown) fails with `E204` because one path consumes `data`. In the [cleanup example](../tests/pass/short-cleanup.gown), the caller releases the skipped argument and the callee releases the transferred argument. A skipped allocation never runs.

## Static bounds and dimensions

The compiler tracks known integers in local variables, fixed arrays and struct fields. For example, when `offsets := [2]uint32{0, 2}` and `data` has length 2, [`data[offsets[1]]`](../tests/fail/array-index.gown) fails with `E104`. Copying an array preserves an independent snapshot of its known elements. A write at an unknown index clears those facts for the affected array.

For a local `map[string]int` the compiler tracks literal keys and integer values separately. An unknown integer still counts as an entry. Overwriting a key preserves the length and deleting it restores the missing value of zero. Moves transfer these facts. A clone starts with the same facts and later writes affect only the modified owner. The [snapshot index](../tests/fail/map-index.gown) is invalid even though the original map now holds a valid index.

For `maps.Copy` the checker combines the two known sets of keys, taking the source value on overlap. A later update to the source leaves the destination unchanged. The [invalid size](../tests/fail/map-copy-size.gown) is still negative when the program tries to allocate a buffer. If the source keys are unknown, any destination value could have changed. The result still contains at least as many keys as either input.

Branches can agree on a length even when they insert different keys. In the [zero divisor example](../tests/fail/map-join.gown), both branches leave exactly one entry, so `len(m) - 1` is zero. If the lengths differ, their smaller guaranteed count remains a lower bound. Each key and its value are tracked separately. A write to a key of uncertain presence can increase the count by one. Deleting such a key can reduce it by one. Neither operation justifies retaining an exact count.

A map argument or an unknown mutable call can leave the contents unspecified. A later write establishes a value for that key. A [deletion](../tests/fail/map-partial.gown) establishes absence and makes a subsequent lookup return zero. Other keys and the total length stay unknown. A [snapshot](../tests/pass/map-partial.gown) keeps these individual facts. A merge applies definite writes and preserves a destination entry when the source key is known to be missing. The [branch and loop example](../tests/pass/map-bounds.gown) keeps its dynamic bounds checks.

Each distinct key known to be present contributes one to the minimum length, even when its value is zero or unknown. An overwrite contributes no extra key. After writing two distinct keys through a map parameter, [indexing a two-element array with the count](../tests/fail/map-min-index.gown) fails with `E104`. The [allocation example](../tests/fail/map-min-length.gown) needs at least three elements and reserves only two. Both diagnostics point to the length read.

The checker can relate a map count to a buffer size without knowing the count. After `data := make([]int, len(m))`, `data[len(m)]` is always out of bounds. The same applies to a [snapshot with the same number of keys](../tests/fail/map-end.gown). A known overwrite or a second deletion of an absent key preserves the count. A possible insertion, removal, replacement or opaque mutable call breaks the equality. An integer saved before the change keeps its original value.

For `func head(data &[]int, n int) &[]int { return data[:n] }`, the result length is the value passed as `n`. The compiler rejects a known negative or excessive count at the call. [Reading index 2 after requesting two elements](../tests/fail/prefix-argument.gown) also fails, even when the input has spare capacity. The same checks apply to `data[lo:hi]` and `data[lo:]` when the endpoints are unchanged `int` or `uint32` arguments. They also apply to a wrapper that passes those arguments in a different order. In [`span(data, 3, 1)`](../tests/fail/interval-arguments.gown), the error points to `3` and a note points to `1`. Endpoints that depend on unknown values are checked at runtime.

A helper can take a start and a size, compute `end := start + size` and return `data[start:end]`. With unchanged signed arguments the result length is `size` and the capacity is `cap(data) - start`. [Requesting three elements at index 2](../tests/fail/window-size.gown) fails for a four-element input. The diagnostic identifies the size and points back to the start.

A returned suffix such as `data[len(data)-2:]` has two elements. Its capacity includes any unused space after the end of the input. Returning `data[1:len(data)-1]` removes two elements from the length but only one from the capacity. After two such calls, [indexing the result at `len(data)-4`](../tests/fail/returned-tail.gown) fails with `E104`.

A function returning `data[1:3]` lends exactly two elements. The [forwarding example](../tests/fail/returned-bounds.gown) fails at `part[2]` even though the owner has four elements. The compiler checks the input length at the call when a shared result requires more elements than the caller can supply. For example, [taking four bytes and returning an empty prefix](../tests/fail/returned-minimum.gown) still requires four initialized bytes. A capacity of nine cannot make a three-byte input valid. If branches return views of different lengths, the runtime still checks the actual result.

For `part := data[n:n+3]`, a successful slice has length 3 even when `n` is a parameter. The compiler rejects `part[3]` and accepts `part[2]`. In the [tail example](../tests/fail/slice-offset.gown), `len(data) - 1` is already one past the last element of `data[1:]`.

When the destination fits in the source, `copy` can transfer known zero fills and literal bytes. Source edits do not affect the copied values. A full view covers its parent. For an integer transfer of known size, the checker replaces exactly that interval in the destination and its enclosing views. A large transfer between known and unknown fills keeps only explicit known positions when the two defaults cannot be represented together. For a known byte literal and a known source prefix, a partial transfer updates the copied interval in each containing literal. The prefix can end in the middle of a UTF-8 character. A zero-filled or sparsely edited destination keeps known neighbors outside the copied range. When either operand uses a literal with unknown positions, a bounded transfer retains the known bytes on both sides of each unknown byte. A [three-byte copy](../tests/fail/byte-copy-hole.gown) demonstrates how an unknown middle value can coexist with a known last byte. Unknown source values mask previous bytes at the overwritten positions. If tracking the copied bytes would exceed the function's limit on sparse entries, the checker can discard the snapshot while retaining the bounds. Unknown coverage can discard old contents without changing the destination length or capacity. A zero-length transfer or a copy between two all-zero buffers preserves every value.

For `n := copy(&mut dst, src)`, `n` is the first invalid index of the shorter input. When `dst` is a fresh clone of `src`, both lengths equal `n`. The [copy count example](../tests/fail/copy-end.gown) fails at `dst[n]` with `E104` even if the input length comes from the caller. A longer destination can still contain an untouched element at `n`.

An index must be strictly below the current length. The [saved length example](../tests/fail/saved-length.gown) fails with `E104` because `end := len(input)` followed by `input[end]` is invalid for every length. The same applies to a saved capacity. A successful `input = append(input, 42)` changes the length, so the old end can now refer to the appended byte. After adding four bytes, offsets zero through three from the saved length address the new bytes. [Offset four](../tests/fail/append-saved-end.gown) reaches the new end and fails with `E104`.

Adding a known nonnegative offset to an unchanged length or capacity also produces an invalid index. The [offset example](../tests/fail/offset-end.gown) fails at `data[i]` with a note at `len(data)`. If the signed addition wraps, the index is negative. With `larger := make([]byte, len(data) + 1)`, `larger[len(data)]` is valid and `larger[len(data) + 1]` fails.

`strings.Clone`, `bytes.Clone` and `slices.Clone` copy the current length. A cloned buffer starts with capacity equal to its length. Growing one buffer leaves the other's bounds unchanged. In the [invalid string access](../tests/fail/clone-bounds.gown), `"λ"` takes two UTF-8 bytes, so the compiler rejects index 2 on its clone. Sorting or reversing an integer buffer preserves both length and capacity.

Even with an unknown input length, `dup := bytes.Clone(input)` followed by [`dup[len(input)]`](../tests/fail/clone-end.gown) fails with `E104`. The index is one past the final byte for every nonempty input, and an empty input has no valid index. The same rule applies in the other direction. After `dup = append(dup, 77)`, `dup[len(input)]` reads the new byte.

The length passed to `make` determines the first invalid index. If `n` is a function parameter, `data := make([]int, n)` followed by [`data[n]`](../tests/fail/make-size.gown) fails with `E104`. The diagnostic points to the access and the allocation. An unchanged copy of `n` identifies the same invalid index. A positive offset also fails, as in [`data[n+1]`](../tests/fail/offset-size.gown). For `make([]int, n + 2)`, the index `n + 1` is valid when `n` is nonnegative and the allocation succeeds. After `data = append(data, 7)`, `data[n]` refers to the new element.

The checker also tracks sizes read from another buffer. With `end := len(src)` and `data := make([]byte, end)`, [`data[end]`](../tests/fail/make-end.gown) fails with `E104` even when the size is unknown. With `data := make([]byte, cap(src))`, the same index is valid if `src` has spare capacity. The new buffer owns its storage in either case.

Changing `src` does not change an integer already saved in `end`. In the [independent allocation example](../tests/fail/saved-allocation.gown), appending to `src` leaves `dst[end]` out of bounds. A new read of `len(src)` observes the changed length. Appending to `dst` itself makes its former end a valid index.

[Minimum and maximum](../examples/extrema.gown) borrow the input and copy a single integer. Their first read requires at least one initialized element. The compiler rejects an [empty view](../tests/fail/empty-min.gown) even if its owner has reserved capacity. The check also applies to an empty clone and a zero-value buffer.

A known capacity limits the largest possible length. For `buf := make([]byte, n, 4)` the compiler [rejects `buf[4]`](../tests/fail/capacity-index.gown) for every `n`. Reading `buf[3]` still requires a length of at least four at runtime. A buffer with zero capacity has no valid index.

With caller-supplied `n` and `c`, `data := make([]byte, n, c)` followed by [`data[c]`](../tests/fail/make-capacity.gown) also fails with `E104`. A successful allocation guarantees `n <= c`. A saved copy of `c` remains an invalid index even after assigning a new value to `c`. If the buffer was full, appending an element makes the old capacity a valid index.

The third argument can come from another buffer. With `limit := cap(src)` and `dst := make([]int, n, limit)`, [`dst[limit]`](../tests/fail/capacity-source.gown) always fails the check. `dst[len(src)]` is valid when `len(src) < n`. The two buffers can grow independently.

A bound can make an index invalid even when it comes from another buffer. For a [four-element array](../tests/fail/offset-array.gown), `len(src) + 4` is at least four or wraps below zero. A [buffer with capacity four](../tests/fail/bound-limit.gown) also rejects `cap(src) + 4`. The compiler points to the failed access and the source of the bound.

Integer conversions preserve a bound when they preserve its value. Given `n uint32`, [`data := make([]byte, int(n))` followed by `data[n]`](../tests/fail/wide-size.gown) fails with `E104`. The same holds for [`data[uint32(len(data))]`](../tests/fail/narrow-end.gown). A successful conversion still gives the first invalid index. Unsigned arithmetic can wrap, so a later calculation on the converted value can require a runtime check.

Subtraction changes the first invalid index. For `data := make([]int, n - 1)`, [`data[n - 1]`](../tests/fail/reduced-size.gown) fails with `E104`. The last element is at `n - 2` if the buffer is nonempty. Requesting [length `n` with capacity `n - 1`](../tests/fail/reduced-capacity.gown) fails at `make` with `E105`.

The [allocation order example](../tests/fail/make-order.gown) requests length `n + 1` with capacity `n`. This fails with `E105` for every input. If `n` is a valid capacity, the length exceeds it or wraps below zero. The same rule rejects `make([]byte, cap(src) + 1, len(src))`. `make([]byte, len(src) + 1, cap(src))` can succeed when `src` has spare capacity.

Lengths and capacities are nonnegative. A request for [`len(src) + 5` elements with capacity `4`](../tests/fail/make-offset.gown) always fails. The compiler reports `E105` at `make` and points to the source bound. The same check applies to offsets above the element limit of `1152921504606846975`. A signed argument `n` can be negative, so `make([]int, n + 5, 4)` still works for `n = -1`.

The compiler rejects provably invalid indices, byte values and buffer dimensions. For example, `make([]int, 3, 2)` fails because the requested length exceeds capacity. The compiler preserves a known value at a branch or loop join only when the incoming paths agree. Dynamic access and allocation checks remain in the generated program. A failed runtime check traps.

The [range checks](../compiler/gownc/src/borrowck/limits.rs) propagate scalar values, lengths and capacities through moves and aliases. Mutable calls invalidate affected facts. The analysis runs to a fixed point before diagnosing a loop. See [diagnostic tests](../compiler/gownc/tests/diagnostics.rs).

[Sequence identity](../compiler/gownc/tests/sequence_results.rs) follows full shared borrows to the same descriptor. A named slice has its own descriptor. If its length equals its parent's length, a successful slice must cover the entire parent. The compiler follows that relationship through nested full slices and shared results. It requires a loan connecting each child to its parent. The checker compares field numbers when both operands select a field of the same record. Sharing a length with an independent clone gives no guarantee about subsequent contents.

For [nested views](../tests/fail/search-nested.gown), the compiler adds known offsets along the chain of loans and checks both lengths. When an offset is unknown, the current view can still be a common source for two children. A clone starts an independent chain. Knowing that two slices select the same bytes grants no additional permission to modify them.

[Searches with empty patterns](../tests/fail/pattern-length.gown) can establish length relationships even on inputs with unknown bytes. The last match has the same bound as a length read on the selected view. An element write preserves the length. Replacement, growth or a mutable call that can replace storage breaks the relationship. Searching a [strictly shorter suffix](../tests/fail/pattern-longer.gown) for the original input always returns −1.

[Single-byte search results](../compiler/gownc/tests/index_byte.rs) use the current view's start and length. A search of an empty view always misses, even with an unknown valid needle. Changing a buffer can affect future searches. A previously saved index keeps its value and carries no loan.

For a zero-filled byte buffer with edits at known positions, `bytes.IndexByte` and `bytes.LastIndexByte` visit edits in search order inside the selected view. Each gap represents one run of the default value. A matching gap gives the first position reached from the relevant end. An unknown byte encountered before a match leaves the result unknown. An unknown byte beyond a proven match cannot change the result.

A partially known literal has a known prefix before its first unknown byte and a known suffix after its last. A first match in the prefix or a [last match in the suffix](../tests/fail/byte-known-suffix.gown) determines the relative offset. For a multi-byte pattern the entire match must fit inside that prefix or suffix. For example, [four repeated bytes](../tests/fail/byte-pattern-suffix.gown) include two overlapping three-byte matches. A match that might cross the unknown byte can still change a first or last index. When no complete match exists in the known span the search can still succeed elsewhere. Counting also requires the bytes in the middle.

A known one-byte pattern gives `bytes.Index` and `bytes.LastIndex` the same search order as the byte operations. The pattern can come from a subrange of another edited buffer. For `bytes.Count` each match consumes one byte. The checker counts the explicitly stored matches, then adds the number of untouched positions if their default matches. An unknown byte anywhere inside the selected interval can change the count.

An opaque call through an exclusive `&mut int` invalidates the selected integer at its original index in each enclosing view. A reference holds the index evaluated at binding, so reassigning the index variable does not redirect the write. An unknown position can alias any element. A whole-buffer argument can also change the descriptor.

At a branch or loop join, a byte literal view can agree with a literal, a zero-filled buffer or a sparsely edited view of the same known length even when their backing offsets differ. The checker compares positions relative to each view. It keeps a value only if both paths supply the same known byte. For example, [editing opposite ends](../tests/fail/byte-join.gown) leaves the middle byte unchanged. If the set of differing positions exceeds the tracking budget, the checker can fall back to runtime checks.

When control flow merges, the checker aligns each integer snapshot to the start of its own view. A position retains a known value only when all incoming values agree. This includes implicit zeros. If a loop shifts sparse edits through more positions than there are instructions in the function, the checker discards the contents to bound analysis work. Length and capacity remain separate facts.

For `slices.BinarySearch`, the checker verifies the complete nondecreasing order of a known view and counts elements strictly below the target. The first equal element gives the position even with duplicates. A positive target on an untouched zero fill gives the current length for any allocation size. Changing the length later can make that saved position valid. A custom comparator can define a different order.

`bytes.Compare` checks unsigned byte values through the shorter input. A [known first difference](../tests/fail/byte-prefix-order.gown) decides the order even if a later byte is unknown. An earlier unknown byte keeps the comparison dynamic unless the two views start at the same position of the same buffer. Equal prefixes leave the lengths to decide the result. The checker can skip implicit zero runs in sparse buffers.

Integer comparison advances to the next change on either side. A known difference decides the result before any later unknown values. Two views starting at the same position of the same live buffer share the shorter prefix, even if all elements are unknown. Equal lengths alone do not establish that two independent allocations have equal elements.

For a known integer range, the checker visits each explicit value and each gap between writes once. A search can stop at its first match. An earlier unknown value can change that position. A negative extremum is a signed value and carries no missing-match explanation. A saved search or extremum result survives later mutations and retains the call location for diagnostics.

An `append` to an integer or byte buffer consumes the input and extends its initialized prefix in evaluation order. When the checker knows the previous length it records each new value at the old end. An unknown value masks any entry at the same position in an earlier snapshot. For a dynamic length, appending zero to a fresh zero fill still leaves every initialized element zero.

The compiler also tracks zero initialization for `[]int`. Reading through a shared element reference, borrowing a subrange or sorting a fresh buffer preserves its zeros. The checker records known writes as sparse entries over the initial values. A store through an element reference or a nested view updates each enclosing view at its own offset. If the position is unknown, the checker forgets the affected contents while retaining the descriptor. For `slices.Reverse` on a known interval, an element at index `i` within the interval moves to `len - 1 - i`. The checker reflects sparse entries in each enclosing view, including unknown values that obscure an initial zero. A zero- or one-element interval leaves the parent untouched even at a dynamic offset. When the checker knows all elements, `slices.Sort` orders the signed values within the interval. It places the run of implied zeros between negative and positive values without allocating a table for that run. A sort with an unknown input or custom comparator discards facts inside the sorted interval while keeping known neighbors where possible. A reversal or sort of unknown length can invalidate the whole buffer. A [clone of a subrange](../tests/pass/zero-int.gown) keeps independent values and bounds.

A fresh allocation from `make([]byte, n, c)` starts with `n` initialized zero bytes. Bounds checks still apply before each read. A shared view selects the same zero bytes, even with a dynamic offset. `bytes.TrimSpace` preserves the full interval because NUL is not white space. A write to a known index replaces the byte at that position in each enclosing view. An unknown value hides only the affected zero. An unknown index or opaque mutable call can affect any position, so it discards the fill along the loan chain. An [independent clone](../tests/fail/zero-byte.gown) keeps its own contents.

[Reading a known byte](../compiler/gownc/tests/byte_literals.rs) gives a scalar value at the current view's offset. Bounds are checked before using the byte. A saved integer remains independent of its original storage. When the bytes, position or length are unknown, the program retains its runtime checks.

Appending a known byte to a cloned literal first excludes the original bytes beyond the clone’s length. The source keeps its original contents. Searching or trimming the extended buffer sees the newly appended byte, even when it completes a multibyte character. An unknown appended value can require runtime checks.

Each [byte order read](../examples/byte-order.gown) takes a shared borrow during the call. The result has no loan, so the owner can be changed or moved after the last use of the input. A length or capacity known to be below four rejects the call even if the caller discards the result. Otherwise the ordinary indexed reads retain their runtime guards.

A store to a known position in a byte literal hides only that position when the new value is unknown. Views use offsets in the same backing storage. A later known write or copy can restore the value. A clone keeps its own snapshot. Appending to a cloned subrange discards any hidden suffix before adding the next byte. A read that includes an unknown byte still needs runtime checks.

A [word write](../examples/write-word.gown) requires an exclusive view of the destination for the duration of the call. A live shared view prevents the write. When both the start and word are known, the bounds pass records four new bytes at the corresponding positions of each containing view. An unknown word invalidates the overwritten values. An unknown start can invalidate additional positions.

The bounds pass reads four known bytes at the start of a valid view and interprets them in the selected byte order. A saved word keeps its unsigned value and the location of the call across subsequent writes. Changes to neighboring bytes do not affect the result. Unknown bytes within the word prevent the inference. A sparse allocation requires at most four element lookups, regardless of its length.

For a sparsely edited buffer, `bytes.TrimSpace` reads complete whitespace characters inward from the two edges of the selected interval. A zero or an invalid UTF-8 byte stops that edge. The remaining length excludes both trimmed ends. Capacity decreases only by the number of bytes removed from the front. Unknown bytes in the interior do not affect established boundaries. An unknown byte needed to decide a boundary leaves the check to runtime.

For a known byte literal, [trimming checks](../compiler/gownc/tests/byte_literals.rs) retain the exact remaining length and capacity. A write with a known position and value updates the literal in the child and in each containing view. A mutable call or unknown write can invalidate the literal and its search results. A separate clone keeps its own contents. Paths with different values can still agree on length.

[`bytes.TrimSpace`](../examples/trim-bytes.gown) borrows the original byte storage. This includes nested views of `bytes.Buffer.Bytes()`. The buffer cannot reset while a subsequent use of the trimmed result is reachable. A clone has independent storage.

[`strings.TrimSpace`](../examples/trim-space.gown) lends a subrange even if nothing remains. With a known literal and interval the compiler also checks indices against the trimmed byte length and rejects slices through partial characters. A replacement after the last read is valid.

A [string subrange](../examples/text-slices.gown) is an immutable loan. Its start and end are byte positions between UTF-8 code points. An empty subrange still borrows the owner. The reference can outlive the call that created it when the original owner survives. The caller releases only owned storage.

[Text results](../examples/text-views.gown) borrow exactly one parameter. A field passed as the argument lends only that field. A function returning a field of its record parameter keeps the record borrowed at the caller. A returned descriptor holds no cleanup obligation. Moving the owner or replacing the borrowed field before the last read fails with `E201`. An owned call result must be bound before lending it to a function that returns a text view.

A call to [`strings.Clone`](../examples/string-clone.gown) borrows its source until the call completes. Moving the result transfers its own cleanup obligation. Replacing the source after the last read leaves the copy valid. Replacing it before cloning through an existing reference fails with `E201`.

## Allocation failure during append

A buffer passed to `append` transfers its descriptor. If growth fails, the allocator still owes a live, unchanged old allocation to the caller. Gown then releases this one buffer and traps. A successful resize transfers the old allocation to the provider and returns a new live allocation to Gown. Only the final address can be released. Never mix providers or release a reference to an element. This rule covers growth of a consumed buffer and does not introduce general stack unwinding. See the [allocation counters](testing.md#native-memory-demonstration).

## Retained atomic targets

A [synchronized pointer](language.md#sharing-an-atomic-pointer) owns a reference to the target counter's shared state. Publishing a counter borrows its binding exclusively for the call. The pointer never stores the binding address. A successful load retains the target independently. CompareAndSwap checks the state identity under synchronization and the caller must still obey the normal rules for overlapping arguments. A raw stack address cannot be used as a target.

## Scoped pointer obligations

An [immediate dereference](language.md#scoped-raw-access) or [direct native argument](platform-abi.md#checked-element-addresses) borrows one integer from its original variable or fixed array. The variable supplies provenance, alignment, size and lifetime. Keep its address inside the expression and exclude overlapping access during a write. The checker rejects conflicting loans in both directions. The access cannot convert an owner to a pointer-sized integer, reinterpret its layout, free the storage or extend a lifetime. The operation provides neither synchronization nor volatile I/O.

## Bound receiver lifetime

`read := counter.Read` establishes the receiver loan at the binding. A call through `read` uses that loan. A write between binding and final call fails even if the method reads just one field. Direct invocation releases the loan after its last use. A callback argument carries the same loan for the full enclosing call. The receiver mode stays fixed through forwarding and through a projected interface. A value receiver consumes an owning record at binding time. The bound method then owns the only remaining copy and may consume it once.

## Borrowed callback inputs

Both [directory visitors](language.md#walking-a-directory-tree) and [text mappers](language.md#expanding-text-with-a-callback) hold shared loans through the invocation. A visitor receives an error by value. A text mapper produces an owned result that remains valid when the input changes. Forwarding these callbacks to a helper preserves the receiver permissions and the original lifetime. No reference may outlive the call. A caller can request an independent string with `strings.Clone` or metadata with `entry.Info()`. The checker rejects moving either borrowed value, conflicting access, task escape and C registration.

## Named plain record fields

A shared reference to a plain child keeps its enclosing field borrowed. For example, `lo := &r.Min` permits a change to `r.Max` through an exclusive parent while `lo` is live. Overwriting `r.Min`, moving an owning parent, mutating through `lo` or sending it to a detached worker is rejected. A read such as `lo := r.Min` instead copies the point. [Image tests](../compiler/gownc/tests/image.rs) check the distinct fields, overlapping writes and cleanup of the parent.

## Initializing embedded records

A promoted key identifies one field within an embedded value. The checker reserves each path before evaluating any values. It initializes a zeroed temporary per required child, processes values in their written order and transfers complete children from deepest to shallowest. Disjoint keys can share a parent. Overlapping paths fail before code generation. A scalar child copies with its parent. An owned child has a single release path. [The execution case](../tests/pass/promoted.gown) interleaves writes across three levels, moves a buffer and then transfers the enclosing value into a collection.

## Cleanup after a partial move

In [cleanup-order](../tests/pass/cleanup-order.gown) a fixed collection owns two byte buffers. The first element moves into a deferred call. The other stays in the collection. A successful return closes job 3 while evaluating the return expression. An early error instead leaves job 3 for automatic cleanup. Both paths execute the deferred calls in reverse registration order. Each consumes the selected element, closes job 2, inspects job 1 and closes job 1. The remaining element and the collection are released once. The explicit close consumes its receiver on both success and error.

## Cleanup paths

A struct containing strings, files or a `@drop` annotation owns its fields. A whole-value transfer clears all fields in the source. Replacing a field requires exclusive access to that field. An outstanding loan of a different field can survive the write. Replacing the entire struct requires exclusive access to it. Partial moves fail with `E205`.

The compiler emits release operations for remaining owners in reverse declaration order. It computes a return value first. Moving clears the source descriptor. A release skips a null data pointer, including on a branch that already transferred ownership. Assignment releases old storage before storing the new descriptor. Loop exits and updates account for locals in the scope being left. A discarded owned call result is released immediately. A trap terminates without stack unwinding.

[Automatic struct cleanup](../examples/cleanup.gown) runs once per initialized value on normal exits. The owner transfers its cleanup obligation even when all fields are integers. A moved slot has no obligation until reinitialized. A declared zero value has one. A shared receiver can inspect the fields before their release. A [fallible cleanup](../examples/fallible-cleanup.gown) called directly consumes the owner after the method returns. Both success and failure end the lifetime of the fields and clear the cleanup obligation. An outstanding borrow used after the call makes that consumption invalid. Borrowing a field across replacement of the owner fails with `E201`.

[File-owning records](../examples/file-record.gown) transfer their handles and string descriptors together. A move clears the source slots. Replacing a file or an entire record first evaluates the incoming value, then closes the outgoing active handles before storing the new value. During cleanup the compiler closes file fields in reverse declaration order and releases string fields in reverse declaration order. An uninitialized or transferred handle is null and never reaches the host close function. A file cannot move independently out of a record. A [live scanner](../tests/fail/file-field.gown) excludes replacement of its field while allowing disjoint field access.

[Allocation probes](../tests/memory.py) check successful transfers, replacement, discarded results, early return, loop control, growth and failed acquisition. They include string fields, line storage and scanner output. A [file probe](../tests/handle_probe.c) observes each close separately.

A [reader adapter](../compiler/gownc/src/sema/resources.rs) pairs a checked method with a borrowed receiver. The scanner borrows this pair, and `Bytes()` in turn borrows the scanner. Lifetime analysis follows these dependencies to the original owner. `Text()` makes an independent copy. A local scanner cannot be moved or returned. The [resource tests](../compiler/gownc/tests/resources.rs) cover overlapping access, registration, escape and cleanup.

| File resource path | Required action |
|---|---|
| Acquisition fails | Skip release of an inactive handle. |
| An active owner leaves scope on success or error | Clean up the remaining resource exactly once. |
| Ownership transfers | The new owner performs cleanup. |
| An explicit close consumes the handle | Mark it inactive to prevent a second close. |
| [`defer job.Finish()`](../examples/deferred-cleanup.gown) reserves a record | Keep individual fields accessible. Reject whole-record exclusive borrows, replacement, transfer and duplicate cleanup. |
| A conditional or repeated registration executes | Transfer each independent value to the function's pending calls. Reject a retained local loan or a conditional cleanup reservation. A loop exit preserves pending calls. |
| [A deferred argument](../examples/defer.gown) is evaluated | Copy scalars, retain handles, move owners and keep loans live through the call. A later registration cannot invalidate an earlier loan. Discard each owned result once. |
| `defer f.Close()` is registered | Allow temporary borrowing. Reject replacement, movement and duplicate registration. End dependent borrows before cleanup. |

Follow the [runtime design](runtime.md) for reservations and destruction order. `DropBranch` requires one close attempt on each successful acquisition path and zero on failure. `DeferredMove` rejects transfers after reservation. Detached tasks must never keep a reference beyond its owner's lifetime.

## Generic receivers and slot exchange

A specialized record owns every noncopyable field. Reborrowing a buffer or owner slice through a receiver preserves its permissions and lifetime. A [loan of a queued buffer](../tests/fail/queue-loan.gown) overlaps the exclusive receiver used by `Enqueue`. `slices.Exchange` checks exclusive access, evaluates the index and replacement, then performs an adjacent load and store. The previous value moves to the caller and discarded results are released. The slot stays initialized. [Growth](../examples/local/demo/queue.gown) replaces each old slot with a zero before moving the value into new storage.

## Logger lifetimes

[log.New](language.md#logging-to-a-writer) binds one exclusive writer and moves a string into the logger. The logger cannot move or escape to a deferred call or another task. Writer access resumes after the last use. The logger releases its current prefix during scope cleanup, before a borrowed file closes. Replacing a prefix first evaluates the replacement and then drops the old one. Discarding a newly created handle releases its owned storage immediately. Neither form closes the writer. See the [regression tests](../compiler/gownc/tests/logger.rs).

## Regular expression ownership

[Compile](language.md#compiling-and-matching-regular-expressions) borrows its pattern and returns an owned record that keeps a cloned string, program and character class storage. All three are private. The methods borrow this record for reading. A shared match call permits reuse of the input once it returns. A live instruction owner loan prevents a move or an exclusive borrow. [String](../src/regexp/regexp.gown) returns an independent copy. A failed compilation releases both work buffers and returns an empty record alongside the error.

[Find and Split](language.md#finding-and-splitting-regular-expression-matches) return owned strings, bytes or index arrays. A caller can move these results independently of the source and compiled expression. FindAll results own every inner buffer. Use a range borrow to inspect them or slices.Take to transfer one match. Longest requires an exclusive receiver and preserves the compiled instructions.

## Byte replacement callbacks

A [replacement callback](language.md#replacing-regular-expression-matches) can read the match through `&[]byte` only for the duration of the call. It must return an owned slice. Use `bytes.Clone` to keep the contents. The caller appends that result and releases it. The function value stays local. Binding a mutable method keeps an exclusive loan of its receiver through the final call. Passing the receiver as another conflicting argument fails before code generation.

## Nested byte buffers

[Byte submatches](language.md#extracting-regular-expression-captures) use `[][][]byte`. The outer owner holds one row per match. Each row owns the complete match and all captured byte buffers. Clone recursively copies those buffers, even through an owning record. Take transfers a row while keeping the remaining rows in the original collection. A live row loan conflicts with a take or move. A zero-valued field still requires both outer and inner cleanup helpers.

## Nested string slices

A [CSV batch](language.md#reading-and-writing-csv-batches) owns the outer slice, each row descriptor and every string. The caller can release the input and keep the result. A shared row loan prevents removal or growth while it remains live. Taking a row from an owned record field borrows the field exclusively for the operation and leaves the shortened slice in the record. Cloning a batch copies the rows and all strings independently. Cleanup visits each row exactly once, including on a failed ReadAll.

## CSV reader lifetimes

[NewReader](language.md#reading-csv-records) takes an exclusive input loan. A reader cannot be moved, copied, returned or shared with a task. Its configuration occupies separate storage and borrows of the settings retain the input loan. Read requires exclusive access to replace positions. FieldPos and InputOffset return integers, so subsequent reads cannot invalidate the returned values. Each successful or partial row owns its strings. Moving that row while a field reference remains live fails with E201.

## Tab writer lifetimes

[NewWriter](language.md#aligning-text-columns-with-tabs) exclusively borrows the destination through the last use of the writer. Each Write borrows its input only for that call. It copies pending bytes into the writer's buffer. A deferred Flush keeps the destination inaccessible through scope exit. The checker rejects [reads during this loan](../tests/fail/tabw-defer.gown) and [returning a writer by value](../tests/fail/tabw-escape.gown). The caller regains the destination after the last use even when Flush fails.

## CSV writer lifetimes

[The writer](language.md#writing-csv-records) holds an exclusive loan on the destination until its final use, including a deferred Flush. Borrowing Comma or UseCRLF keeps the endpoint loan live. The configuration fields occupy separate local storage. Looking up a field or updating its known value uses the writer's layout, even when the destination is a record with fewer fields. A mutable borrow of one setting leaves the other available. A call that mutates the writer requires both fields to be free. Register the file close before the deferred Flush.

## Reader lifetimes

`bytes.NewReader` and `strings.NewReader` share the input. Each cursor has its own offset. `io.LimitReader` exclusively borrows a reader. `io.TeeReader` takes an additional exclusive loan of its writer. The [stream operation in MIR](../compiler/gownc/src/mir/mod.rs) records every endpoint. `io.MultiReader` and `io.MultiWriter` keep an ordered list of borrowed interfaces. A reference to a nested adapter retains all of those loans, including the backing input of any cursor. [Loan analysis](../compiler/gownc/src/borrowck/mod.rs) keeps the writer and any shared cursor input live through indirect uses, including nested adapters and scanners. A read through the adapter has permission to use its endpoints. A separate write to the same output must wait until the last use. [The negative case](../tests/fail/tee-writer.gown) resets the buffer before a limited read finishes. The compiler rejects it with `E201`.

For [multiple streams](../tests/pass/go-multi.gown), a runtime EOF advances the read cursor. It does not shorten a static loan. Every endpoint stays borrowed until the adapter's last use, including endpoints reached through a nested reader or writer. Reject [mutation of the second input](../tests/fail/multi-source.gown) at line 9 with E201. The [compiler cases](../compiler/gownc/tests/io_streams.rs) permit a reset after the adapter's final use.

## Nested views of a field

A returned subrange can be relative to an owned field. When resolving a child view to its owner, discard the relative element index and preserve the field or fixed element that holds the buffer. For example, reading `tail[0]` in the [field test](../tests/pass/field-view.gown) accesses the third byte of `frame.Left`. It does not read field zero of `frame`. A write to `frame.Right` is independent. Assigning the entire frame or the lending field, moving the record or changing the same buffer conflicts until the child's last use.

The [overlap check](../compiler/gownc/src/borrowck/mod.rs) treats unknown element indices conservatively. A subrange of a standalone buffer still borrows that buffer. [Tests](../compiler/gownc/tests/subranges.rs) cover append and element mutation during a nested borrow and append after the final use.

## Returned record fields

A read-only result can refer to a byte or integer buffer field of a borrowed record. Validate the result type and trace each binding back through helper calls and interface dispatch to one borrowed parameter. The runtime descriptor selects the bytes or integers. Its element offsets cannot stand for field positions in the enclosing record.

When the caller supplies the whole record, the returned view protects that argument until the last use. Passing a single field to a helper protects only that field. Neither a local record nor a record passed by value can lend its storage beyond the call. See [a forwarded view](../tests/pass/view-origin.gown) and [an escaping local](../tests/fail/view-receiver.gown).

## Embedded handles

[Opening a file](language.md#opening-embedded-files) returns an owner with an independent cursor. A shared handle can provide Stat and ReadAt. A sequential read, a seek, a directory batch or Close needs an exclusive handle. Both byte read operations borrow their destination exclusively. Returned metadata and batches own their data. The [cursor conflict](../tests/fail/eopen-alias.gown) and [overlapping destination](../tests/fail/eopen-buffer.gown) fail before code generation. A [moved handle](../tests/fail/eopen-move.gown) cannot be closed by its former owner.

## Interface loans

A borrowed interface never owns the record. Conversion creates a loan of the original place. Passing a wider interface where a narrower one is required keeps this origin. The [view test](../tests/fail/interface-view.gown) rejects a mutation at line 10 and points to the borrow at line 9 and use at line 11. [Returning a local label](../tests/fail/interface-escape.gown) would release the owner while its bytes remain borrowed. Passing the same receiver as both an exclusive interface and a separate argument also [fails](../tests/fail/interface-overlap.gown).

## Listener and connection ownership

An explicit TCP close consumes a socket value and passes its encoded descriptor to the host exactly once. Closing through the original owner after a worker transfer or a previous close fails with `E204`. A close that conflicts with a live exclusive loan fails with `E201`. The [lifetime test](../tests/data/net/close.gown) covers repeated transfers, deferred cleanup and ordinary scope exit. A descriptor number may be reused only after its prior lifetime has ended.

Accepting a connection leaves the listener in place. Each successful accept or dial creates an independent owner. Passing it by value to a worker transfers responsibility for closing it. Each operation holds its receiver and the corresponding buffer loans until the call returns, including time spent suspended in the scheduler. An `io.Reader` or `io.Writer` view retains the owner's lifetime. A completed read releases the exclusive buffer loan on both success and failure. An explicit close consumes the handle. Automatic cleanup closes a live handle on scope exit. A deferred close reserves it until the deferred call runs.

## HTTP server lifetime

Constructing a server consumes the mux. Its route table stays immutable across tasks. The accepting task owns the listener and transfers each socket to exactly one worker. A canceled client releases its own connection. The worker on the other side observes EOF or a write failure. Shutdown waits for active owners to close. The callback may copy a path value, but cannot send a borrowed writer or request to a task. The [writer escape example](../tests/fail/writer-escape.gown) must fail before code generation.
