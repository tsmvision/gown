# Reading and fixing diagnostics

After `make build` at the repository root, reproduce a borrow conflict with this command.

```sh
./target/debug/gown check tests/fail/alias.gown
```

```text
tests/fail/alias.gown:6:2: E201: cannot write to 'n' during a shared borrow by 'r', last used at line 7
  6 | 	n = 42
    | 	^
note: tests/fail/alias.gown:5:2: shared borrow starts here
  5 | 	r := &n
    | 	^
note: tests/fail/alias.gown:7:10: borrow is still needed here
  7 | 	println(*r)
    | 	        ^
help: finish using the borrow before accessing the owner, or use disjoint storage
```

`6:2` marks the attempted change. In the [failing file](../tests/fail/alias.gown), `r` borrows `n` on line 5 and reads it on line 7. Move the write after that read as in the [accepted file](../tests/pass/alias-end.gown). To keep the old integer independently, use `old := n`.

## Missing or moved owner elements

The [branch example](../tests/fail/owner-path.gown) fails with `E209` on [line 12](../tests/fail/owner-path.gown#L12). The compiler marks the move on line 9 and the declaration on line 6. When the same take can run twice in a loop, the message identifies the previous iteration. A path that returns or definitely replaces the element cannot be the cause of a later missing value. [Restore the slot](../tests/pass/owner-paths.gown) on every continuing path before reading it again.

## Native layout errors

E301 identifies an unsupported layout at the field or annotation. A nested record must have a complete, earlier `@repr(C)` declaration. Use natural alignment. A query on a private record or an offset query without a field also fails with E301. A missing field is E101.

## Indirect worker captures

[An interface capture](../tests/fail/capture-interface.gown) reports `E207` at the outer launch on line 9. The notes identify the parameter on line 7 and the nested use on line 11. [A stored method](../tests/fail/capture-method.gown) reports the launch on line 7, the binding on line 6 and the use on line 8. Compute an independent value before the launch or give the worker an owned receiver.

## Sending borrowed data

[Sending a dereferenced borrowed buffer](../tests/fail/channel-borrowed.gown) fails with `E205` on line 4 and points to the loan declared on line 3. Transfer an owned buffer or copy the scalar data you need. Sending through a receive-only handle fails with `E102` at the arrow before the compiler examines the payload. Reading the original owner after the send fails with `E204` for either capacity.

## Method value lifetime

In [method-retained](../tests/fail/method-retained.gown), `E201` points to the write on line 9, the binding on line 8 and the last call on line 10. Move the write after the call. A [projection that changes receiver permissions](../tests/fail/method-projection.gown) fails with `E102` on line 11. Keep the receiver modes identical. A [detached call](../tests/fail/method-escape.gown) fails with `E205` on line 9 because the worker could outlive the borrow.

## Generic method calls

`E102` at [an invalid type argument](../tests/fail/method-constraint.gown) identifies the source method and lists its allowed types. A [missing argument](../tests/fail/method-inference.gown) identifies the first input needed for inference, excluding the receiver. An [interface method](../tests/fail/method-interface.gown) cannot declare its own parameter. Declare the generic method on a concrete type. `E203` at [an exclusive call through a shared receiver](../tests/fail/method-borrow.gown) points to the original read-only binding.

## Promoted keys

`E101` at the second key points back to the first claim on the storage. Remove the [duplicate key](../tests/fail/promoted-duplicate.gown) or put the inner initializer [inside the parent](../tests/fail/promoted-parent.gown). If two branches offer the same key at the same depth, use the enclosing record names. An unexported field in an imported package remains private. [Reading an owner after transfer](../tests/fail/promoted-moved.gown) produces `E204` at line 9. Read the field through its new owner instead.

## Numeric separators and newlines

[Two consecutive underscores](../tests/fail/number-separator.gown) fail with `E001` at 4:14, where the first separator lacks a following digit. Remove one underscore. A [line break before the body](../tests/fail/signature-newline.gown) ends the function signature with an implicit semicolon. `E002` identifies 3:12, points back to the closing parenthesis at 3:11 and suggests keeping the opening brace on that line.

## Raw address errors

E304 identifies a null origin, a nonliteral offset, misalignment or an access outside the allocation. For a byte offset into a fixed array, use an in-range multiple of the element width. E203 prevents a shared array from supplying a write. E301 reports an incompatible C parameter. E205 rejects storing or deferring a raw address. See [the native checks](testing.md#native-pointer-checks).

## Repeated or misordered cleanup

[E204 on a second close](../tests/fail/cleanup-twice.gown) identifies the first cleanup, including when that call failed. Handle its error without reusing the owner. [E206 on a later deferred close](../tests/fail/cleanup-after.gown) identifies the earlier registration that needs the owner after cleanup. Register cleanup first so the borrower runs first.

## Borrowed result origins

[E205 on the declaration](../tests/fail/view-ambiguous.gown) identifies the first two borrowed parameters when the signature has no unique origin. A caller earlier in the file gets the same diagnostic. For an interface method, the receiver already supplies the origin and a note identifies the extra input. [E205 on a return](../tests/fail/view-receiver.gown) points back to the local owner that would be released. Return an owned value or tie the view to one surviving parameter.

## Locations and priority

The CLI reports `file:line:column: code: message`. [Span](../compiler/gownc/src/lib.rs) counts lines and UTF-8 byte columns from one. A tab occupies one byte. A three-byte character advances the column by three. The compiler reports one error per invocation.

A [grouped writer capture](../tests/fail/group-writer.gown) fails with `E207` on line 11. The writer on line 9 could expire before the use on line 12. Calling `Wait` does not move the writer into the group. [Copying a group](../tests/fail/group-copy.gown) fails with `E205` on line 8. Borrow the group when calling a synchronous helper.

The [captured buffer](../tests/fail/capture-owner.gown) moves at the launch on line 5. Reading it on line 8 fails with `E204`. In the [borrowed capture](../tests/fail/capture-borrow.gown) the launch on line 6 fails with `E207`. The notes identify the reference on line 5 and the worker use on line 7.

A [nested registration](../tests/fail/defer-nested.gown) cannot keep a reference to a block local until function exit. `E206` identifies the borrowed argument on line 8. Pass by value or place the registration alongside the owner in the outer function block.

A [deferred owner](../tests/fail/defer-owner.gown) moves at registration on line 7. Reading it on line 8 fails with `E204`. With a [borrowed argument](../tests/fail/defer-loan.gown) the mutation on line 8 fails with `E201`. Register a resource close before a deferred call that borrows it. Otherwise `E206` reports that cleanup would run before the borrower.

Closing the receive-only result of `ctx.Done()` fails with `E102` at [line 8](../tests/fail/cancel-close.gown#L8). Calling `cancel()` after sending an owner to a worker leaves that owner moved. The [attempted reuse](../tests/fail/cancel-move.gown#L12) fails with `E204` and points back to the launch on line 10.

When passing a function as a callback, `E102` gives the required signature at the argument and the supplied signature at the declaration or import. For a [width mismatch](../tests/fail/callback-width.gown), the help identifies input 2 and compares `uint32` with `int`. Borrowing is part of the input type. For a generic function the help lists the mismatch for each eligible instance, or just the selected instance for an explicit type argument.

For a local package, the CLI shows the file supplied by `--package` or discovered under `--package-root`. A missing dependency points to the import that needs a mapping. A cycle points to the import that closes it. The `E101` message lists the imports in order, for example `demo/shop/order -> vendor/price -> demo/shop/order`. The final path repeats the package that is already being loaded. A bad body points into the defining file even if no caller uses the function. When two packages declare identically shaped structs, a mismatched borrow names the expected and actual types using the caller's aliases. Accessing a private field or method gives `E101`. For an excluded type argument on an imported function, `E102` names the call using its local alias and lists the allowed types at the import.

Lexing covers the entire file before parsing. Signature collection, body lowering, ownership checks and static bounds analysis follow. The first failing stage determines the diagnostic. An error can therefore point to a later line than an issue in another stage.

`check`, `emit-llvm`, `build` and `run` all reject a source error with exit status 1. The error goes to standard error. The compiler emits no IR, invokes no linker and leaves existing output untouched. [CLI tests](../tests/smoke.py) run each negative case with an unavailable backend to verify that validation finishes first.

The caret marks the primary location. A `note` points to a related operation, such as the original move, an overlapping argument, the start of a borrow or its later use. A `help` line suggests a correction when one is available.

When a saved search, count or comparison supplies an invalid index or zero divisor, follow the note to the call. In [search-miss.gown](../tests/fail/search-miss.gown), `bytes.IndexByte` on line 7 returns −1. Line 8 uses that result as an index. Handle the miss without indexing. If the call is itself the failing expression, the primary message includes the result. When two paths produce the same number at different sites, the compiler reports the number without naming either site.

Arithmetic can change a saved result. In [search-self.gown](../tests/fail/search-self.gown), `bytes.Index` returns zero and `pos-1` evaluates to −1. The note distinguishes both values. For a [split UTF-8 character](../tests/fail/search-split.gown), the notes show both the string literal and the search that produced the endpoint. The same check applies to byte values, buffer dimensions and conversions to `uint32`. When several calls contribute to one number, the diagnostic omits a single origin.

## Diagnostic codes

| Code | Stage | Example | Remedy |
|---|---|---|---|
| `E001` | Lexer | Invalid UTF-8, `1 ^ 2`, unterminated text or oversized integer | Check supported operators, escapes and literal range. |
| `E002` | Parser | Wrong executable package, reserved name, missing bracket or excessive nesting | Check the [grammar](language.md). Split complex expressions into locals. |
| `E101` | Names and signatures | Missing entry point, duplicate declaration, unknown local or call | Declare names first. Use `=` to update an existing value. |
| `E102` | Types and calls | Wrong arity, `println(p)` for a reference, nested reference or incompatible argument | Read an integer through `*p` and match the signature. An [integer conversion](../tests/fail/fractional-int.gown) requires an integral constant in range. Use integer operands for [bit masks](../tests/fail/float-mask.gown). For Boolean operands use `&&` or `\|\|`. |
| `E103` | Control flow | Missing or mismatched return, unreachable code or misplaced `break` or `continue` | Check the result type and all exits. |
| `E104` | Bounds | Provably invalid index or slice bound, too many initializers or a manual wait count outside 0 to 2³¹ − 1 | Check the container length or balance each `Add` with the corresponding number of `Done` calls. |
| `E105` | Value limits | Invalid length, capacity, growth, byte value, narrowing conversion, uninitialized map hash seed, JSON float width, tab writer options or HTTP status | Use nonnegative widths, padding and flags and a pad byte in `0..=255`. Pass 32 or 64 to `jsontext.AppendFloat`. Keep `uint32` inputs within `0..=4294967295`. Use HTTP status 100 through 599. Ensure `0 <= length <= capacity <= 1152921504606846975` and bytes fit in `0..=255`. |
| `E106` | Arithmetic | An integer constant overflows its type or a floating-point constant is nonfinite | Reduce the operands or restructure the calculation to keep intermediate results in range. |
| `E107` | Arithmetic | An integer divisor is known to be zero or a floating-point constant divides by zero | Check the divisor before `/` or `%`. Use a nonzero initializer. |
| `E108` | Arithmetic | A [shift count](../tests/fail/negative-shift.gown) is known to be negative | Check the count before `<<` or `>>`. |
| `E201` | Borrow checking | Access during an exclusive borrow or overlapping mutable arguments | End the borrow earlier or use disjoint storage. |
| `E202` | Permissions | `p := &x` followed by `*p = 2` | Borrow with `&mut x` at the original binding if writing is necessary. |
| `E203` | Permissions | Plain value or shared reference passed to a mutable parameter | Pass `&mut x` or an existing exclusive reference. |
| `E204` | Moves | A previous assignment or call consumed a string, struct, buffer, map or file | Borrow for reading, or initialize the owner on all incoming paths. |
| `E205` | Lifetimes | Returning a local view, retaining a callback or moving out of a borrow or record field | Return an owner or a view tied to one input. Keep callbacks in scope and move records as a unit. |
| `E206` | Cleanup | Invalid reservation, conflicting use of a reserved owner, invalid `@drop` signature or invalid cleanup call | Reserve cleanup once at function scope. Give automatic cleanup a shared receiver, no arguments and at most one `error` result. |
| `E207` | Lifetime | A detached call could outlive borrowed storage | Remove `go` and finish the call while the owner is alive. |
| `E208` | Channels | A known closed channel receives a send or second close, or a nil channel is closed | Complete all sends before close. Follow aliases to the earlier close location. |
| `E209` | Initialization | A [fixed element](../tests/fail/owner-hole.gown) can be vacant on an incoming path, or an owner literal omits values | Initialize the named slot on every path. Start an owner slice with length zero or a complete literal. |
| `E210` | Synchronization | A local lock is held in a conflicting mode, a release has no matching acquisition or a Once initializer captures its own receiver. A condition can also be uninitialized or missing the required lock. A direct `sync.Pool.New()` call can have no assigned factory. A cancel function can be uninitialized | Use a cancellation function returned by a context constructor. Set the pool's `New` field before calling it or use `Get`. Use `sync.NewCond` and hold `L` when calling Wait. Keep the active Once out of its initializer. Pair `Unlock` with `Lock` and `RUnlock` with `RLock`. Release the old mode before changing modes. |
| `E301` | C ABI | Invalid convention, reserved symbol or unsupported C signature | Use `"C"`, free functions, integer or Boolean values, integer borrows, borrowed nonempty fixed arrays, borrowed `@repr(C)` structs or synchronous callbacks and at most one integer or Boolean result. |
| `E302` | Target and profile | Allocation in `core`, output in `alloc` or a host profile on Cortex-M4 | Remove the dependency or choose a supported target and profile. |
| `E303` | Runtime | Unsupported task signature, callee or profile | Use a named Gown worker in `std` with transferable values or call it synchronously. |
| `E304` | Raw access | A raw dereference [outside the block](../tests/fail/raw-outside.gown), [inside a nested function](../tests/fail/raw-nested.gown) or on unsupported storage | Prefer ordinary references. Use a local `unsafe` block for the documented integer operation. |

[Semantic analysis](../compiler/gownc/src/sema/mod.rs) diagnoses `E202` and `E203`. Explicitly passing `&n` to `&mut int` gives `E102`. The [borrow checker](../compiler/gownc/src/borrowck/mod.rs) determines `E201` from MIR access order and overlapping places.

For a read-only `r := &a`, an attempted write or mutable call points to the original binding and suggests `r := &mut a`. Taking `&mut r` would address the reference itself. If `r` is a parameter, consider whether the function needs `r &mut int` and whether its caller can grant that permission.

## Limits of static checking

When a send or a worker argument expects an owned buffer, a named borrowed view fails with `E205` at the argument. The note identifies the binding that only borrows storage. Finish using the view and move the owner, or create an explicit independent copy.

The compiler tracks exact integers in scalars, fixed arrays, struct fields and literal-key maps, along with buffer lengths and capacities within a function. It discards a fact when control-flow paths disagree or a mutable call can change it. It checks every index and buffer dimension that it can prove invalid, including values reached through assignments and views. Unknown input, changes inside opaque calls and memory availability can still require runtime checks. Dynamic bounds violations and allocation failures trap. External C code must respect its declared signature.

## Reproducers

| Input | First diagnostic | Fix |
|---|---|---|
| [alias.gown](../tests/fail/alias.gown) | `6:2 E201` | Move the write after the last read. |
| [argument.gown](../tests/fail/argument.gown) | `9:2 E201` | Compute `other := n` first and call `update(&mut n, other)`. |
| [readonly.gown](../tests/fail/readonly.gown) | `6:2 E202` | Declare `p := &mut x`. |
| [select-closed.gown](../tests/fail/select-closed.gown) | `10:11 E208` | `default` cannot win against a closed send. The alias closed on line 6. |
| [select-default.gown](../tests/fail/select-default.gown) | `6:2 E002` | Keep one default. The first occurs on line 5. |
| [select-moved.gown](../tests/fail/select-moved.gown) | `11:10 E204` | Read `data` only in the default or reinitialize it on the send path. |
| [channel-moved.gown](../tests/fail/channel-moved.gown) | `7:10 E204` | Use the received buffer. The send on line 6 consumed `data`. |
| [channel-loan.gown](../tests/fail/channel-loan.gown) | `7:8 E201` | Finish using `view` before the send. Its last use is on line 8. |
| [missing-mut.gown](../tests/fail/missing-mut.gown) | `9:9 E203` | Call `change(&mut n)`. |
| [same-field.gown](../tests/fail/same-field.gown) | Line 7, `E201` | Use separate fields. |
| [loop-loan.gown](../tests/fail/loop-loan.gown) | Line 7, `E201` | Bind a fresh reference each iteration. |
| [bounds.gown](../tests/fail/bounds.gown) | Line 4, `E104` | Access element 0 or 1. |
| [moved.gown](../tests/fail/moved.gown) | Line 5, `E204` | Inspect the new owner `b`. |
| [result-duplicate.gown](../tests/fail/result-duplicate.gown) | Line 3, `E101` | Give the result a name distinct from the input. |
| [result-shadow.gown](../tests/fail/result-shadow.gown) | Line 5, `E103` | Rename the inner binding or explicitly return its value. |
| [result-moved.gown](../tests/fail/result-moved.gown) | Line 8, `E204` | Reinitialize the result after passing ownership to `consume`. |
| [json-word-loan.gown](../tests/fail/json-word-loan.gown) | Line 9, `E201` | Finish reading the borrowed integer before passing it as an exclusive output. |
| [capacity-index.gown](../tests/fail/capacity-index.gown) | `5:9 E104` | The capacity limits the length to four. Check the current length before selecting a smaller index. |
| [short-move.gown](../tests/fail/short-move.gown) | `8:9 E204` | On the true path, `consume` takes the buffer on line 7. Borrow the input or restore ownership before reading it. |
| [make-size.gown](../tests/fail/make-size.gown) | `5:9 E104` | The index equals the length supplied on line 4. Use a smaller nonnegative index. |
| [make-capacity.gown](../tests/fail/make-capacity.gown) | `5:9 E104` | The index equals the capacity. Check against the initialized length. |
| [capacity-source.gown](../tests/fail/capacity-source.gown) | `6:9 E104` | The capacity read on line 4 sets the new buffer's upper bound. |
| [offset-array.gown](../tests/fail/offset-array.gown) | `6:15 E104` | Adding four to the source length cannot select any of the four array elements. |
| [bound-limit.gown](../tests/fail/bound-limit.gown) | `6:9 E104` | Even at full capacity the destination has no element at `cap(src) + 4`. |
| [wide-size.gown](../tests/fail/wide-size.gown) | `5:9 E104` | Widening `n` preserves its value. The index must be smaller than the length `int(n)`. |
| [narrow-end.gown](../tests/fail/narrow-end.gown) | `5:9 E104` | Converting `len(data)` to `uint32` still gives the first invalid index whenever the conversion succeeds. |
| [reduced-size.gown](../tests/fail/reduced-size.gown) | `5:9 E104` | The allocation has length `n - 1`. Check it is nonempty before reading the last element at `n - 2`. |
| [reduced-capacity.gown](../tests/fail/reduced-capacity.gown) | `4:10 E105` | Reserve at least `n` elements for a buffer of length `n`. |
| [append-length-limit.gown](../tests/fail/append-length-limit.gown) | `7:11 E105` | Only three more elements fit even at the largest legal capacity. Appending four bytes cannot succeed. |
| [make-offset.gown](../tests/fail/make-offset.gown) | `5:10 E105` | Even an empty source needs five elements after adding the offset on line 4. Omit the smaller capacity or reduce the requested length. |
| [make-order.gown](../tests/fail/make-order.gown) | `5:10 E105` | The requested length `size` is one greater than the capacity `n`. Allocate `size` elements or reduce the length to `n`. |
| [saved-allocation.gown](../tests/fail/saved-allocation.gown) | `7:9 E104` | The size saved on line 4 still sets the length of `dst` at line 5. Only `src` grew. |
| [offset-size.gown](../tests/fail/offset-size.gown) | `5:9 E104` | The index adds one to the allocated length. A signed wrap would produce a negative index. |
| [offset-end.gown](../tests/fail/offset-end.gown) | `6:9 E104` | The index adds 2 to a saved length. Check for nonempty input before using the last element. |
| [make-end.gown](../tests/fail/make-end.gown) | `6:9 E104` | The length read on line 4 sets the new buffer's size. Check for a nonempty buffer before using `end - 1`. |
| [clone-end.gown](../tests/fail/clone-end.gown) | Line 8, `E104` | The note points to line 6. The saved source length is also the clone's length, so it cannot index the clone. |
| [clone-bounds.gown](../tests/fail/clone-bounds.gown) | Line 7, `E104` | The UTF-8 clone has two bytes. Only indices 0 and 1 are valid. |
| [append-saved-end.gown](../tests/fail/append-saved-end.gown) | `8:9 E104` | Four bytes were added on line 7. The saved length plus four is the new end, past the final byte. |
| [saved-length.gown](../tests/fail/saved-length.gown) | Line 5, `E104` | The note points to the saved length on line 4. Check for nonempty input before reading `input[end - 1]`. |
| [array-index.gown](../tests/fail/array-index.gown) | Line 6, `E104` | The second offset is 2. Use an offset less than the length of the target array. |
| [record-value.gown](../tests/fail/record-value.gown) | Line 8, `E105` | Moving the record preserves the value -1. Check the field before converting it to `uint32`. |
| [narrow-known.gown](../tests/fail/narrow-known.gown) | Line 6, `E105` | After the increment the value is 4294967296. Keep the signed value or check it before converting. |
| [narrow-negative.gown](../tests/fail/narrow-negative.gown) | Line 4, `E102` | Use a signed type for a negative number. |
| [const-first.gown](../tests/fail/const-first.gown) | Line 4, `E002` | Give the first entry its own initializer. |
| [const-repeat.gown](../tests/fail/const-repeat.gown) | Line 5, `E106` | The repeated expression uses `iota = 1`. Choose an initial value low enough for every entry. |
| [const-cycle.gown](../tests/fail/const-cycle.gown) | Line 4, `E101` | Break the cycle by assigning one name an independent value. |
| [const-index.gown](../tests/fail/const-index.gown) | Line 7, `E104` | For a nonempty array, the final index is one less than its length. |
| [const-write.gown](../tests/fail/const-write.gown) | Line 6, `E202` | Start with `n := Limit` and increment `n`. |
| [bytes-reset.gown](../tests/fail/bytes-reset.gown) | Line 9, `E201` | Search the view before resetting its buffer or keep an explicit clone. |
| [copy-end.gown](../tests/fail/copy-end.gown) | Line 8, `E104` | The clone has exactly as many bytes as the input. Check that the count is positive and subtract one to read the last byte. |
| [copy-string.gown](../tests/fail/copy-string.gown) | Line 5, `E102` | Use a `[]byte` destination to receive the UTF-8 bytes of a string. |
| [range-array.gown](../tests/fail/range-array.gown) | Line 6, `E201` | Even an index-only range loop borrows the fixed array. Use an ordinary counted loop for in-place writes. |
| [pattern-count.gown](../tests/fail/pattern-count.gown) | `9:10 E104` | Three empty matches give an index equal to the byte length. |
| [pattern-order.gown](../tests/fail/pattern-order.gown) | `8:15 E107` | The two string views compare equal, so their comparison result is a zero divisor. |
| [search-nested.gown](../tests/fail/search-nested.gown) | `9:13 E107` | Both paths select bytes 2 and 3 from the same buffer. Their comparison gives a zero divisor. |
| [zero-byte.gown](../tests/fail/zero-byte.gown) | `9:15 E107` | The cloned bytes still contain zero after the original buffer changes. Initialize the correct owner before dividing. |
| [zero-search.gown](../tests/fail/zero-search.gown) | `8:9 E104` | A zero-filled allocation never contains byte 1. Handle the missing value before selecting an element. |
| [zero-count-end.gown](../tests/fail/zero-count-end.gown) | `9:9 E104` | Counting a single zero in a fresh byte buffer gives its length, one past the last valid index. |
| [zero-int.gown](../tests/fail/zero-int.gown) | `6:14 E107` | A reference to an element of a new integer buffer reads zero, so division by that element fails. |
| [copy-byte-value.gown](../tests/fail/copy-byte-value.gown) | `6:15 E107` | The first UTF-8 byte of λ is 206. Subtracting 206 after copying that byte gives a zero divisor. |
| [abi-bool-borrow.gown](../tests/fail/abi-bool-borrow.gown) | `4:17 E301` | C Boolean parameters must be passed by value. A Gown Boolean reference has a different storage contract. |
| [abi-predicate-result.gown](../tests/fail/abi-predicate-result.gown) | `8:9 E102` | The C predicate requires a Boolean result. The forwarded callback returns an integer. |
| [explicit-callback.gown](../tests/fail/explicit-callback.gown) | `8:10 E102` | The selected unsigned predicate cannot receive two signed integers. The compiler honors the explicit type. |
| [generic-predicate.gown](../tests/fail/generic-predicate.gown) | `7:15 E102` | The first parameter of this generic function is a predicate. The supplied function returns an integer. |
| [generic-callback-input.gown](../tests/fail/generic-callback-input.gown) | `8:19 E102` | The Boolean instance needs `func(bool) bool`. The forwarded callback takes an integer as its first argument. |
| [range-zero.gown](../tests/fail/range-zero.gown) | `6:16 E107` | Each iteration reads a zero from the new integer buffer, so the divisor is always zero. |
| [int-slice-value.gown](../tests/fail/int-slice-value.gown) | `8:10 E104` | A nested writable view stores 4 in element 2. Using that value as an index reaches the end of a four-element buffer. |
| [append-value.gown](../tests/fail/append-value.gown) | `8:15 E107` | The clone ends before the second source element. Appending a zero makes the new divisor zero. |
| [int-search.gown](../tests/fail/int-search.gown) | `9:10 E104` | The saved search position is -1. A later write does not change the previous result. |
| [int-compare.gown](../tests/fail/int-compare.gown) | `9:14 E107` | Both arguments select elements 2 and 3 from the same suffix. The comparison is zero on every successful call. |
| [binary-end.gown](../tests/fail/binary-end.gown) | `8:10 E104` | The insertion position after 7 is 4. It is one past the last initialized element. |
| [slice-join.gown](../tests/fail/slice-join.gown) | `6:14 E107` | Both incoming paths leave element 1 equal to zero. A change to element 0 cannot change that divisor. |
| [element-call.gown](../tests/fail/element-call.gown) | `11:14 E107` | The reference captured index 1. Calling through it cannot change the zero in element 0. |
| [copy-int-prefix.gown](../tests/fail/copy-int-prefix.gown) | `8:15 E107` | The first element copied into the writable suffix is zero. Reading it through the owner produces a zero divisor. |
| [callback-ambiguous.gown](../tests/fail/callback-ambiguous.gown) | `11:10 E102` | All three scalar types match the generic function. Specify `apply[int]` or `keep[int]`. |
| [callback-conflict.gown](../tests/fail/callback-conflict.gown) | `11:16 E102` | The first callback produces a Boolean. The second requires an integer. Choose a matching pair. |
| [reverse-zero.gown](../tests/fail/reverse-zero.gown) | `9:15 E107` | Reversing a nested view moves the zero from index 2 to index 4 of the owner. The divisor is zero. |
| [sort-zero.gown](../tests/fail/sort-zero.gown) | `9:15 E107` | The sorted interval starts at index 1. Its two negative elements put zero at index 3 in the owner. |
| [byte-neighbor.gown](../tests/fail/byte-neighbor.gown) | `8:15 E107` | The nested write updates index 3 of the owner. Index 2 still holds its initial zero, making the divisor invalid. |
| [byte-append.gown](../tests/fail/byte-append.gown) | `9:15 E107` | The owned clone ends before the source's final byte. Appending zero sets the divisor at index 2 of the new owner. |
| [byte-edit-search.gown](../tests/fail/byte-edit-search.gown) | `11:14 E107` | The write puts 255 at index 2. The subsequent search finds it there, so subtracting 2 gives a zero divisor. |
| [binary-value.gown](../tests/fail/binary-value.gown) | `10:15 E107` | The read on line 8 returns `2147483648`. The later store leaves the saved word unchanged, so subtracting that value produces a zero divisor. |
| [byte-pattern-suffix.gown](../tests/fail/byte-pattern-suffix.gown) | `10:14 E107` | The two overlapping three-byte matches start at offsets 2 and 3 in the view. The last index is 3 even if the earlier unknown byte also matches. |
| [byte-prefix-order.gown](../tests/fail/byte-prefix-order.gown) | `10:14 E107` | At index 1, 128 exceeds 127. The unknown suffix cannot change the comparison result of 1. |
| [byte-known-suffix.gown](../tests/fail/byte-known-suffix.gown) | `9:14 E107` | The last match is at offset 2 in the selected view. An earlier unknown byte cannot change that position. |
| [byte-join.gown](../tests/fail/byte-join.gown) | `10:14 E107` | Both branches leave index 1 equal to 22. Subtracting 22 makes the divisor zero. |
| [byte-copy-hole.gown](../tests/fail/byte-copy-hole.gown) | `8:14 E107` | The copied middle byte is unknown, but the last copied byte at index 3 is 6. The divisor is zero. |
| [binary-neighbor.gown](../tests/fail/binary-neighbor.gown) | `8:14 E107` | A four-byte write starting at index 1 leaves index 5 equal to 88, so the divisor is zero. |
| [binary-append-loan.gown](../tests/fail/binary-append-loan.gown) | `8:41 E201` | The call moves the packet while its header is still needed on line 9. Read the header before appending. |
| [binary-write-short.gown](../tests/fail/binary-write-short.gown) | `7:29 E104` | A four-byte store exceeds the initialized length of three. Grow or replace the buffer first. |
| [binary-short.gown](../tests/fail/binary-short.gown) | `7:41 E104` | Decoding a word needs four initialized bytes. The input has length three and capacity eight. |
| [byte-pattern-count.gown](../tests/fail/byte-pattern-count.gown) | `11:15 E107` | The selected interval contains exactly one zero byte. The note on line 10 identifies the count used to form the divisor. |
| [byte-sparse-trim.gown](../tests/fail/byte-sparse-trim.gown) | `10:10 E104` | A space and a tab leave one NUL in the view. Index 1 equals the remaining length. |
| [byte-sparse-search.gown](../tests/fail/byte-sparse-search.gown) | `10:10 E104` | The only 255 bytes are outside the searched window. The note on line 9 explains why the result is −1. |
| [byte-copy-neighbor.gown](../tests/fail/byte-copy-neighbor.gown) | `7:15 E107` | The transfer writes one byte at index 2. The adjacent byte at index 3 remains zero. |
| [byte-copy-search.gown](../tests/fail/byte-copy-search.gown) | `10:14 E107` | Copying a single byte through the child view puts 90 at position 2 of the owner. Its search position minus 2 is zero. |
| [byte-append-search.gown](../tests/fail/byte-append-search.gown) | `9:14 E107` | The cloned prefix has length one. The appended byte is at position 1, so the divisor is zero. |
| [byte-append-range.gown](../tests/fail/byte-append-range.gown) | `6:22 E105` | The original byte still holds 255 after the first append. The next value, 256, exceeds the byte range. |
| [search-full.gown](../tests/fail/search-full.gown) | `8:9 E104` | The nested slices cover the whole input, so its last match starts at zero. |
| [search-self.gown](../tests/fail/search-self.gown) | `8:9 E104` | The first occurrence of a view in itself starts at zero. Subtracting one gives an invalid index. |
| [compare-self.gown](../tests/fail/compare-self.gown) | `9:13 E107` | The same record field compares equal to itself. Check the other operand before dividing. |
| [pattern-length.gown](../tests/fail/pattern-length.gown) | `7:9 E104` | The last empty match equals the length even for a string parameter. |
| [pattern-longer.gown](../tests/fail/pattern-longer.gown) | `8:9 E104` | A suffix missing one byte cannot contain the entire input. |
| [pattern-miss.gown](../tests/fail/pattern-miss.gown) | `9:10 E104` | The final byte of the pattern is outside the searched view. The search returns −1. |
| [pattern-end.gown](../tests/fail/pattern-end.gown) | `8:10 E104` | The last match for an empty pattern is one past the final byte. |
| [search-miss.gown](../tests/fail/search-miss.gown) | `8:10 E104` | The missing byte yields −1, which cannot index the original buffer. |
| [search-split.gown](../tests/fail/search-split.gown) | `8:16 E104` | Byte 187 starts inside a two-byte character. Slice at a character boundary. |
| [index-byte-high.gown](../tests/fail/index-byte-high.gown) | `7:32 E105` | The byte 255 plus one is too large to search for. |
| [index-byte-low.gown](../tests/fail/index-byte-low.gown) | `6:36 E105` | Search for an unsigned byte, even when the string is empty. |
| [byte-index-value.gown](../tests/fail/byte-index-value.gown) | `9:10 E104` | The first trimmed byte is 255. The destination contains only two elements. |
| [byte-divisor.gown](../tests/fail/byte-divisor.gown) | `6:14 E107` | The selected byte is zero. Provide a nonzero divisor. |
| [text-byte-value.gown](../tests/fail/text-byte-value.gown) | `7:2 E105` | Adding 50 to the first byte of `λ` gives 256. Use a wider destination. |
| [trim-bytes-end.gown](../tests/fail/trim-bytes-end.gown) | `8:10 E104` | Only the byte 255 remains after trimming. Read index zero. |
| [trim-bytes-loan.gown](../tests/fail/trim-bytes-loan.gown) | `9:2 E201` | Reset the buffer after the last read of the trimmed bytes. |
| [trim-bytes-write.gown](../tests/fail/trim-bytes-write.gown) | `8:2 E202` | Use `bytes.Clone` before editing the trimmed bytes. |
| [trim-space-loan.gown](../tests/fail/trim-space-loan.gown) | `8:10 E201` | Delay the move until the trimmed text has been read or use `strings.Clone`. |
| [trim-space-end.gown](../tests/fail/trim-space-end.gown) | `7:10 E104` | The trimmed result has two bytes. Read index zero or one. |
| [text-split.gown](../tests/fail/text-split.gown) | `6:16 E104` | End the subrange at offset 2 or 5 to avoid splitting `猫`. |
| [text-slice-return.gown](../tests/fail/text-slice-return.gown) | `6:16 E104` | The first byte alone cannot contain `λ`. Return both bytes. |
| [text-slice-mutation.gown](../tests/fail/text-slice-mutation.gown) | `5:10 E202` | Use a shared string slice or copy the bytes to writable storage. |
| [text-view-loan.gown](../tests/fail/text-view-loan.gown) | `8:2 E201` | Move the replacement after the last read of `view` or clone it first. |
| [text-view-local.gown](../tests/fail/text-view-local.gown) | `5:2 E205` | Return a string by value or borrow from a surviving parameter. |
| [text-view-temporary.gown](../tests/fail/text-view-temporary.gown) | `7:16 E205` | Bind the result of `makeText` before passing it to `relay`. |
| [switch-case.gown](../tests/fail/switch-case.gown) | `9:10 E102` | The value of `40+2` already appears as `Ready`. Keep one of them. |
| [switch-default.gown](../tests/fail/switch-default.gown) | `7:2 E002` | Merge the default clauses. The note marks the first one. |
| [switch-return.gown](../tests/fail/switch-return.gown) | `3:6 E103` | A break can reach the end of the function. Return a result on that path. |
| [switch-move.gown](../tests/fail/switch-move.gown) | `11:10 E204` | Testing the second alternative may consume the buffer. Borrow it or replace it before the index. |
| [window-size.gown](../tests/fail/window-size.gown) | `10:18 E104` | Only two initialized elements remain after the starting offset at `10:15`. Reduce the size or use a longer input. |
| [interval-arguments.gown](../tests/fail/interval-arguments.gown) | `9:13 E104` | The lower bound 3 exceeds the upper bound 1 at `9:16`. Pass the smaller index first. |
| [returned-bounds.gown](../tests/fail/returned-bounds.gown) | `14:10 E104` | Both calls return the same two-element view. Use index 0 or 1. |
| [slice-offset.gown](../tests/fail/slice-offset.gown) | `6:9 E104` | A tail starting at index 1 is one element shorter than the source. The saved index equals the length of the tail. |
| [mutable-slice.gown](../tests/fail/mutable-slice.gown) | `6:10 E203` | Borrow the owner exclusively or clone the shared view before writing. |
| [mutable-conflict.gown](../tests/fail/mutable-conflict.gown) | `6:10 E201` | Read through `part` or wait until after its last use on line 7. |
| [slice-bounds.gown](../tests/fail/slice-bounds.gown) | `6:16 E104` | The upper bound is 3 and the initialized length is 2. Spare capacity cannot extend a shared view. |
| [slice-borrow.gown](../tests/fail/slice-borrow.gown) | `10:16 E201` | Finish using the returned subrange before appending or clone the view. |
| [range-loan.gown](../tests/fail/range-loan.gown) | Line 6, `E201` | The next iteration still needs the view. Write to a separate destination or use an indexed loop for in-place updates. |
| [copy-alias.gown](../tests/fail/copy-alias.gown) | Line 6, `E201` | Use separate owners for the destination and the source view. |
| [view.gown](../tests/fail/view.gown) | Line 5, `E201` | Finish reading `first` before appending. |
| [string-write.gown](../tests/fail/string-write.gown) | Line 5, `E202` | Use `[]byte` for mutable contents. |
| [sql-moved.gown](../tests/fail/sql-moved.gown) | Line 7, `E204` | Read the first result or issue another query before calling `Scan` again. |
| [sql-out.gown](../tests/fail/sql-out.gown) | Line 6, `E201` | Finish reading the old value before scanning into it. |
| [file-partial-move.gown](../tests/fail/file-partial-move.gown) | `10:10 E205` | Borrow the file or move the entire record. |
| [file-field.gown](../tests/fail/file-field.gown) | `12:2 E201` | Finish scanning before replacing the record’s file. |
| [alias-import.gown](../tests/fail/alias-import.gown) | `5:2 E101` | Give each import a distinct name. |
| [empty-min.gown](../tests/fail/empty-min.gown) | `8:10 E104` | Capacity four reserves storage, but the shared view contains zero elements. Add an element before requesting its minimum. |
| [stable-loan.gown](../tests/fail/stable-loan.gown) | `8:2 E201` | Finish reading `view` before sorting or create a fresh view after the sort. |
| [comparator-loan.gown](../tests/fail/comparator-loan.gown) | `14:2 E201` | End the shared view before sorting its owner with `SortFunc`. |
| [search-loan.gown](../tests/fail/search-loan.gown) | Line 8, `E201` | Finish searching the view before writing to the owner. |
| [slice-alias.gown](../tests/fail/slice-alias.gown) | `8:2 E201` | Finish using the view before reversing the buffer. |
| [set-duplicate.gown](../tests/fail/set-duplicate.gown) | `3:32 E102` | Remove the repeated signed integer type. `int64` and `int` denote one type. |
| [set-mismatch.gown](../tests/fail/set-mismatch.gown) | `8:2 E102` | Select a type in the declared set. Inference chose `bool` for an integer-only parameter. |
| [compare-constraint.gown](../tests/fail/compare-constraint.gown) | `6:2 E102` | The imported `order.Compare` accepts integers. Use equality for Boolean operands. |
| [generic-forward.gown](../tests/fail/generic-forward.gown) | `6:9 E102` | `Forward[bool]` passes `bool` to `Number`, which only admits integers. Restrict `Forward` to the two integer types. |
| [generic-input-alias.gown](../tests/fail/generic-input-alias.gown) | `10:2 E201` | `Save` needs separate places for the counter and the destination. The fixed and inferred borrows both point to `n`. |
| [generic-result.gown](../tests/fail/generic-result.gown) | `4:13 E103` | The second result of `Read[int]` must be Boolean. Return a condition or use `true` for unconditional success. |
| [generic-local.gown](../tests/fail/generic-local.gown) | `4:16 E102` | `One[bool]` cannot initialize a Boolean from `1`. Use `sample` for a value of type `T` or restrict the constraint to integers. |
| [generic-alias.gown](../tests/fail/generic-alias.gown) | `9:2 E201` | Supply disjoint destinations for `Swap`. |
| [compare-func-loan.gown](../tests/fail/compare-func-loan.gown) | `9:2 E201` | The second argument still needs the view. Finish the comparison before writing to `b`. |
| [predicate-loan.gown](../tests/fail/predicate-loan.gown) | `8:2 E201` | Move the write after the final search through the view on line 9. |
| [predicate-result.gown](../tests/fail/predicate-result.gown) | `7:7 E102` | The function returns an integer. Supply a predicate returning `bool`. |
| [generic-callback.gown](../tests/fail/generic-callback.gown) | Line 7, `E102` | The signed constraint excludes `uint32`. Pass a function that accepts and returns the requested width. |
| [callback-void.gown](../tests/fail/callback-void.gown) | Line 4, `E102` | `done()` returns no value. Call it as a statement. |
| [callback-width.gown](../tests/fail/callback-width.gown) | `10:14 E102` | Match the second parameter to `uint32`. |
| [callback-eighth.gown](../tests/fail/callback-eighth.gown) | `8:6 E102` | Input 8 must be `uint32`. The note shows the forwarded declaration on line 7. |
| [callback-ninth.gown](../tests/fail/callback-ninth.gown) | `3:57 E002` | A callback accepts at most eight scalar inputs. |
| [callback-fourth.gown](../tests/fail/callback-fourth.gown) | `8:6 E102` | Match the fourth input to `uint32` when forwarding the callback. |
| [callback-forward.gown](../tests/fail/callback-forward.gown) | `6:16 E102` | Use the same parameter order in the forwarded callback and the receiving signature. |
| [callback-escape.gown](../tests/fail/callback-escape.gown) | `4:2 E207` | Invoke the parameter within its caller’s lifetime. |
| [abi-array-alias.gown](../tests/fail/abi-array-alias.gown) | Line 10, `E201` | Finish reading the borrowed element before allowing C to overwrite the array. |
| [abi-width.gown](../tests/fail/abi-width.gown) | `11:12 E102` | Assign a `uint32` value to the unsigned field. |
| [abi-field-loan.gown](../tests/fail/abi-field-loan.gown) | `13:2 E201` | Finish reading the borrowed field before passing the whole struct for an exclusive update. |
| [abi-private.gown](../tests/fail/abi-private.gown) | `8:16 E301` | Mark an eligible struct with `@repr(C)` before sharing its layout. |
| [abi-alias.gown](../tests/fail/abi-alias.gown) | `9:2 E201` | Use a separate output location in `host_copy`. |
| [writer-escape.gown](../tests/fail/writer-escape.gown) | `9:5 E207` | Write the response before returning from the handler. |
| [http-header.gown](../tests/fail/http-header.gown) | Line 5, `E201` | Finish setting the header before writing the response. |
| [next-scan.gown](../tests/fail/next-scan.gown) | Line 9, `E201` | Use the bytes before the next scan or keep an owned string with `Text()`. |
| [close-reserved.gown](../tests/fail/close-reserved.gown) | Line 12, `E206` | Borrow a field instead of granting the callee permission to replace the entire reserved record. |
| [close-loan.gown](../tests/fail/close-loan.gown) | Line 11, `E201` | End the field borrow before consuming the owner with `Finish`. |
| [close-moved.gown](../tests/fail/close-moved.gown) | Line 11, `E204` | Read the field before closing or reinitialize the entire owner. |
| [drop-direct.gown](../tests/fail/drop-direct.gown) | Line 10, `E206` | Remove the explicit call. The related location shows which declaration schedules cleanup. |
| [drop-signature.gown](../tests/fail/drop-signature.gown) | Line 3, `E206` | Return `error` or omit the result. An integer status cannot serve as a cleanup result. |
| [drop-moved.gown](../tests/fail/drop-moved.gown) | Line 11, `E204` | Read the ID from the new owner or borrow the original value. |
| [deferred-move.gown](../tests/fail/deferred-move.gown) | Line 8, `E206` | Transfer the file before reserving cleanup or let the receiver own cleanup. |
| [json-record.gown](../tests/fail/json-record.gown) | Line 8, `E201` | Finish reading the borrowed field before replacing the record. |
| [record-moved.gown](../tests/fail/record-moved.gown) | Line 6, `E204` | Read from the new owner or borrow the original record. |
| [record-borrow.gown](../tests/fail/record-borrow.gown) | Line 6, `E201` | Replace the field after the last use of its shared reference. |
| [json-output.gown](../tests/fail/json-output.gown) | Line 8, `E102` | Pass `&mut n` for the output integer. |
| [map-partial.gown](../tests/fail/map-partial.gown) | `5:14 E107` | Deleting a key guarantees a zero lookup even for a borrowed input. Use a nonzero divisor. |
| [map-join.gown](../tests/fail/map-join.gown) | `10:14 E107` | Each branch inserts one key, so subtracting one from the count gives a zero divisor. |
| [map-min-index.gown](../tests/fail/map-min-index.gown) | `7:14 E104` | Two distinct entries guarantee a length of at least two. The array permits only indices 0 and 1. |
| [map-min-length.gown](../tests/fail/map-min-length.gown) | `6:10 E105` | The map has at least one key. Adding two requires a capacity of at least three. |
| [map-end.gown](../tests/fail/map-end.gown) | `9:9 E104` | The snapshot contains as many keys as the buffer has elements. Use a smaller index or allocate one more element. |
| [map-copy-size.gown](../tests/fail/map-copy-size.gown) | `12:10 E105` | The merge copied −1 into the destination. Change the value before copying or correct the destination size. |
| [map-index.gown](../tests/fail/map-index.gown) | `11:10 E104` | The snapshot still holds index 3. A three-element buffer ends at index 2. |
| [map-divisor.gown](../tests/fail/map-divisor.gown) | `8:15 E107` | Deletion makes the lookup return zero. Check the value before dividing. |
| [map-borrow.gown](../tests/fail/map-borrow.gown) | Line 6, `E201` | Finish reading the map before deleting a key. |
| [escape.gown](../tests/fail/escape.gown) | Line 8, `E205` | Return `bytes.Clone(b.Bytes())` as an owned `[]byte`. |
| [capacity.gown](../tests/fail/capacity.gown) | Line 5, `E105` | Reserve at least three elements. |
| [view-bounds.gown](../tests/fail/view-bounds.gown) | Line 10, `E104` | Use `len(v) - 1` after checking the view is nonempty. |
| [byte.gown](../tests/fail/byte.gown) | Line 5, `E105` | Store at most 255 or use `[]int`. |
| [string-clone-loan.gown](../tests/fail/string-clone-loan.gown) | `8:2 E201` | Clone through the reference before replacing its source. |
| [string-search-loan.gown](../tests/fail/string-search-loan.gown) | Line 8, `E201` | Finish the search through the borrowed string before replacing its owner. |
| [atoi-moved.gown](../tests/fail/atoi-moved.gown) | Line 8, `E204` | Borrow the string before moving it or pass the new owner to `strconv.Atoi`. |
| [if-result-scope.gown](../tests/fail/if-result-scope.gown) | Line 8, `E101` | Use the result within the conditional or bind it before the `if`. |
| [discard-all.gown](../tests/fail/discard-all.gown) | Line 6, `E101` | Bind at least one result or use the call as a statement. |
| [divide-zero.gown](../tests/fail/divide-zero.gown) | Line 5, `E107` | The selected array element is zero. Use a nonzero divisor. |
| [remainder-zero.gown](../tests/fail/remainder-zero.gown) | Line 4, `E107` | Subtracting the width from itself produces a zero divisor. |
| [overflow.gown](../tests/fail/overflow.gown) | Line 4, `E106` | Keep the constant within signed 64-bit range. |

## Map entry lifetime

In `for k := range m` over a string-keyed map, `k` is borrowed. Writing `m[k]++` first tries to transfer that key and fails with `E205`. Writing `m["x"]++` needs no key transfer but still changes the map during iteration. The [range checks](../compiler/gownc/tests/range.rs) expect `E201` on the latter write. Accumulate updates separately and apply them after the loop.

A [write during an entry loan](../tests/fail/map-entry.gown) reports `E201` on line 7 with the lookup on line 6 and the last read on line 8. A [write through the borrowed entry](../tests/fail/map-value.gown) reports `E202`. Remove the value with `maps.Take(&mut m, key)` before mutating it. A [moved string key](../tests/fail/map-key-moved.gown) produces `E204`. Use `strings.Clone(key)` for insertion when a later read needs the original. A [known entry length](../tests/fail/map-bounds.gown) produces `E104` for index 2 into two bytes.

## Generic record errors

A [disallowed argument](../tests/fail/queue-args.gown) fails with `E102` and lists the available arguments. An [unconstrained comparison](../tests/fail/record-compare.gown) identifies the field and the concrete receiver whose buffer cannot be compared. An attempted [growth during a borrow](../tests/fail/queue-loan.gown) fails with `E201` at the call and points to the earlier borrow and its last use. [Writing through a shared receiver](../tests/fail/queue-receiver.gown) fails with `E203` and [reading a transferred buffer](../tests/fail/queue-moved.gown) fails with `E204`.

## Interface errors

A [missing method](../tests/fail/interface-missing.gown) names the requirement. A [wrong signature](../tests/fail/interface-mode.gown) shows the required and actual modes and results with `E102`. A [shared call to a mutable method](../tests/fail/interface-mut.gown) points to the original parameter with `E203`. An [escaping interface](../tests/fail/interface-result.gown) reports `E205`. A [detached call](../tests/fail/interface-detached.gown) identifies the receiver and task boundary with `E207`.

## Module resolution

Malformed directives and conflicting requirements report `E101`. Fix the root version or remove the competing mapping. The CLI identifies the original file and one-based source position for a diagnostic in a directory package, including related locations from a different file. An invalid UTF-8 source reports `E001` before parsing. A normal import failure points to the import in the caller. The [negative suite](../tests/modules.py) checks that all four commands agree.

## Test failures

`E102` on a discovered test means the signature must be `func TestName(t &mut testing.T)`. A test case cannot transfer the borrowed test state into a detached task. Keep assertions in the parent and send results back through a channel. An assertion failure reports `FAIL`, the test name and the first failed assertion location. A timeout reports the test declaration and the configured limit in milliseconds. Any of these failures yields a nonzero exit status.

## JSON decode errors

An immutable destination or a collection view cannot receive a decoded owner. Use `&mut` on the destination itself. `E201` on the data and destination means the input is still borrowed during replacement. Keep the input and output separate. A moved map or record fails with `E204`.

At runtime use `errors.As(err, &mut issue)` with `var issue json.DecodeError`. `issue.Path()` names the failing schema path. `issue.Kind()` returns 1 for a missing required field, 2 for an invalid value and 3 for malformed structure. A failed match leaves the target unchanged. A [wrapped conversion failure](../examples/convert/config/convert.gown) retains its cause across the package boundary.

## TCP handles

After `go echo(c, done)` or `c.Close()`, a second operation on `c` reports `E204` with the original transfer location. A live view that conflicts with the next read or write reports `E201`. Use a writable receiver for I/O. Transferring an owner reserved by `defer c.Close()` fails with `E206`. Move cleanup into the worker that owns the connection. Importing `net` requires std. Invalid network names and addresses return runtime errors.

## JSON reports

Use `--diagnostics json` to read a compiler failure on standard error. The [encoder](../cmd/gown/src/diagnostics.rs) emits an object on one line with UTF-8 text. A successful check emits no diagnostic. Output from a running application, test failures, command usage, file access and linker messages still use their ordinary formats.

| Field | Meaning |
|---|---|
| `severity` and `code` | The string `error` and the same stable identifier as the terminal report. |
| `message` | The primary explanation with file-relative line numbers. |
| `span` | One point with `file`, `line` and `column`. Lines and UTF-8 byte columns start at 1. A tab counts as one byte. |
| `related` | An ordered array of objects with a `span` and `message`, including loan and move origins. |
| `help` | A repair suggestion or JSON null. |

Map the column to the editor's character encoding before moving the cursor. A carriage return in a CRLF pair belongs to the line ending. The first line of each source is always 1, including files reached via a package loader.
