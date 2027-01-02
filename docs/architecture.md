# Compiler architecture and MIR

The [CLI](../cmd/gown/src/main.rs) handles files and processes. The [gownc library](../compiler/gownc/src/lib.rs) checks a source string or returns a string of LLVM IR. The compiler itself is written in Rust. It lowers Gown directly to MIR and LLVM IR without generating intermediate Rust source.

The [current release](roadmap.md#current-release) targets Windows, Linux and macOS. The CLI builds for its own host and uses a native Clang linker. [Desktop tests](testing.md#desktop-acceptance) exercise the same pipeline on all three systems. Thumb code generation remains an optional experiment.

Follow the [Go reuse guide](go-reuse.md) and [work list](go-implementation-plan.md). Adapt tagged algorithms, syntax, tests and runtime behavior to this Rust and LLVM pipeline. Translate data structures at the AST, checked MIR and LLVM boundaries as needed. Gown controls the memory model, diagnostics and native layout. Compile-time safety failures must stop every output path before code generation.

The [task backend](../compiler/gownc/src/llvm/tasks.rs) classifies potential blocking calls after validation. A pooled launch passes the checked entry and packet to a [host scheduler](scheduler.md). Both scheduling choices share the same validation and result cleanup.

See the [source registry and standard library](standard-library.md) for import resolution and the [command contract](cli.md) for the driver.

## Compilation pipeline

```mermaid
flowchart TD
    CLI["gown CLI · UTF-8 input"] --> Lex["frontend / lexer"]
    Lex --> Parse["frontend / AST"]
    Parse --> Sema["sema / signatures and bodies"]
    Sema --> MIR["mir / typed instructions and source locations"]
    MIR --> Borrow["borrowck / per-function checks"]
    Borrow --> Check["check succeeds"]
    Borrow --> LLVM["llvm / textual IR"]
    LLVM --> Emit["emit-llvm output"]
    LLVM --> Clang["Clang -O2 and host linker"]
    Clang --> Build["build / new executable"]
    Clang --> Run["run / temporary execution"]
```

The public functions `check(&str)` and `emit_llvm(&str)` use host defaults. Their configurable counterparts `check_with` and `emit_llvm_with` pass the same `Options` to `checked`. This private function lowers every body and validates ownership before returning. The first error produces a single `Diagnostic` before IR generation begins.

| Stage | Transformation | Information to preserve |
|---|---|---|
| [Lexer](../compiler/gownc/src/frontend/lexer.rs) | `&str` to `Vec<Token>` | UTF-8 byte positions, semicolon insertion, integer range and string contents |
| [Parser](../compiler/gownc/src/frontend/mod.rs) | Tokens to `frontend::Module` | Argument order, paths, dereferences, explicit `&mut` and grouping |
| [Semantic analysis](../compiler/gownc/src/sema/mod.rs) | AST to `Vec<mir::Function>` | All signatures before bodies, local names, result types, permissions and exits |
| [Ownership](../compiler/gownc/src/borrowck/mod.rs) | `&mir::Function` to success or error | Access order, last uses, moves and overlapping call arguments |
| [LLVM](../compiler/gownc/src/llvm/mod.rs) | Checked functions to `String` | Addresses, widths, calling conventions, returns and literal bytes |
| [CLI](../cmd/gown/src/main.rs) | IR to output or execution | Compiler failures, temporary file cleanup and existing output protection |

The parser represents `++` and `--` as updates. Semantic analysis lowers them to a read, arithmetic and a store. It turns `println` into output instructions and determines automatic borrowing in `Builder::call` from the callee's signature.

## Packages and profiles

The [map hash package](../src/hash/maphash/maphash.gown) also has two compiler-provided private functions. The resolver grants access only while lowering the bundled package. The host supplies fresh seed words. A check of the initial word protects dynamic seed use. The compiler checks known seed values at the call site and reports E105 there. The first field of a Seed is the initial word. Keep its position synchronized with argument lowering. The implementation requires the desktop std profile.

A Gown package registered with source in the [standard library catalog](../compiler/gownc/src/stdlib.rs), such as [mime/multipart](../src/mime/multipart/multipart.gown) or [text/template](../src/text/template/funcs.gown), enters the [dependency graph](../compiler/gownc/src/sema/sources.rs) once. Use the full import path for the graph identity. Paths such as `html/template` and `text/template` share a package declaration. Their private link symbols include the parent path to keep the two implementations separate. An application can import both using distinct aliases. Error messages refer to the alias used in source. Local providers retain their original source indices and diagnostics. Compute the shared record layout before checking methods. Private fields, type identity and moves use the existing import checks.

[The catalog](../compiler/gownc/src/stdlib.rs), [compiler-assisted packages](../compiler/gownc/src/sema/packages.rs) and [HTTP helpers](../compiler/gownc/src/sema/http.rs) share a source descriptor. It records the original path and byte length of each fragment in declaration order. Join adjacent files with one extra newline. Only the catalog adds a final separator. Keep the source order and profile selection used by the parser, including the alloc-specific flag source.

The source macro resolves files relative to its invocation. The catalog and the compiler-assisted loaders in the `sema` directory have different relative prefixes. Preserve both paths when moving the call sites. A direct rustc build of the [fuzz driver](../tests/fuzz/run.py) has no Cargo manifest environment variable.

A parser, type or loan error inside bundled Gown code carries `Diagnostic.standard`. Call `StandardSource::location` for each span to recover its path, original text and file-local position. Retain the innermost origin when a library imports a dependency. The compiler keeps a pointer from each compiler-assisted MIR function to the joined source until borrow checking. Clearing a function's debug location leaves this pointer intact. Failed import permissions and invalid calls in the importing code keep the importer's position.

A `PackageDiagnostic` with no loader index belongs to the entry package when `diagnostic.standard` is absent. The [driver](../cmd/gown/src/main.rs) resolves bundled diagnostics before considering entry and loader indices. The [two output formats](cli.md#output-and-status) share the same position mapping. The Rust diagnostic API stores optional help as `Option<Box<str>>` to keep the error representation compact. Call `help.as_deref()` to read it as an optional string slice.

The library entry points `check_with_packages` and `emit_llvm_with_packages` accept a slice of `Package` values with import paths and source strings. The [resolver](../compiler/gownc/src/sema/sources.rs) walks the reachable dependency graph using an explicit stack. It rejects cycles and conflicting mappings. It compiles each dependency before its importers, checks all bodies including private functions, then qualifies local calls and callback references. A shared dependency contributes one set of definitions. For a qualified callback argument, the checker resolves the import alias and looks up the exported function. Diagnostics preserve the qualifier written by the caller. The emitted function pointer uses the same internal name as a direct call. The entry file and its dependencies use the same target and profile. A `PackageDiagnostic` carries an optional index into the supplied sources so the CLI renders both primary and related locations against the correct file.

The `check_with_loader` and `emit_llvm_with_loader` entry points accept an optional `PackageLoader`. The graph traversal consults the provider once per reachable, valid, unmapped path. Bundled names never reach it. Each successful load receives the next index after the explicit mappings. A missing source points to the import in the caller. A syntax, type or ownership error points to the loaded source. The CLI retains the original UTF-8 text for each diagnostic. It performs the file lookup for `--package-root`. The compiler library has no filesystem dependency.

The [project loader](../cmd/gown/src/project.rs) supplies ordered file sets through `PackageLoader::load_files`. The default implementation wraps existing one-file providers. `check_files` and `emit_llvm_files` share parsing, type checking and ownership validation. Each source retains its own EOF token and contributes `source_lines` logical lines. The CLI maps primary and related positions back to the original files. The parser collects generic domains before checking methods across files. The [graph walk](../compiler/gownc/src/sema/sources.rs) inserts calls to package initializers at the start of the entry function in dependency order.

Version selection is a CLI concern. The import graph identifies each package by its full unversioned path. `--package-version` changes the final filename selected by the directory loader for that path. Every importer uses the same package ID. The CLI rejects conflicting options and calls `is_local_package_path` to apply the same path and bundled-name checks as the source resolver.

Explicit mappings supply a single file. A directory provider can supply multiple files for a reachable package. Each exported generic carries its normalized scalar set, checked signatures and inference information. A direct scalar input records its mode and the preceding parameter types and modes. Otherwise the importer receives the positions of the callbacks that determine the type. The importer binds the set to the local import location for diagnostics. The defining package retains its own source locations for errors inside the body. Foreign declarations belong to the entry module.

A dependency-first traversal assigns a unique record ID to each declaration and constructs one shared table of integer field widths. This keeps the same layout for literals, parameters, results, methods, generated JSON adapters and cleanup wrappers. An alias only changes how the caller names a type. Field lookup and method dispatch enforce visibility by comparing the receiver ID with the first declaration in the current package. A returned value can use public methods even if its type comes from a transitive dependency. The importing package must name the defining package to spell the type name.

Compiler-assisted imports have two sets of functions. The compiler qualifies declarations in the current package and links previously qualified dependencies under their original names. The linker keeps one body per canonical name across ordinary imports and deferred HTTP helpers. This lets the native buffer operations reach `bytes.bufferText` through a JSON import alone. Log rendering also targets the shared fmt functions. The enclosing program gains no implicit source import. [Link tests](../compiler/gownc/tests/json_indent.rs) check both import orders and visibility.

[Package resolution](../compiler/gownc/src/sema/packages.rs) checks bundled sources in a separate scope. Public signatures supply permissions and result types for qualified calls. The compiler qualifies calls and function pointers in a bundled package through the same symbol table. For example, the default `slices` comparator resolves to the package’s private function even if the entry program has an identically named function. The import table maps each local name to its bundled package before resolving symbols, constants, types or constraints. An alias preserves the original signature and emitted symbols. Bundled generic packages publish their checked constraints and instance signatures under the canonical package name. The import location supplies the related diagnostic in the caller. Both direct calls and callback arguments use the same instance table. The compiler expands a named constraint or an explicit scalar type set once per member. It normalizes `int64` to `int` before checking for duplicates. Within each copy it substitutes the parameter in arguments, results and typed local declarations throughout the block tree. The ordinary initializer and borrow checks then use the concrete types at the original source locations. It retains the constraint location for call errors and identifies the concrete instance when a body fails to type check. The parser recognizes a named type argument in a call when it matches the enclosing function’s type parameter. A function literal introduces a separate scope. Before package lookup the checker replaces that argument with the calling instance’s scalar type. Local and imported calls then use the same constraint checks. Type inference checks earlier fixed inputs with their declared types and modes before evaluating the first input that depends on the type parameter. It passes these operands to the selected instance unchanged. Borrow checking sees all arguments together. Multiple assignment of integers and Booleans evaluates destinations and values before committing stores.

A two-selector call such as `bin.BigEndian.Uint32(data)` retains the import name and member separately in the AST. Semantic analysis checks the package binding and the declared method before lowering a direct call to the [bundled Gown implementation](../src/encoding/binary/binary.gown). The method signature supplies the shared input for a read, an exclusive destination for an overwrite or an owned buffer for an append. The bounds pass models a word append with the same two, four or eight growth steps as the bundled implementation and preserves the known prefix. No order object or dynamic dispatch appears in MIR. The bounds pass checks the input at the argument before lowering to LLVM.

The [map signatures](../compiler/gownc/src/sema/maps.rs) assign a shared map parameter and owned result to `Clone`, two shared parameters to `Equal` and an exclusive destination and shared source to `Copy`. `EqualFunc` adds a synchronous predicate to the two shared inputs. The backend includes the [package helpers](../compiler/gownc/src/llvm/maps.ll) only when a function calls them. They use the key IDs from the [map runtime](../compiler/gownc/src/llvm/map.ll). Both string and map copies use the same intrinsic declaration in the buffer runtime.

The selected target restricts runtime profiles before lowering. The backend emits the Thumb data layout for Cortex-M4, preserves C import and export names and gives internal functions a Gown prefix. Buffer IR is included only when needed. An external allocator uses the [runtime hook ABI](runtime.md).

The [integer operations](../compiler/gownc/src/llvm/mod.rs) guard a dynamic divisor before division or remainder. The signed pair of minimum `int` and -1 needs a representable result at runtime. LLVM receives 1 as the divisor for this pair, yielding the minimum integer and a zero remainder. This avoids evaluating either undefined signed operation. The constant evaluator rejects the overflowing quotient. Facts inferred at control-flow joins support `E107` after convergence.

The [constant evaluator](../compiler/gownc/src/sema/constants.rs) runs before function signatures are checked. An explicit worklist evaluates dependencies and caches completed values. Revisiting a declaration still in progress reports the reference closing the cycle. Signed arithmetic shares overflow checking with expression folding. Array types and literals use the same evaluator for dimensions. Constants become scalar operands without an allocated slot. Group entries share the initializer expression. The evaluator saves the caller's `iota` value while resolving a forward reference and restores it before evaluating the next operand. Each discarded entry is evaluated and checked.

A sole call in a multiple-result return passes its checked MIR temporaries directly to `Return`. The type checker compares the count and each type in order. It emits normal scope cleanup between evaluating the call and returning the temporaries. No local binding owns those outputs.

A blank in a multiple-result declaration introduces no local slot. After evaluating a call once, the checker binds the named results and emits `Discard` in reverse result order for any remaining owners. A map lookup uses one `MapLookup` even if the caller ignores one result.

An `if` initializer evaluates its entire right side before hiding any outer binding. Map lookups and multiple-result calls use the same declaration checks. Both arms share the initializer's locals. Cleanup runs on the branch exit or at the common join before outer names become visible again.

Named result bindings become zero-initialized locals after the input slots. Their names remain private to the body. Each generic instance substitutes every occurrence of the type parameter before creating result slots. The full ordered list of result types travels with the function across a package boundary. A bare return verifies the identity of every visible result binding and lowers reads in signature order. Ordinary return checking handles type checks, transfers, close reservations and cleanup. Callers see the same result types and calling convention as for unnamed results.

All commands validate the same typed MIR. [Returned views](../compiler/gownc/src/sema/views.rs) require one surviving borrowed input. [Bounds analysis](../compiler/gownc/src/borrowck/limits.rs) runs after ownership checks. For any source error the compiler returns a diagnostic before generating IR. The CLI displays the primary span, relevant earlier or later uses and available repair advice.

### Embedded package files

[Directive parsing](../compiler/gownc/src/frontend/embed.rs) compiles [patterns](../compiler/gownc/src/embed.rs) without reading files. Only the [package loader](../cmd/gown/src/project.rs) resolves actual files. The library API requires a provider and never falls back to a process working directory. The [dependency walk](../compiler/gownc/src/sema/sources.rs) loads bindings for reachable modules before lowering. A missing file fails even when its variable is unused.

The driver expands patterns in the [declaring package](../cmd/gown/src/project/embedded.rs). It walks components and directories iteratively. A literal component needs no directory listing. Providers implement `PackageLoader::match_assets` for directories and wildcards. The default handles literal files. Before requesting bytes, the compiler checks every returned path against its pattern, combines matches in lexical order, removes duplicates and checks the binding cardinality. A failed selection cannot emit partial IR.

Each binding has a shared slot and one `Embedded` instruction pointing to immutable data. The checker knows the fixed byte length for string and byte declarations. LLVM emits one private descriptor per binding across functions. [embed.FS](../src/embed/embed.gown) uses two sorted, parallel arrays of buffer descriptors. The first holds path text and the second holds bytes. The record's nested fields refer to these arrays. The caller receives owned bytes from ReadFile.

### Borrowed directory visitors

[WalkDirFunc](../compiler/gownc/src/sema/services.rs) binds the resolved identity and layout of the bundled DirEntry. A local package with the same short name cannot supply it. A named declaration, a noncapturing literal or a forwarded parameter must match two shared inputs and one error value, with one error result. The type is available only for synchronous Gown callback parameters.

The [invocation](../compiler/gownc/src/mir/mod.rs) carries the same typed arguments as a direct call. The borrow checker includes both reads in liveness and conflict detection. The [method adapter](../compiler/gownc/src/sema/methods.rs) can specialize the checked bundled walker for a borrowed receiver. It reuses the specialization in recursive calls and preserves the original library source on the copied body. LLVM passes pointers to the two borrowed descriptors and the error by value. C signatures reject this callback.

## MIR representation

Each [MIR function](../compiler/gownc/src/mir/mod.rs) carries its name, result type, parameter count, `locals` and `code`. The first `params` locals are parameters. Every instruction has a source location `at` and an action `op`. `Function::successors` identifies the next instructions across branches, loops and returns.

- A `Slot` indexes the local table. `Ty` records the value type, nominal struct identity, array length or buffer element type. `Mode` selects value, shared or exclusive access. An empty result list denotes a void function.
- A `Place` identifies a slot with an optional field number or index. A field holds an integer, string or buffer descriptor, file handle or an inline child record. `RecordFields` records each integer field's width in source order. MIR borrows and LLVM projections use the same nominal field index. `RecordLayout` groups the integer fields of an owner before its descriptors, files and inline children. A nonempty `@repr(C)` record with only integer fields has a public layout. LLVM uses an unpacked struct and the target data layout for member offsets, alignment and stride. The signature checker admits these records by reference and preserves their nominal type. Fixed integer array borrows carry a static length and width in MIR and a single pointer in LLVM. Whole-array loads and stores use the element alignment, including four-byte alignment for `[N]uint32`.
- A `Temp` names one computed result. An `Operand` is `nil`, an integer literal or a previously defined temporary. Each integer uses its declared width in LLVM. The literal in MIR stores its bit pattern in `i64`, including the upper half of `uint64`. Booleans use `i64` internally. Fixed arrays preserve their element width. Buffers contain a pointer, length and capacity.
- Both `Slot` and `Temp` are Rust `usize` aliases. Check their definitions and uses carefully because Rust cannot distinguish the two index spaces.

| Action | Meaning | Consumer responsibility |
|---|---|---|
| `Load(t, p)`, `Store(p, x)` | Read or write through a place | Resolve references and preserve permissions |
| `Bind(dst, src, result)` | Borrow a source place with an optional buffer descriptor or header pointer | Trace the borrow to the source owner and preserve the result bounds |
| `Compute(t, op, a, b, ty)`, `Convert`, `ShiftCount` | Arithmetic, conversion or comparison | Preserve width and signedness. Normalize Boolean results and guard shifts before LLVM operations. |
| `Invoke(dst, slot, args)` | Call an immutable function pointer directly from its parameter slot | Evaluate up to eight scalar arguments, a borrowed string or the three typed WalkDirFunc arguments in order. Keep temporary text alive through the call. Omit the destination for a call with no result. |
| `Detached(name, args)` | Preserve arguments of a launch that cannot transfer safely | Trace each borrow to its source. Reject escaping borrows with `E207` before reporting other unsupported launches with `E303`. |
| `Launch(name, values)` | Transfer evaluated arguments to a named worker in `std` | Qualify local package targets and generate a typed entry point per worker. Release unused results on return. |
| `Call(dst, name, args)` | Invoke a function and bind each result to a typed temporary | Distinguish computed values from call-only `Borrow(place, write)` arguments |
| `Zero`, `Bounds` | Initialize storage or check a dynamic fixed-array index | Unsigned comparison rejects negative indices too |
| `Label`, `Jump`, `Branch` | Mark blocks and control transfers | Route `continue` through the update and `break` to the nearest loop or switch exit |
| `RangeLoad` | Copy one element under a generated index check | Preserve the shared loan, use the ordinary checked address and allow zero trips |
| `Slice` | Build a borrowed buffer descriptor from two endpoints | Check order and initialized length before adjusting the base pointer |
| `Make`, `Append`, `Length` | Create, grow or inspect a buffer | Keep allocation sizes, byte ranges and dynamic bounds checked |
| `Reader`, `Scanner` | Bind a checked Read method or a dependent scanner | Track exclusive loans back to their original places |
| `ReserveClose` | Require an available owner at registration | Check subsequent transfers and emit cleanup on return |
| `Move`, `Release`, `Discard` | Transfer or discharge ownership | Clear the moved slot and release only live storage |
| `MapLookup`, `MapSet` | Copy a value with optional presence flag, write a value or delete a key | Track read or write access to the entire map and keep references to entries internal |
| `Print`, `Text`, `PrintString`, `PrintError` | Print an integer, literal, borrowed string or error | Keep user text separate from format strings |
| `Return`, `ReturnView` | Exit with a list of values or a checked shared descriptor | Synthesize a final return where a void function falls through |

The [signature pass](../compiler/gownc/src/sema/resources.rs) resolves `@drop` by nominal receiver type and method name. MIR marks the cleanup function and the owning record layout. LLVM adds a private active bit only to those records. `Zero` sets it even if all source fields are zero. `Move` transfers it and clears the entire source. `Release` clears the slot before invoking cleanup on the previous value. `Discard` uses the same guard on a temporary. The guarded method borrows the old value while its fields are intact. An integer-only owner needs no allocator.

File and record reservations share a reverse-order list of owner slots. Each `ReserveClose` must occur in the outer block, so it dominates subsequent accesses. The loan checker rejects a live exclusive reference to a whole record at registration and checks later accesses against the same slot. Borrowing a field preserves the owner's identity.

A direct call to a fallible `@drop` method lowers to a shared `Call`, a checked `Move` of the owner and `ReleaseFields`. The final action uses the same file and string release order as automatic cleanup. The move clears the active bit, so a later scope exit skips the method. LLVM uses the declared return type in the automatic wrapper and discards any returned error.

[Bound methods](../compiler/gownc/src/sema/methods.rs) reuse `Bind` for a borrowed receiver and `Store` for a value receiver. An invocation with a bound receiver selects a local body, a bundled walker or the os.Expand implementation by its callee and bound method identities. The compiler replaces the affected callback parameters with receiver borrows and rewrites their `Invoke` operations as method calls before borrow checking. A work list propagates substitutions through forwarding calls. Each body is checked with the original receiver permissions. External callback pointers retain their existing ABI.

A [text mapper](language.md#expanding-text-with-a-callback) has a single shared string input and a single owned string result. It uses the same text argument checks as a direct call. MIR keeps a temporary owner until the invocation finishes. The result is a separate string descriptor. A bound method specialization of a compiler-assisted package uses the caller's graph for receiver layouts. Otherwise the library's private field table could be empty when the receiver needs a record definition.

Scalar callbacks use `Scalar` for each input and the optional result. Integer values retain their width. A predicate produces `Ty::Bool` in MIR. [Boolean lowering](../compiler/gownc/src/llvm/bool_abi.rs) keeps local values and multiple-result members in `i64`. C Boolean inputs and results cross the boundary as `i1`. When a function address is used as a callback, its direct and indirect callers share the same `i1` convention for Boolean arguments and results. The callee extends each incoming flag to the local representation. This lets a Gown helper invoke an imported C predicate. The map comparator follows the same rule. Each caller extends the result before evaluating Gown expressions.

A generic callback signature retains the position of each input until [specialization](../compiler/gownc/src/sema/packages.rs). Each allowed instance must resolve to scalar inputs and at most one scalar result. During call inference the builder evaluates scalar operands in order and records the positions of callbacks that depend on the inferred type. After selecting the signature it merges these code pointers with the evaluated operands in a single pass. This step cannot execute user code.

When a type parameter appears in callback signatures and no direct input, the [specializer](../compiler/gownc/src/sema/packages.rs) records the dependent callback positions. [Inference](../compiler/gownc/src/sema/services.rs) checks each position against the remaining permitted instances. Only a unique match reaches ordinary argument lowering. Matching emits no MIR, so the builder still evaluates fixed inputs and computes addresses once in source order. A direct scalar input or borrow retains priority over callbacks.

[Generic inputs](../compiler/gownc/src/sema/packages.rs) can include fixed callback parameters. During inference, the builder resolves any callback preceding the first scalar parameter of type `T` with the same signature check as a later callback. The argument list retains the original order, including addresses for shared or exclusive parameters.

An explicit callback argument such as `cmp.Less[int]` carries the type position into signature checking. A bare `f[T]` inside a generic body can also spell an indexed read. The builder interprets it as a forwarded type only for a generic function in callback position. [Instance selection](../compiler/gownc/src/sema/services.rs) restricts the candidates before comparing signatures and retains the caller's package alias in errors.

Callback errors use the same comparison for named functions, literals and forwarded parameters. After arity, the checker compares each input mode and type in order, then the full result list. Declaration sites are local to one source. Mapped signatures acquire the import location in the calling file. A generic mismatch reports the first difference for each eligible instance, using the spelling from the call.

A noncapturing function literal becomes a private function with an independent local scope. [Callback checking](../compiler/gownc/src/sema/services.rs) compares the parameter modes, types and result list before emitting a code pointer. For a scalar generic it compares the expected signature with the instances already checked against the constraint. Each instance uses its specialized type in at least one parameter, possibly inside a callback signature. A chained header call binds an anonymous exclusive loan. A chained SQL scan instead consumes a temporary row. Both follow the ordinary method signature rules. A string returned directly into a shared argument stays alive through the call and is released immediately afterward.

A function with two or more results uses an LLVM aggregate in declared order. The backend inserts each returned value and extracts each component at the call site. Owned components follow the same move and release rules as single results. A discard releases them in reverse order. C imports and exports cannot expose this aggregate representation.

Scalar JSON decoding uses the declared destination type to select a signed or unsigned signature. The compiler inspects field and array types without evaluating indices. Ordinary argument lowering checks permission and evaluates each index once. Both scanners remain private to the bundled package.

For a record destination, the [JSON adapter](../compiler/gownc/src/sema/json.rs) selects a signature using the nominal type. It generates a private Gown function for each used record type, checks it against the bundled scanner helpers and passes its MIR through the same validation as user functions. Generated locals live in a separate scope. A successful parse transfers the temporary record to the exclusive destination.

`OwnedText` creates a string owner. A shared string literal argument uses a read-only static descriptor. The host-only `os.ReadFile` helper returns an owned buffer and an error status. See [runtime contracts](runtime.md).

The [value analysis](../compiler/gownc/src/borrowck/limits.rs) represents fixed arrays and records with an optional default integer and a sparse table of overrides. Zero initialization has constant storage cost. Snapshots share the table until a write. A store or mutable argument updates just the affected field or known element. A join retains a value only where both incoming states agree. The analysis follows references to storage and distinguishes them from the lifetime dependency of a scanner on its reader.

A known byte store can update a literal snapshot at the current view's offset. The compiler shares the backing bytes until the store, then detaches the affected copy in each enclosing view. Existing clones and earlier computed offsets stay independent. This compile-time representation adds no copies to the generated program.

For a byte allocation the checker records `Contents::Zeroes` independently of its length and capacity. This represents any number of zero bytes without reserving storage for the requested size. A dynamic slice of that buffer retains the fill. After an indexed store, `Contents::Words` records the integer value of the byte or an unknown override at the addressed position. This uses the same sparse table as integer slices. Bounds and byte range validation precede the store. The generated code still allocates through the selected allocator and checks the actual index before reading.

[Sequence analysis](../compiler/gownc/src/borrowck/limits/sequences.rs) represents a count or last position tied to the input length as a saved end with a signed offset. Two zero fills of the same proven length compare equal, including independently allocated buffers using one unchanged size. For arbitrary contents the proof also needs the same backing storage and start position.

[Zero-filled searches](../compiler/gownc/src/borrowck/search.rs) compare lengths or scan the literal operand for runs of zero bytes. A pattern containing any nonzero byte cannot occur in an all-zero input. The compiler never expands a zero fill to search it. For a zero-filled input of length `n`, a nonempty pattern of `m` zero bytes occurs `n / m` times without overlap. An empty pattern occurs `n + 1` times.

[Known sequence searches](../compiler/gownc/src/borrowck/search.rs) operate on the exact half-open ranges of both inputs. A Knuth–Morris–Pratt scan computes the first or last byte offset in linear time. Retaining the longest proper prefix that ends at a match preserves overlapping candidates. Counting instead resumes with an empty prefix after each match. For an empty pattern the checker counts Unicode boundaries, skipping one invalid byte per decoding error. Comparisons use unsigned lexicographic order. The resulting integer feeds the ordinary bounds and arithmetic checks. Runtime calls still use the Gown library.

The bundled `IndexByte` and `LastIndexByte` calls emit `CheckByte` for the second argument after normal type checking. This instruction carries the argument position. An unsigned comparison against 256 guards both negative and excessive dynamic values. Input lifetimes follow the declared signature.

A nonempty `[]byte` literal containing only decimal values from 0 through 255 lowers to `ByteLiteral`. LLVM copies exactly that many bytes from a private constant into fresh writable storage. Mixed expressions use the ordinary ordered, checked stores. [Bounds analysis](../compiler/gownc/src/borrowck/limits.rs) tracks immutable snapshots through moves, clones and known offsets. A mutable access discards the snapshot along its chain of enclosing views. Byte intervals can start inside an encoded character. Only text needs the UTF-8 boundary check.

The [string slice helper](../compiler/gownc/src/llvm/text_slice.ll) validates the byte interval before reading either endpoint. A continuation byte cannot start or end a slice. Known text facts retain the literal's bytes and the start of the current window through moves, clones and constant subranges. At a join, the checker can lose the text fact while retaining a common length.

Borrowed strings use the same three-word descriptor as buffers. `ViewKind` distinguishes a text result from a byte or integer buffer. A literal that supplies a borrowed result has a static descriptor and a local identity for loan and byte-length analysis. Returning a view of an owned temporary would dangle at the end of the call. The [view checks](../compiler/gownc/src/sema/views.rs) require a surviving input and preserve it through nested calls.

Borrowed buffer results use `%buf` by value in the internal calling convention. The descriptor carries the data pointer, length and capacity. At each binding the caller stores the descriptor in an entry-block slot. A binding inside a loop reuses that slot. Returning another view copies its descriptor again, keeping the data in the original allocation. The borrow checker follows the original source through every forwarding call.

Each value argument carries its source position in MIR. The checker records the endpoints of a returned interval when all exits use the same unchanged scalar arguments, literal indices or an omitted upper bound on the shared input. Assignment or an exclusive borrow prevents substitution. When a wrapper forwards the whole buffer, the summary maps the actual operands back to the wrapper's parameters. This preserves argument order through aliasing and local package imports. A call uses those operands and positions to check the interval and derive its length and remaining capacity. A missing high endpoint denotes the input length. Unresolved expressions retain runtime checks. LLVM ignores the extra source positions.

The [interval analysis](../compiler/gownc/src/borrowck/interval.rs) follows integer parameters and single assignments through local names. It counts zero initialization and possible writes through references. When a returned upper bound adds the lower bound and a signed size, the checker records the size separately. This works in either operand order. A successful interval must have a nonnegative size no greater than the remaining length. Comparing against the remaining length avoids overflow in the checker. Unsigned addition can wrap before widening, so its result keeps the ordinary runtime guard.

A writable subrange uses the same `Slice` instruction as a shared subrange. `Bind` creates an exclusive loan. An inline slice receives an anonymous local so a second argument can conflict with the first. A projected element store changes neither the length nor the capacity. Whole-owner calls retain their existing invalidation rules.

The [select builder](../compiler/gownc/src/sema/select.rs) evaluates cases in order. It reserves a named owner with a shared loan until the last operand has been evaluated. `Select` chooses a communication. Each winning edge moves its reserved owner, drops unused temporary sends and reads any received value with `Selected`. Receive assignment targets run inside that edge. The ordinary move checker sees distinct paths at the join. `break` and `continue` use the same scope cleanup as loops and switches.

The [switch builder](../compiler/gownc/src/sema/selection.rs) captures the tag operand once. A chain of equality tests branches directly to the first matching body. The last miss jumps to the default or the common exit. Each body has its own lexical scope. A control stack stores the first local to release and the break target. Only loops also have a continue target. If a default exists and every clause transfers control elsewhere, no join is needed.

[Range analysis](../compiler/gownc/src/borrowck/limits.rs) can retain a uniform element across the loop header even when the cursor changes. Fixed arrays check the default and sparse assignments. Byte views inspect their own interval. Zero initialization requires no per-element scan. The guarded load yields no constant for a known empty range.

The [range builder](../compiler/gownc/src/sema/range.rs) evaluates the view once, then checks a private cursor against the length at every loop header. For a fixed integer array, `Length` yields the declared element count and `RangeLoad` preserves the signed or unsigned width. The length read keeps the shared borrow live through a back edge even if the body requests only indices. Only a successful test reaches `RangeLoad`. The implicit load can never execute for an empty buffer. Explicit user indices in the body still go through all static checks. The post block increments the cursor independently of either visible binding.

The frontend represents a chain of `&&` or `||` operands as a flat list. Each chain lowers to branches with a common exit and a private Boolean local. Only a path that reaches the final operand can overwrite the early result. The constant evaluator checks every operand. In MIR an operand from an earlier argument or assignment destination can remain live across the branches. Bounds analysis carries temporary facts to their last use and intersects them at each join, including the effects of mutations in a conditional call.

The analysis records which buffer a saved length or capacity came from even when its numeric value is unknown. Full views share their owner's bounds. A [subrange](../compiler/gownc/src/sema/views.rs) has its own length and remaining capacity. The checker follows the loan back to the original owner for conflicts but stops at the nearest subrange for bounds. [Return analysis](../compiler/gownc/src/borrowck/view_bounds.rs) tracks a starting offset and a fixed length or reduction from the input length. The starting position can be relative to the front or the end of the input. Two endpoints expressed as constant subtractions from the same length yield a fixed distance. When the original length is known, the checker also converts a suffix position into a capacity reduction. A worklist composes these dimensions through forwarding calls and mapped packages. For nested views, index validation follows the intermediate length and capacity facts while they remain live. Arithmetic that exceeds the signed offset range discards the relation. Every intermediate view contributes a minimum input length. A child of a view shortened by `k` needs its own minimum plus `k` elements in the original input. At each return the checker keeps only the dimensions common to all exits and the smallest proven minimum across those exits. It leaves a recursive minimum unresolved until every participating call has a summary. Unresolved recursive cycles retain runtime checks. The compiler checks a required minimum length against an incoming shared argument. An exclusive method can grow its receiver before returning a view. String fields in the same record and the bytes of different scanner tokens have independent bounds. A transfer, replacement or opaque mutable call invalidates related facts in locals and temporaries. Element writes, `slices.Sort`, `slices.SortFunc`, `slices.SortStableFunc` and `slices.Reverse` preserve both bounds.

For a map, the length is its number of keys. The analysis keeps a minimum count and records whether it is exact. It also counts individually identified keys. When that count equals the exact length, the checker can infer absence for every unlisted key. At joins, the smaller lower bound survives and exactness requires equal exact counts. A snapshot carries its own key facts and a link to the original count. A potentially size-changing operation invalidates the link and dependent size facts, including temporaries evaluated before the operation. An overwrite or a merge known to update only existing keys preserves the count.

For a slice with endpoints based on the same integer or extent, the checker subtracts their offsets. A constant lower bound also reduces a symbolic upper bound and the source capacity by that amount. The analysis tracks a slice's origin separately from the site of a `make` call so diagnostics identify the correct operation.

The predeclared `copy` resolves after ordinary declarations. The destination selects the element width. A byte destination accepts either a shared byte view or a string. The compiler evaluates a nested call once and distinguishes the returned view from an owned string. A literal lowers to `StaticString`. Named inputs use the same MIR borrow paths as user functions. [Bounds analysis](../compiler/gownc/src/borrowck/limits.rs) preserves both descriptors across this call. The result is known when both lengths are known or one length is zero. For dynamic inputs the compiler compares length sources, allocation sizes and upper bounds from capacity. If one input is provably no longer than the other, the count has the same bound as a length read of that input. If either input could be shorter, the count remains unknown.

For `strings.Clone`, `bytes.Clone` and `slices.Clone`, the analysis copies a known length into the result and sets the capacity of a cloned buffer to that length. It uses the resolved symbol, so aliases work and a user-defined `Clone` has no special behavior. The copy has independent storage. In `slices` and `bytes` the source of `Clone` uses the predeclared `copy` in the package scope. A function named `copy` in the caller cannot change either implementation.

For unknown lengths, `Extent` identifies a length or capacity read from a specific owner. A clone inherits the length source. A `Make` instruction tracks the sources of the requested length and capacity independently, including saved bounds and full views. A chain of allocations can share a capacity source without sharing storage. When `cap(input)` supplies that operand, the resulting length is at least `len(input)` and can be larger. A separate numeric capacity can survive loss of the length source. If only the capacity is known, an index at or above it cannot succeed. A smaller nonnegative index still requires a runtime length check. Multiple copies can refer directly to the same source. A saved `len` or `cap` still identifies the specific value that was read. The compiler compares the two length sources at the indexed access. Storage replacement, a transfer or an opaque mutable call discards affected relationships. At joins, all paths must agree on the source. The analysis grants no permission to borrow or mutate through this relationship.

`Convert` retains the source integer or bound. Every path that continues after a conversion has the same mathematical value. Arithmetic on narrower integers can wrap at the declared width, so it discards the signed offset relation.

A saved bound can carry a signed integer offset. The analysis combines constant additions and subtractions while their total fits in a signed 64-bit integer. A negative offset may address the original buffer. The same offset can also identify the end of a smaller allocation. The analysis tracks offsets used for `Make` separately so a larger allocation can admit the original end.

A stored bound also records the integer that holds its value. When the original buffer changes, the checker can discard its live length or capacity and keep the integer as the size of an independent allocation. Assignment to that integer ends the equality unless an unchanged copy supplies it. A control-flow join can preserve the integer even if only one path retains the original buffer.

For scalar operands of `Make`, `Sizes` records the length and capacity separately. The checker also keeps a signed offset from the same integer. Given a successful allocation with length `n + k`, an index `n + j` for `j >= k` adds `j - k` to that length. If that difference fits in a signed 64-bit integer, the result is outside the buffer even if signed addition wraps into the negative range. The checker drops an unrepresentable difference because two large offsets can wrap to a valid index. A successful allocation makes both original values invalid indices. If one argument changes, an unchanged copy can still establish the same bound. Each branch must agree on the integer supplying a given bound. An append drops both equalities. A clone uses its source length for both dimensions. Numeric bounds and the relationship between the lengths of two buffers can survive a change to a scalar.

For integer conversions, the builder applies the [source and destination ranges](../compiler/gownc/src/integer.rs) to constants. `Convert` carries both types when a variable changes width or signedness. Known invalid inputs fail with `E105`. The backend tests only the limits that can fail. It uses `sext` for signed widening and `zext` for unsigned widening. Only a checked path reaches `trunc`. A shift validates the count before lowering. `ShiftCount` caps an unsigned 64-bit count at 64, and the backend bounds the actual operation to avoid an invalid LLVM shift.

### Floating-point operations

[Constant evaluation](../compiler/gownc/src/float.rs) and known-value analysis interpret scalar bits at their declared precision. [LLVM lowering](../compiler/gownc/src/llvm/float.rs) moves binary32 and binary64 bits through internal slots and calls as `i32` and `i64`. It bitcasts operands to `float` or `double` for computation. Arithmetic uses no fast-math flags. Ordered equality and relational predicates reject NaN. Inequality uses the unordered predicate. Float-to-integer conversion checks the interval of values whose truncation fits, using ordered comparisons so NaN and infinities cannot reach `fptosi` or `fptoui`. For a signed minimum with no representable neighbor between it and the next lower integer, the lower comparison includes the minimum itself.

### Worker literals

The [capture pass](../compiler/gownc/src/sema/tasks.rs) walks bindings in source order. It visits initializers before binding names and restores each clause's scope. The enclosing function resolves free names to checked local types. The compiler appends the captures to the explicit parameters of a private worker and emits the same launch operation used for named tasks. A generic instantiation gets its own worker. Ordinary callback literals keep their separate rules. For grouped launches, the first hidden parameter retains the group counter. Reverse destruction releases this parameter after the captured owners. A named group worker uses a small wrapper with the same ordering.

Register each enclosing literal before parsing its children. A direct `go func` launch increments the existing block depth. The free-name walk enters the child's signature and body with the bindings visible at the launch site and restores the previous scope on return. This propagates a reference to an outer binding while keeping an inner parameter local. The [builder](../compiler/gownc/src/sema/mod.rs) drains a queue of checked worker signatures, captures and bodies per enclosing function. It lowers each body with its final private name. Nested launches add work to this queue without recursively invoking the MIR builder. Keep the parser's accumulated block depth separate from the entry depth of each literal. An unconditional defer at that entry depth uses the normal function cleanup path. A defer within a conditional or loop needs a queue entry.

## Named plain record fields

The [record pass](../compiler/gownc/src/sema/mod.rs) resolves each child before its parent. Named fields use the existing inline layout, depth and storage checks. The parser distinguishes an os.File handle through the import path, including aliases. An ordinary qualified child such as zip.File or color.Palette uses the type table of its imported package. Imported records cannot be nested in a C layout. Only embedded declarations contribute promoted keys. Two fields with the same type retain distinct field indices, as in [Rectangle](../src/image/geom.gown). A record containing only copyable fields remains copyable. Adding an owning buffer makes the enclosing image move as a unit. Native records continue to use the separate C layout checks.

## Record slices in fields

Resolve the element of `[]Item` after imports and earlier declarations. A [record slice field](language.md#copying-xml-elements) uses the same owned element checks as a standalone slice. The parent stores a three-word descriptor. A nested collection must still fit within the 32-level record limit. [LLVM](../compiler/gownc/src/llvm/mod.rs) follows the element's record ID when collecting drop and clone helpers, even if no local explicitly names the element type.

[JSON generation](../compiler/gownc/src/sema/json.rs) looks up the resolved field index for each source declaration. This preserves the key order across layout groups. The compiler checks the existing 8,192-word limit on an expanded adapter before generating code. Each record slice adds the size of one element shape per occurrence. This bounds repeated branches independently of the runtime item count.

## Owner collection lowering

[Type checking](../compiler/gownc/src/sema/owners.rs) distinguishes fixed and growable collections and resolves the type of every owned field. A nested declaration uses an earlier record with a known layout. The compiler limits nesting to 32 levels and bounds the expanded size of a nested record to 8,192 storage words. [MIR](../compiler/gownc/src/mir/mod.rs) separates vacant storage, initialized allocations, consuming appends, whole-element transfers and explicit clones. Both validation entry points check initialization, bounds and active loans.

[LLVM lowering](../compiler/gownc/src/llvm/owners.rs) obtains strides from the actual element layout. The allocation holds complete values. Type-specific drop helpers walk the live prefix backward. A deep clone allocates a fresh prefix and copies each owned payload, including nested descriptors. Files and custom cleanup are excluded from these types. No element destructor runs during reallocation.

## Tracing counter.gown

The [example](../examples/counter.gown) declares `n`, `v` and `p` in that order. This illustrative trace substitutes variable names for slot numbers and omits source locations and optional pointers. The CLI currently has no MIR dump option.

```text
Store(n, 40)
Bind(v, n)
Load(t0, v)
Print(t0)
Call(None, bump, [Borrow(n, true)])
Bind(p, n)
Call(None, bump, [Borrow(p, true)])
Load(t1, n)
Print(t1)
Return(None)
```

```sh
make build
./target/debug/gown emit-llvm examples/counter.gown
```

The host backend emits one `alloca i64, align 8` for `n`. Both bindings update the address table. Both calls to `@gown.bump` pass `ptr %s0`. Inside `bump`, `@gown.next` receives an `i64`. In the [borrowing example](../examples/borrowing.gown), `read(a)` passes a pointer because its signature expects a shared borrow. Permissions are enforced during checking. The backend avoids unproven alias attributes.

## Extension boundaries

| Change | Representation to agree on | Regression check |
|---|---|---|
| Nested fields | Paths for subobjects and partial moves | Accept `TwoFields` and reject `TwoMutable` |
| Ownership at joins | Definite initialization across incoming paths | Conditional moves and borrows across loop iterations |
| Owned resources | Move and cleanup operations on success and error exits | Reject reuse and count releases per path |
| [Tasks and channels](concurrency.md#compiler-and-runtime-boundaries) | Channel direction, task arguments, pending sends and ownership on each selection path | Reject escaping loans, verify one delivery and release each payload once |
| Generics | Parameters, constraints, concrete signatures and instance IDs | Reuse identical instances and preserve permissions |
| External ABI | Target layouts, public symbols and calling conventions | Calls in both directions and alignment |

The [architect](../AGENTS.md) coordinates changes with semantic analysis and both MIR consumers. Integrate each role’s results, verify all affected stages and [continue the roadmap](../AGENTS.md#continuous-roadmap-work) after each published unit. Express permission, lifetime and cleanup decisions in MIR. Leave general inlining, register allocation, vectorization and CPU instruction selection to LLVM.

## Dynamic map lowering

[Map types](../compiler/gownc/src/maps.rs) carry the key and stored value through MIR. A read-only string query has an access path. An insertion carries an owned temporary or a literal. A [lookup](../compiler/gownc/src/sema/maps.rs) returns a scalar or a slot pointer with a shared loan. `MapBind` associates it with the whole source map. `MapTake` loads before erasing the slot. The [bounds analysis](../compiler/gownc/src/borrowck/limits.rs) tracks known keys, scalar values and payload lengths, forgets uncertain writes and keeps map size separate from entry size. The [emitter](../compiler/gownc/src/llvm/maps.rs) shares drop functions only for matching layouts and cleanup duties.

## Record specialization

The [instance parser](../compiler/gownc/src/frontend/instances.rs) collects finite domains before binding receivers. It reuses the original tokens and spans and substitutes type positions while parsing each concrete declaration. The dependency-first traversal assigns record IDs once for the graph. Alias resolution maps both direct and indirect imports to the same IDs. Fields and method permissions pass through the existing record table. The [emitter](../compiler/gownc/src/llvm/owners.rs) deep-copies nested slices through typed clone helpers and drops them recursively.

## Interface dispatch

[Signature checking](../compiler/gownc/src/sema/interfaces.rs) registers type names before resolving methods, including references to a different interface in the same package. Global nominal IDs keep package types distinct. A checked conversion to a smaller method set projects existing function pointers. The MIR `Interface` instruction preserves the receiver place and mode. [LLVM emission](../compiler/gownc/src/llvm/interfaces.rs) reserves storage in the entry block, populates it at each conversion and uses the checked signature for indirect calls. A method invoked through an interface can block, so the task scheduler conservatively treats these calls like file operations.

## Formatting and user tests

The formatter validates each input and compares lexer output after changing whitespace. The CLI prepares all formatted files before replacing individual changed files. A write failure can leave earlier files formatted. The compiler discovers test functions from package line ranges, imports the bundled `testing` source for test builds and adds failure coordinates to calls. It compiles a separate entry point for each selected test through ordinary semantic checks and cleanup. The native child writes its result after program output. The [runner](../cmd/gown/src/testing.rs) enforces the timeout, reaps the child and maps coordinates back to the original file.

## File writer lowering

A shared byte slice plus an exclusive receiver gives `os.File.Write` the same signature as `io.Writer.Write`. The existing interface lowering takes a pointer to this method and the live handle slot. `os.WriteFile` compiles from Gown source with a private descriptor opener. A platform-specific adapter in the [LLVM emitter](../compiler/gownc/src/llvm/mod.rs) supplies the host flags and CRT names for creating and attaching descriptors. The type checker reserves those symbols from external declarations.

## Structured JSON adapters

[Adapter selection](../compiler/gownc/src/sema/json.rs) inspects the declared type without evaluating the user's expressions again. A sorted list of actual call sites determines the required symbols. The private scope contains the checked record layouts, scalar and UTF-8 helpers and the decoder's output slot. It generates ordinary Gown with independent temporary owners. The type checker requires a whole owned collection at a replacement call. The private decoder may replace that one destination after checking the final delimiter. This permission cannot be obtained by a user-declared function. Record fields retain their declared order in the encoded data, independently of storage layout.

Generated causes are static addresses. [Typed inspection](../compiler/gownc/src/llvm/issues.rs) checks each emitted cause and writes a descriptor only on a match. `fmt.Errorf` can replace the printable prefix while retaining the same cause pointer. The internal `%error` now holds two static pointers and a 64-bit position. Ordinary errors use zero in the third field. [Codec errors](../compiler/gownc/src/llvm/codec-error.ll) store the byte offset plus one. Assignment and wrapping preserve it. Equality checks all three fields. `errors.Is` ignores the prefix. `errors.As` selects a nominal target at compile time and matches the private cause address before writing its offset. A user literal with identical spelling has a separate address.

## Clock lowering

A `time.Time` value occupies six 64-bit words. The first four hold whole seconds since year 1, normalized nanoseconds, offset and location. The last two store a monotonic sample and its validity flag. This makes a reading at tick zero usable. Only the [time package](../src/time/time.gown) can assemble and inspect these words with the private `compose` and `parts` functions. Timer channels place their three metadata words after the complete timestamp. Context signals keep a one-word payload.

[Socket deadline conversion](../compiler/gownc/src/llvm/net.ll) reuses a monotonic sample if available. With a calendar value it widens before subtracting the current time, saturates a distant future deadline and stores an already-expired tick for the past. The zero calendar value disarms a deadline.

## TCP lowering

The [signature table](../compiler/gownc/src/sema/services.rs) gives each handle a distinct move-only type. Both lower to an encoded handle and two 64-bit deadlines. The [LLVM wrappers](../compiler/gownc/src/llvm/net.ll) construct results and preserve the identities of EOF, cancellation and deadline errors. [Native code](../compiler/gownc/src/llvm/net.c) takes pointers and fixed-width integers. Only programs with a networking declaration in their emitted IR need the socket runtime. The CLI compiles it with the selected Clang and adds Winsock on Windows.

## HTTP transport

[Signature resolution](../compiler/gownc/src/sema/services.rs) keeps the router move-only and the server shareable. When a program uses the HTTP client, Serve or Shutdown, the [private module](../compiler/gownc/src/sema/http.rs) lowers the transport as checked Gown, including the worker and its cleanup. Its calls and launches have package-qualified names. Both the recorder and server call the [same dispatcher](../compiler/gownc/src/llvm/http.ll). Programs that only use the recorder keep their existing socket-free linkage.

A [file mount](../compiler/gownc/src/llvm/http-files.ll) uses the same handler ABI. The compiler reserves patterns beginning with a slash for mounts. Regular patterns start with an uppercase method. Dispatch reads the first byte of the validated, nonempty pattern to advance by two pointers for a regular entry or four pointers for a file entry, including when a route misses. Only a file match loads the prefix and root. The [file reader](../src/net/http/files.gown) is checked and linked when a mount is registered.

## Native record layout

A checked C layout stores the declared member types, offsets, padded size, depth and widest scalar. [MIR](../compiler/gownc/src/mir/mod.rs) uses this table for member projection. [LLVM](../compiler/gownc/src/llvm/mod.rs) emits one unpacked type in declaration order. The [C header](../compiler/gownc/src/header.rs) includes referenced child types before their parents. Layout queries lower to integer literals without constructing a loan or loading the queried variable. Nested native channel payloads reserve enough words for the padded aggregate. Owned record groups retain their separate cleanup representation.

## Scoped pointer lowering

The parser represents an `unsafe` block as a statement with a lexical body and raw access as a path rooted at its storage. Function literals reset permission on entry and restore the surrounding permission on return. Type specialization and capture analysis visit each body. The [lowering pass](../compiler/gownc/src/sema/mod.rs) creates a temporary shared or exclusive `Bind` for the exact integer type. Normal MIR loads and stores keep the loan live through the access. For [a native argument](platform-abi.md#checked-element-addresses), validate the C declaration and retain the base slot and element in the call's borrow operands. The borrow checker can still compare all addresses in one call. The compiler's Rust code retains `#![forbid(unsafe_code)]`.

## Native declarations

The [header generator](../compiler/gownc/src/header.rs) consumes the same checked functions as LLVM. A record with an explicit C layout retains its name and member names beside its integer widths. Emit only referenced records and external declarations, preserving type identity, field order, mutability, fixed array bounds and synchronous callback types. The CLI writes the completed header to standard output after validation. An unsupported signature or ownership conflict follows the same diagnostic path as IR generation.

## Developer tools

The [documentation reader](../compiler/gownc/src/frontend/doc.rs) selects exported declarations after the entry package and dependencies pass normal checking. Token spans preserve source signatures while filtering private members in grouped fields. A finite generic declaration is shown once. A borrowed result traces to the unique borrowed input established by the type checker.

[LLVM debug metadata](../compiler/gownc/src/llvm/debug.rs) binds each entry-package function to the source containing its declaration. Each emitted instruction uses the original file, line and UTF-8 byte column. Line numbers are relative to the individual file, including in a multi-file package. Source names are escaped as LLVM byte strings. Regular IR retains its deterministic, path-independent format. Windows uses CodeView metadata. Unix hosts use DWARF version 4.
