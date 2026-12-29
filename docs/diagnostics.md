# Reading and fixing diagnostics

After `make build` at the repository root, reproduce a borrow conflict with this command.

```sh
./target/debug/gown check tests/fail/alias.gown
```

```text
tests/fail/alias.gown:6:2: E201: conflicting access to 'n': 'r' borrowed it at line 5, last used at line 7
```

`6:2` marks the attempted change. In the [failing file](../tests/fail/alias.gown), `r` borrows `n` on line 5 and reads it on line 7. Move the write after that read as in the [accepted file](../tests/pass/alias-end.gown). To keep the old integer independently, use `old := n`.

## Locations and priority

The CLI reports `file:line:column: code: message`. [Span](../compiler/gownc/src/lib.rs) counts lines and UTF-8 byte columns from one. A tab occupies one byte. A three-byte character advances the column by three. The compiler reports one error per invocation.

Lexing covers the entire file before parsing. Signature collection, body lowering and ownership checks follow. The first failing stage wins, so its diagnostic may appear later in the file than another problem. `check` and `emit-llvm` should agree.

## Diagnostic codes

| Code | Stage | Example | Remedy |
|---|---|---|---|
| `E001` | Lexer | `1 / 2`, unterminated text or oversized integer | Check supported operators, escapes and literal range. |
| `E002` | Parser | Wrong executable package, reserved name, missing bracket or excessive nesting | Check the [grammar](language.md). Split complex expressions into locals. |
| `E101` | Names and signatures | Missing entry point, duplicate declaration, unknown local or call | Declare names first. Use `=` to update an existing value. |
| `E102` | Types and calls | Wrong arity, `println(p)` for a reference, nested reference or incompatible argument | Read an integer through `*p` and match the signature. |
| `E103` | Control flow | Missing or mismatched return, unreachable code or `break` outside a loop | Check the result type and all exits. |
| `E104` | Arrays | Out-of-range literal index or too many initializers | Use an index from zero through length minus one. |
| `E201` | Borrow checking | Access during an exclusive borrow or overlapping mutable arguments | End the borrow earlier or use disjoint storage. |
| `E202` | Permissions | `p := &x` followed by `*p = 2` | Borrow with `&mut x` at the original binding if writing is necessary. |
| `E203` | Permissions | Plain value or shared reference passed to a mutable parameter | Pass `&mut x` or an existing exclusive reference. |
| `E204` | Moves | A previous assignment or call consumed the buffer | Borrow for reading, or initialize the owner on all incoming paths. |
| `E205` | Lifetimes | Returning a local view or moving out of a borrow | Return an owned buffer. Borrowed results require lifetime support. |
| `E301` | C ABI | Invalid convention, reserved symbol or a borrowed C parameter | Use `"C"`, free functions and by-value `int` arguments. |
| `E302` | Target and profile | Allocation in `core`, output in `alloc` or a host profile on Cortex-M4 | Remove the dependency or choose a supported target and profile. |

[Semantic analysis](../compiler/gownc/src/sema/mod.rs) diagnoses `E202` and `E203`. Explicitly passing `&n` to `&mut int` gives `E102`. The [borrow checker](../compiler/gownc/src/borrowck/mod.rs) determines `E201` from MIR access order and overlapping places.

For a read-only `r := &a`, an attempted write or mutable call points to the original binding and suggests `r := &mut a`. Taking `&mut r` would address the reference itself. If `r` is a parameter, consider whether the function needs `r &mut int` and whether its caller can grant that permission.

## Reproducers

| Input | First diagnostic | Fix |
|---|---|---|
| [alias.gown](../tests/fail/alias.gown) | `6:2 E201` | Move the write after the last read. |
| [argument.gown](../tests/fail/argument.gown) | `9:2 E201` | Compute `other := n` first and call `update(&mut n, other)`. |
| [readonly.gown](../tests/fail/readonly.gown) | `6:2 E202` | Declare `p := &mut x`. |
| [missing-mut.gown](../tests/fail/missing-mut.gown) | `9:9 E203` | Call `change(&mut n)`. |
| [same-field.gown](../tests/fail/same-field.gown) | Line 7, `E201` | Use separate fields. |
| [loop-loan.gown](../tests/fail/loop-loan.gown) | Line 7, `E201` | Bind a fresh reference each iteration. |
| [bounds.gown](../tests/fail/bounds.gown) | Line 4, `E104` | Access element 0 or 1. |
| [moved.gown](../tests/fail/moved.gown) | Line 5, `E204` | Inspect the new owner `b`. |
| [view.gown](../tests/fail/view.gown) | Line 5, `E201` | Finish reading `first` before appending. |
