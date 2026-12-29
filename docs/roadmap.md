# Development roadmap and proof-of-concept criteria

The [language specification](language.md) describes executable features. The plan below connects [project goals](../CONTEXT.md) with evidence and acceptance criteria. Release dates and version assignments remain open.

## Seven phases

The [role definitions](../AGENTS.md) assign numbers 1 through 8 to architecture, frontend, types, memory safety, LLVM, QA, platforms and runtime. Each phase pairs the lead with three specialists when parallel work is requested. Keep independent verification separate from implementation where needed.

| Phase | Roles | Current evidence | Completion criteria |
|---|---|---|---|
| 1. Language and memory model | 1, 2, 3, 4 | [Paths, movement, joins, cleanup and examples](ownership-contracts.md) documented | Compare future implementations with both accepted and rejected examples. |
| 2. Basic compiler | 1, 2, 3, 5 | [Structs and methods](../examples/fields.gown), [arrays and loops](../examples/arrays.gown), [zero values and branches](../tests/pass/branches.gown) run at O0 and O2 | Complete for integer fields and fixed integer arrays. |
| 3. Ownership and borrowing | 1, 3, 4, 6 | [Move and view checks](../compiler/gownc/tests/buffers.rs), field loans, last uses across control flow and [release counts](../tests/memory.py) | Reject moved uses, invalidated views and escaping locals. Verify cleanup per exit. Buffer cases pass. Borrowed results and general resource cleanup remain open. |
| 4. LLVM and platforms | 1, 5, 7, 8 | Host IR and separate [Clang experiments](platform-abi.md) | Pass target data to typing and IR. Call C from Gown and Gown from C. |
| 5. Standard packages | 1, 3, 4, 8 | [API design](go-api.md), expectations and owned dynamic buffers | Resolve packages, support basic generics, dynamic arrays and explicit allocators, and validate profile dependencies. |
| 6. Performance and robustness | 1, 4, 5, 6 | Language, CLI and memory regression tests | Reproduce fuzzing and memory checks. Verify correctness and retain comparative raw measurements. |
| 7. Embedded and external integration | 1, 5, 6, 7 | Cortex-M4 object generated from handwritten IR | Generate code from Gown without an OS or heap. Inspect dependencies, link and verify on hardware separately. |

[Field borrowing tests](../compiler/gownc/tests/aggregates.rs) distinguish separate fields, repeated access to one field and whole-struct access. Run the original `TwoFields` and `TwoMutable` cases after adding packages and simultaneous assignment. Reduced examples count separately.

## Next implementation unit

Extend the [ownership contracts](ownership-contracts.md) from buffer moves, branch joins, view liveness and release counts to other resources. The next platform milestone is a minimal two-way C interface using Gown-generated IR. Compare generated code with the existing handwritten probes.

## API case priorities

The [JSON suite](../tests/contracts/go-api.json) uses P0 through P2 independently of the seven phases. Each case is a separate package. The full suite remains `design_only`.

| Stage | Expected acceptance | Expected rejection |
|---|---|---|
| P0. Language and ownership | `Snapshot`, `SortedIDs`, `ViewLastUse`, `TwoFields`, `NoAlloc`, `DeclaringStruct`, `MapValue` | `ViewAfterReset`, `MoveReuse`, `AppendWhileBorrowed`, `LocalEscape`, `TwoMutable`, `HeapInCore`, `ConditionalMove` |
| P1. Files, streams and JSON | `LoadUser`, `FirstLine`, `DropBranch`, `ReadOnlyStillOwned`, `ReadPartial` | `ImmutableOutput`, `DeferredMove`, `NextScan` |
| P2. HTTP, SQL and detached tasks | `Register`, `UserName` | `WriterEscape` |

## Proof-of-concept criteria

- **Safety.** Pair valid and invalid programs for borrowing and moves. Measure leaks and duplicate releases on success, failure and early return after introducing owned structures.
- **Execution.** Produce native programs without GC. Specify the conditions safe callers must satisfy around raw pointers and external calls.
- **Portability.** Demonstrate bidirectional C calls and OS-free, heap-free MCU code generation from Gown. Distinguish compilation from execution on an actual board.
- **Performance.** The proposed initial target is a runtime difference within 10% of each of C, C++ and Rust on equivalent algorithms. Follow the [measurement procedure](testing.md). Comparative results are pending.

General multithreading, async executors, direct SIMD control, stable C++ interoperability and GPU kernels are later goals. Operating systems, real-time control, game and inference engines and servers each need separate workload validation.
