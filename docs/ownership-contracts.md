# Ownership rules for the first compiler expansion

These are the Phase 1 acceptance criteria. The [roadmap](roadmap.md) records which ones the compiler can execute. Examples here are independent fragments. A rejection counts only when it identifies the conflicting access, moved value or invalid lifetime.

## 1. Places and permissions

A place consists of a local root plus a path of fields or indices. A reference aliases the original path. A whole record overlaps each of its fields. Two different fields of one record are disjoint. Two distinct known array indices are also disjoint. If either index is dynamic, conservatively assume the elements can overlap. Only an exclusive borrow may write. Shared borrows can overlap other reads.

Use field numbers starting at zero to compare access paths independently of storage size. In [mixed-width structs](../examples/mixed-fields.gown), a `uint32` projection preserves its width and alignment. Padding between adjacent fields belongs to neither access path. A method receiver follows the same permission checks as its first parameter. A shared receiver cannot call a mutating method on itself.

```go
type Pair struct { X int; Y int }
func exchange(a, b &mut int) {
    t := *a
    *a = *b
    *b = t
}
```

Starting with `p := Pair{X: 1, Y: 2}`, test each fragment separately.

| Accept | Reject | Reason |
|---|---|---|
| `exchange(&mut p.X, &mut p.Y)` | `exchange(&mut p.X, &mut p.X)` | The first call swaps 1 and 2. The second aliases the same field twice. |
| `r := &p.X; p.Y++; println(*r)` | `r := &p.X; p.X++; println(*r)` | The read needs the original X until its last use. |
| `r := &p.X; println(*r); p = Pair{}` | `r := &p.X; p = Pair{}; println(*r)` | A whole-record store overwrites every field. |
| `exchange(&mut a[0], &mut a[1])` | `exchange(&mut a[i], &mut a[1])` | Distinct constant indices are provable. Dynamic equality is unresolved. |

The reduced field examples cover the access rules in `TwoFields` and `TwoMutable`. The [API runner](../tests/api.py) also checks the original packages and simultaneous assignment.

## 2. Movement and control flow

Copying an integer or an unannotated record of copyable fields preserves the source. Passing or assigning an owned buffer by value transfers ownership. Reject a use of a moved value until it is fully initialized again. String and file fields currently move only with the whole record. Borrow an individual field for temporary access. A future partial move would need to invalidate that field and reads of the whole record while preserving independent fields.

| Starting state | Accept | Reject |
|---|---|---|
| `a := []byte{1}` | `b := a; println(len(b))` | `b := a; println(len(a))` at the second read of a |
| same | `if flag { Take(a); a = []byte{} }; println(len(a))` | `if flag { Take(a) }; println(len(a))` at the join |
| same | `if flag { Take(a); return }; println(len(a))` | `for flag { Take(a) }` on the next iteration |
| same | `r := a[:]; println(len(r)); a = append(a, 2)` | `r := a[:]; a = append(a, 2); println(len(r))` at append |

Compute definite initialization by intersecting the incoming states of reachable predecessors. Compute live references backwards by taking the union of reachable successors, removing definitions and adding uses. Iterate around loop edges to a fixed point. A return does not fall through. A variable declared inside one branch or iteration cannot escape its scope. A reference binding in a loop starts a fresh lifetime on each iteration.

## 3. Lifetime and cleanup

A borrowed result must name one surviving input owner or receiver. Reject the address of a local that dies at return, a view that crosses a reallocation, or a detached task holding a request-local reference. Do not insert a clone to extend any lifetime.

```go
func finish(f File, early bool) {
    if early { Take(f); return }
    // The other path still owns f.
}
```

Instrument acquisition and release with counters. On successful acquisition the early path releases the handle in `Take` exactly once. The other path releases it once at scope exit. A failed acquisition creates no active handle and triggers zero releases. This applies to ordinary and error returns.

- Accept `defer f.Close(); read(f)` if the read ends before cleanup. Reject `defer f.Close(); Take(f)`, replacement of `f` and duplicate registration.
- A record can reserve its designated fallible method. A shared loan or a loan of one field may survive registration. An exclusive loan of the whole record could transfer a replacement into the slot and must end before registration.
- Evaluate ordinary deferred arguments at registration. Run deferred calls in reverse order after preparing the return value. End dependent borrows before releasing their owners.
- Only initialized, active, still-owned resources are eligible for automatic cleanup. A successful move transfers that obligation. An explicit close consumes it. A cleanup path must never release a resource twice.

The design cases `MoveReuse`, `ConditionalMove`, `LocalEscape`, `DropBranch`, `DeferredMove` and `WriterEscape` in [go-api.json](../tests/contracts/go-api.json) provide larger integration scenarios. The [API runner](../tests/api.py) exercises all six. `DropBranch` runs at O0 and O2. The remaining five cases fail validation at their required source locations.

## 4. File ownership inside a record

[Cleanup path tests](../tests/pass/drop-paths.gown) require `@drop` to run on both paths through a conditional transfer, with one invocation for the value that actually survives each transfer. A moved value can be replaced without invoking its former cleanup. A reinitialized binding owns the new value. The same method name on a different type has independent behavior. Reject an invalid signature, an explicit call to a result-free cleanup and any use after transfer before emitting IR.

[Fallible cleanup](../tests/pass/close-paths.gown) consumes the owner on success or failure when called directly. An early return, replacement or discarded result can also trigger cleanup. Each path must release each initialized string once. The [file probe](../tests/close-records.gown) requires the method to see both open handles, followed by both closes even when the method and the first close each fail.

The [file record probe](../tests/file-records.gown) extends `DropBranch` to two fields. With `First` open, failure to acquire `Second` must close `First` before returning the error. A successful return transfers both handles to the caller. Passing the record by value transfers both cleanup obligations to the callee, including on an early return. Replacing `First` closes the outgoing file once. Dropping the record closes `Second` before the replacement for `First`, even if closing `Second` fails.

The [scanner example](../examples/file-record.gown) borrows `job.File` while changing `job.Count`. Replacing `job.File` before the last use of the scanner fails with `E201`. Moving only `job.File` fails with `E205`. An inactive field in a zero value or a moved source produces no host close call.
