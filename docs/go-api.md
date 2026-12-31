# Go-style syntax and standard packages for Gown

> This document describes the intended design. See the [language specification](language.md) for current compiler support.

**Draft 0.1 · 2026-12-29** · Go-style syntax and calls · Static ownership checks · No GC · LLVM

Go developers should be able to find familiar packages, call functions they recognize and handle errors as usual. The key rule is that **passing a value may move it, and changing borrowed storage requires `&mut`**.

The [25 API cases](../tests/contracts/go-api.json) define acceptance criteria. Start with [the matching Go implementation and tests](go-reuse.md). Adapt the actual code to Gown's ownership, borrowing, error and native layout requirements. The goal is a familiar API with Gown safety guarantees. The current compiler builds native Gown source and has no Go module or runtime dependency.

The [ASCII85 buffer API](language.md#ascii85-buffers) uses an exclusive destination and a shared source. `Encode` reports the output length. `Decode` also reports the consumed prefix and an error. The caller retains both owners.

[Base64](language.md#base64-buffers-and-strings) follows the same loan rules. Both built-in alphabets expose string and buffer operations. `errors.As` writes a matching `CorruptInputError` through a unique borrow. Read the original byte offset with `int`.

## 1. A first example for Go developers

```go
package account

import (
    "encoding/json"
    "fmt"
    "os"
)

type User struct {
    ID   int64  `json:"id"`
    Name string `json:"name"`
}

func LoadUser(path &string) (User, error) {
    data, err := os.ReadFile(path)
    if err != nil {
        return User{}, fmt.Errorf("read user: %w", err)
    }
    var u User
    if err := json.Unmarshal(data, &mut u); err != nil {
        return User{}, fmt.Errorf("decode user: %w", err)
    }
    return u, nil
}
```

The caller writes `u, err := account.LoadUser("user.json")`. The call automatically borrows the read-only `path`. The caller retains ownership of `data`. Only the output argument that fills `u` needs `&mut`. Decoded strings must remain valid after `data` is gone.

| Familiar Go | Proposed syntax | Reason |
|---|---|---|
| `os.ReadFile(path)` | `os.ReadFile(path)` | Read during the call. |
| `json.Unmarshal(data, &u)` | `json.Unmarshal(data, &mut u)` | Modify the output. |
| `b.WriteString(s)` | `b.WriteString(s)` | Automatically borrow the method receiver. |
| `defer f.Close()` | `defer f.Close()` | Schedule a close on function exit. |
| `a = append(a, x)` | `a = append(a, x)` | Pass ownership and take back the returned owner. |
| `other := a` | `other := a` | Move an owned slice to the new binding. |
| `slices.Clone(a)` | `slices.Clone(a)` | Request independent storage explicitly. |

## 2. Language and package conventions

| Area | Rule and example |
|---|---|
| Packages | Prefer short lowercase names as in `package http`, `import "net/http"` and `http.Client`. The last path component supplies the default name. Allow aliases. |
| Visibility | Export package declarations, fields and methods that start with an uppercase letter. Preserve initialisms in `UserID`, `URL`, `ServeHTTP` and `userID`. |
| Declarations | Support `var`, `const`, `iota`, `:=`, `_`, multiple assignment and multiple results. A short redeclaration in the same block must add at least one name. |
| Control flow | Keep `if err != nil`, `if err := f(); err != nil`, `for`, `range`, [`switch`](language.md#switch-statements) and `defer`. Follow Go line breaks and brace placement. |
| Construction | Prefer `var b bytes.Buffer` for a useful zero value. Use constructors like `bufio.NewReader` and `errors.New`, `os.Open` for resources and `net.Dial` for connections. |
| Accessors | Prefer `u.Name()` and `u.SetName(s)`. Keep `http.Get`, `Header.Get` and `rdb.Get` where lookup is the operation. |
| Methods | Use `func (b &Buffer) Len() int` and `func (b &mut Buffer) Reset()` with short, consistent receiver names. |
| Interfaces | Satisfy small interfaces such as `io.Reader`, `io.Writer` and `io.Closer` implicitly through method sets. Compare receiver permissions and argument modes too. |
| Generics | Use brackets and constraints as in `func Min[T cmp.Ordered](a, b T) T`. Infer type arguments and specialize statically known calls. |
| Errors | Return recoverable errors. Use `(T, error)`, `nil`, `ErrNotFound`, `PathError`, `errors.Is`, `errors.As`, `fmt.Errorf` and `%w`. |
| Layout | Place public APIs at the module root, private code in `internal/`, programs in `cmd/` and tests beside the package. |
| Tools | Plan `mod init`, `mod tidy`, `build`, `run`, `test ./...`, `fmt`, `vet` and `doc` in the `gown` CLI. Use a separate module file and dependency store. |

Prioritize `func`, `type`, `struct`, `interface`, `map[K]V`, `[]T`, `[N]T`, `make`, `len`, `cap`, `append`, `copy` and `delete`. Section 8 defines the initial validation scope.

## 3. When to spell out a borrow

Prefer passing small copyable values by value for reading and calculation. For example, `func next(n int) int` needs only the number. Use `r := &a` for a read-only borrow and `p := &mut a` for exclusive access. Automatic read borrowing applies when the function declares `&T`. An ordinary function that changes owned storage requires the caller to write `&mut`.

| Declaration | Call | Effect on ownership |
|---|---|---|
| `func Save(x T)` | `Save(x)` | Copy copyable types and move the rest. |
| `func Print(x &T)` | `Print(x)` or `Print(&x)` | Omit `&` when the declaration determines the read lifetime. |
| `func Fill(x &mut T)` | `Fill(&mut x)` | Require exclusive access without overlapping borrows. |
| `func (b &mut Buffer) Reset()` | `b.Reset()` | Borrow the receiver according to the method declaration. |
| `func (b &Buffer) Bytes() &[]byte` | `view := b.Bytes()` | Keep the source borrowed for reading through the last use of the view. |
| `func (b Buffer) Finish() []byte` | `dst := b.Finish()` | The value receiver takes ownership. Tools should show the move. |

- **Follow the declaration.** Avoid type-based overloads. A later statement cannot change whether an argument moves or borrows. Give no special treatment to package names.
- **Limit automatic conversions.** Reborrow an existing `&mut T` during a call. Never promote `&T` to `&mut T`. Retaining an argument in another object after the call requires an explicit borrow or transfer. Tie a borrowed receiver result to that receiver.
- **Infer lifetimes.** Associate a returned reference with the receiver or sole borrowed input. For `strings.TrimSpace(s)`, borrowing a single input and returning part of it keeps the input borrowed through the last result use even if `&` is omitted. Reject ambiguous sources initially. Introduce explicit lifetime syntax only when necessary.
- **Keep copies visible.** Copy integers and Booleans. Move dynamically owned strings, slices, maps and files by default. Read text through `&string`. Literals may use static storage. Request ownership of borrowed text with `strings.Clone`.
- **Limit zero values.** Allow immediate use of `var b bytes.Buffer` and `var u User`. Reserve `nil` for explicitly permitted states such as no error, empty slices or maps. Both `&T` and `&mut T` must be valid. Reject uninitialized references at compile time.
- **Specify values returned with errors.** A failed `os.Open` yields an inactive file. A failed `os.ReadFile` yields an empty slice. An inactive handle releases no OS resource. An `io.Reader` may return valid partial data and an error together.

### Slices, maps and iteration

`[]T` owns a buffer. `&[]T` is a read view and `&mut []T` a write view. Neither view owns the allocation. [`a[i:j]`](language.md#shared-subranges) borrows initialized elements for reading. [`&mut a[i:j]`](language.md#writable-subranges) grants exclusive element access until the last use. Prevent reallocation or movement of the owner while the view remains live.

```go
a := []int{3, 1, 2}
a = append(a, 4)
slices.Sort(&mut a)
part := a[:2]
saved := slices.Clone(part)
a = append(a, 5)
```

The last `append` is valid because `part` has reached its last use. A later read of `part` makes the program invalid. [`copy(&mut dst, src)`](language.md#copying-buffer-elements) supports `[]byte` and `[]int` with separate owners. A [string source](../examples/copy-string.gown) supplies UTF-8 bytes to `[]byte`. Require a copy or explicit clone operation for `slices.Clone` and `maps.Clone`. Never clone a file handle implicitly.

`v, ok := m[k]` copies the integer result. [`for _, v := range xs`](language.md#range-loops) copies each integer or byte from a shared view. Iteration over noncopyable values remains a proposal. Take ownership of a noncopyable element with the proposed `maps.Take(&mut m, k)`. For types with no zero value, use the result only on a path that established presence. A live key or value borrow blocks structural changes to the map.

### Methods and cleanup

```go
func FirstLine(path &string) (string, error) {
    f, err := os.Open(path)
    if err != nil {
        return "", err
    }
    defer f.Close()

    s := bufio.NewScanner(&mut f)
    if s.Scan() {
        return s.Text(), nil
    }
    return "", s.Err()
}
```

Ordinary `defer` evaluates arguments at registration and executes calls in reverse order on success or error returns. A **cleanup method registered directly on an owned local** such as `defer f.Close()` reserves that resource. The package specification designates cleanup methods explicitly. The method name alone carries no special meaning.

1. Identify the owned resource at registration. Permit later reads and writes while blocking moves, replacement and duplicate registration.
2. Registration does not start an exclusive borrow. On exit, verify that dependent borrows and necessary destruction have ended before calling cleanup.
3. A destructor skips an already closed handle. Automatically clean up unreserved resources still owned on normal scope exit. Check `Close()` directly for fallible writes.
4. Initially reject resource reservations in loops and schedules with unverifiable ordering. Recommend extracting a small function. Abnormal process termination carries no cleanup guarantee.

## 4. Standard package names and call contracts

Expose ordinary imports such as `import "bytes"`. Internally, `core` allows operations with no heap or OS dependency, `alloc` adds an allocator and `std` adds files, networking and other OS services. Diagnose unavailable operations at their call sites during the build.

| Package | Example call | Required behavior |
|---|---|---|
| `fmt` | `fmt.Println(u)`, `fmt.Sprintf("%d", id)` | Read arguments while formatting. Return an owned string. |
| `errors` | `errors.Is(err, os.ErrNotExist)`, `errors.As(err, &mut e)` | Traverse wrapped errors. Any view produced by `As` is bounded by the source error lifetime. |
| `strings`, `strconv` | [`strings.TrimSpace(s)`](../examples/trim-space.gown), `strconv.Atoi(s)` | Tie substrings to their source. Return a value and an error from numeric conversions. |
| `bytes`, `bufio` | `b.WriteString(s)`, `b.Bytes()`, `s.Scan()`, `s.Text()` | `Bytes` gives a borrowed view. `Text` returns an owned string that can be retained. |
| `io` | `r.Read(&mut p)`, `w.Write(p)`, `io.Copy(&mut dst, &mut src)` | Process data when `n > 0` before checking `io.EOF` or another error. |
| `os`, `io/fs`, `path/filepath` | `os.Open(path)`, `os.Create(path)`, `os.WriteFile(path, data, 384)`, `path.Join(dir, name)` | Files are owned handles. Small interfaces such as `fs.FS` allow test substitutes. |
| `encoding/json` | `json.Marshal(u)`, `json.Unmarshal(data, &mut u)` | Resolve exported fields and `json` tags at compile time. Decoded values are independent of input by default. |
| `html` | [`html.EscapeString(text)`](../library/html/escape.gown) | Borrow UTF-8 input and return independently owned HTML text. |
| `net/url` | [`url.QueryEscape(value)` and `url.QueryUnescape(encoded)`](../library/net/url/url.gown) | Escape one component. Check the decoding error before consuming the owned output. |
| `encoding/binary` | [`binary.LittleEndian.Uint32(p)`](../examples/byte-order.gown), `binary.BigEndian.Uint32(p)` | Read four bytes through a shared borrow and return a `uint32`. Use [`PutUint32(&mut p, word)`](../examples/write-word.gown) on either order to write through an exclusive borrow. Check the length before either operation. [`p = binary.BigEndian.AppendUint32(p, word)`](../examples/append-word.gown) moves and grows an owner in either byte order. |
| `slices`, `maps` | `slices.Sort(&mut xs)`, `maps.Clone(m)` | Make mutation and cloning visible at the call site. |
| `time`, `context` | `ctx, cancel := context.WithTimeout(parent, 2*time.Second)` | Schedule `defer cancel()`. New service functions take `ctx` first. Store cancellation state in explicitly shared handles. |
| `net/http` | `http.NewServeMux()`, `mux.HandleFunc(pattern, h)`, `r.PathValue("id")` | Keep the request, body and response writer within the handler lifetime. |
| `database/sql` | `db.QueryRowContext(ctx, q, id).Scan(&mut name)` | Check single-row errors at `Scan`. For multiple rows preserve the sequence `defer rows.Close()`, `rows.Next()`, `rows.Err()`. |
| `log/slog` | `slog.InfoContext(ctx, "saved", "id", id)` | Keep key-value fields. Asynchronous logging requires a separately owned record. |
| `sync`, `sync/atomic` | `mu.Lock()`, `defer mu.Unlock()`, `n.Add(1)`, `n.Load()` | Prevent copying or moving a lock in use. Verify safe sharing of ordinary data separately. |
| `testing`, `net/http/httptest` | `t.Run(name, fn)`, `t.Fatal(err)`, `httptest.NewRecorder()` | Use one tool for tests, benchmarks, examples and fuzzing. |

### Public declarations behind the calls

These excerpts group declarations from multiple packages. `Read` mutates the destination. `Write` only reads the input bytes. Declare both methods with `mut` to grant exclusive receiver access. Other methods have shared receivers by default. Implementations match receiver permissions exactly.

```go
// io
type Reader interface {
    mut Read(p &mut []byte) (n int, err error)
}

type Writer interface {
    mut Write(p &[]byte) (n int, err error)
}

func CopyBuffer(dst &mut Writer, src &mut Reader, buf &mut []byte) (int, error)

// bytes
func (b &Buffer) Bytes() &[]byte
func (b &mut Buffer) Reset()
func Clone(b &[]byte) []byte

// encoding/json
func Marshal[T any](v &T) ([]byte, error)
func Unmarshal[T any](data &[]byte, dst &mut T) error
```

A type with `func (b &mut Buffer) Read(p &mut []byte) (int, error)` can serve as an `io.Reader` without registration. An implementation that keeps the input buffer or its borrow after the call violates that contract. Infer `json` type parameters at calls. Report unsupported field types with the field path at build time.

### HTTP and SQL with minimal call-site changes

```go
func Register(mux &mut http.ServeMux) {
    mux.HandleFunc("GET /users/{id}", func(w &mut http.ResponseWriter, r &mut http.Request) {
        w.Header().Set("Content-Type", "text/plain")
        io.WriteString(w, r.PathValue("id"))
    })
}

func UserName(ctx &context.Context, db &sql.DB, id int64) (string, error) {
    var name string
    err := db.QueryRowContext(ctx, "SELECT name FROM users WHERE id = ?", id).Scan(&mut name)
    if err != nil {
        return "", err
    }
    return name, nil
}
```

Call `Register(&mut mux)` to register the handler. Its `w` already permits mutation and can pass directly to `io.WriteString`. The mutable request `r` permits sequential body reads. The sample SQL driver defines the `?` placeholder.

### A diagnostic the compiler should provide

```go
var b bytes.Buffer
b.WriteString("ok")
v := b.Bytes()
b.Reset()
fmt.Println(len(v))
```

Point at `b.Reset()`. Explain the source, last use and fix in terms such as “`v` borrows data from `b.Bytes()` and reads it again at `len(v)`. Call `Reset` after printing or keep a copy with `v := bytes.Clone(b.Bytes())`.” Leave cloning explicit.

## 5. Library patterns from the Go ecosystem

The following projects illustrate calling conventions. Give new modules their own paths and versions. Avoid presenting them as official releases or fetching code from the original Go module address. An alias such as `import gin "example.org/router"` can preserve local naming.

| Reference project | Familiar sequence | Proposed contract |
|---|---|---|
| Gin | `r := gin.Default()`, `r.GET(path, handler)`, `c.Param("id")`, `c.JSON(http.StatusOK, u)` | Accept `func(c &mut gin.Context)` and populate the output with `c.ShouldBindJSON(&mut u)`. |
| chi | `r := chi.NewRouter()`, `r.Use(middleware.Logger)`, `r.Get(path, h)` | Share handler and middleware types with `net/http`. Preserve Gin’s `GET` and chi’s `Get`. |
| GORM | `user, err := gorm.G[User](db).Where("id = ?", id).First(ctx)` | The builder owns query state. `First(ctx)` executes the query and returns an owned row. |
| pgx | `conn.QueryRow(ctx, q, id).Scan(&mut name)` | Take `ctx` first and mark output destinations explicitly. |
| go-redis | `rdb := redis.NewClient(&redis.Options{Addr: addr})`, `rdb.Get(ctx, key).Result()`, `rdb.Set(ctx, key, val, ttl).Err()` | Store the connection settings on construction without retaining a reference to temporary options. |
| Cobra | `cobra.Command{Use: "serve", RunE: serve}`, `root.AddCommand(cmd)`, `root.Execute()` | The root owns registered commands. `RunE` returns an error. |
| Viper | `v := viper.New()`, `v.ReadInConfig()`, `v.Unmarshal(&mut cfg)` | Isolate state per instance. |
| Zap | `logger, err := zap.NewProduction()`, `logger.Info("ready", zap.Int("port", port))` | Accept structured fields. Check errors and flush buffered records with `Sync`. |
| Testify | `require.NoError(t, err)`, `assert.Equal(t, want, got)` | Reborrow the test handle and preserve ownership of compared values. |
| errgroup | `g, ctx := errgroup.WithContext(parent)`, `g.Go(fn)`, `err := g.Wait()` | Tie task lifetimes and cancellation to the group. |
| gRPC | `grpc.NewClient(target, grpc.WithTransportCredentials(creds))` | `With…` options own their settings. Separate connection and request lifetimes. |

```go
r := gin.Default()
r.GET("/users/:id", func(c &mut gin.Context) {
    id, err := strconv.Atoi(c.Param("id"))
    if err != nil {
        c.JSON(http.StatusBadRequest, gin.H{"error": "invalid id"})
        return
    }
    c.JSON(http.StatusOK, gin.H{"id": id})
})
```

The string borrowed from `c.Param` reaches its last use at integer conversion. This frees `c` for the exclusive borrow required by `c.JSON` to write the response. Send owned data to tasks that retain a response.

**When designing a package**, start with small standard interfaces. Choose `New…` for few options, `Options{…}` for many settings and `With…` when composition matters. Execute a query at the final call, as in `Where(…).First(ctx)`. Prefer a single construction path unless alternatives serve distinct needs.

## 6. Systems programming under the same rules

The [current release](roadmap.md#current-release) targets Windows, Linux and macOS. The embedded and device-specific examples below illustrate future package design.

| Feature | Proposed call | Implementation boundary |
|---|---|---|
| Allocators and arenas | `a := arena.New()`, `defer a.Free()`, `arena.MakeSlice[byte](&mut a, n, n)` | New API. Prevent references from outliving the arena and prohibit implicit fallback to the general heap. |
| Memory mapping | `m, err := unix.Mmap(fd, off, n, prot, flags)`, `m.Bytes()`, `unix.Munmap(&mut m)` | Return an owned mapping handle. Keep the mapping until the last use of all views. |
| C and C++ | `import "C"`, `C.size_t(n)`, `unsafe.Sizeof(p)` | Declare the ABI and layout separately. Limit raw dereferences to `unsafe`. Start with C wrappers for C++. |
| Embedded | `led := machine.LED`, `led.Configure(machine.PinConfig{Mode: machine.PinOutput})`, `led.High()` | Follow TinyGo usage patterns. Isolate board support and register access in target-specific packages. |
| Low-level operations | `bits.OnesCount64(x)`, `atomic.LoadUint32(p)`, `reg.Get()`, `reg.Set(v)` | Distinguish CPU instructions, atomic memory operations and volatile device access. |
| Parallel work | `go work(x)`, `ch <- item`, `v, ok := <-ch`, `select` | Transfer owned values by move. Reject local references that may expire before detached work ends. |
| Async and GPU | `job.Wait()`, `stream.Sync()`, `buf.Close()` | New extension APIs. Block reuse or release of borrowed buffers until completion. |

The proposed systems APIs include `arena`, `machine` and GPU extensions. Keep `core` free of mandatory schedulers, GC, networking and heap storage. `go` and channels require optional concurrency support. Check cross-thread transfer and sharing independently for each type. Reserve reference counting for explicitly shared handles.

The [channel design](concurrency.md) covers direction, close, selection and transfer. The [cancellation APIs](language.md#cancellation-and-deadlines) let a producer observe `ctx.Done()` and inspect `ctx.Err()`. Call `cancel()` directly or register `defer cancel()`. [Group.Go and Wait](language.md#waiting-for-workers) track completion and cleanup. The [release plan](release-plan.md#concurrency) assigns channel operations to 0.2.0–0.4.0, cancellation and task groups to 0.5.0–0.6.0 and lightweight scheduling to 0.7.0.

## 7. Compiler and agent responsibilities

Parse Go-style calls, receivers and tags. Classify moves, shared borrows and mutable borrows during type checking. Record these decisions and source locations in MIR. Calculate last uses across branches and loops. Determine `defer` and destruction order before emitting LLVM IR for checked code.

Package names such as `json`, `sql` and `gin` have no special syntax. Describe receiver permissions, argument modes, returned reference origins, cleanup eligibility and environment requirements in library interfaces. The compiler and documentation tools should read the same information for both standard and external packages.

| Role | Responsibility and completion criteria |
|---|---|
| 1. Architecture | Specify public APIs and working examples first. Review reasons for renaming calls, extra clones and lifetime changes. |
| 2. Frontend | Maintain the Go-style parser, formatter, documentation and diagnostics. Combine `:=`, receivers, struct tags and `&mut`. |
| 3. Types and interfaces | Handle automatic borrowing, generics, multiple results, implicit interface satisfaction and cross-package metadata. |
| 4. Memory safety | Check last uses, conditional moves, view invalidation, result lifetimes, cleanup reservations and escaping task references. |
| 5. LLVM | Verify that receiver borrowing introduces no copies or allocations. Emit optimization facts only when proved. |
| 6. Independent QA | Maintain Go comparisons, accepted and rejected examples and diagnostic locations. Measure time and allocation counts separately. |
| 7. Platforms and ABI | Check native execution and C calls on the release hosts. Keep low-level and embedded experiments separate. |
| 8. Runtime and packages | Implement independent Go-style packages. Build examples inspired by Gin and GORM using only public APIs. |

When four roles collaborate, role 1 manages public interfaces. Assign roles 1, 2, 3 and 4 to syntax and borrowing prototypes, 1, 4, 6 and 8 to package usability and 1, 5, 6 and 7 to low-level validation. Keep QA expectations independent of implementation failures.

## 8. Validation and implementation order

P0 through P2 identify the original 25 contracts. Track future package work in the [versioned release plan](release-plan.md#release-sequence). The later ecosystem examples below are design ideas outside the 1.0 acceptance criteria.

| Stage | First examples | Scope |
|---|---|---|
| P0 | `Snapshot`, `SortedIDs`, `TwoFields`, `ViewAfterReset`, `ConditionalMove` | Basic syntax, zero values, owned slices and maps, read and write borrows, cloning and allocation-free builds |
| P1 | `LoadUser`, `FirstLine`, `DropBranch`, `NextScan` | Files, streams, errors, struct tags, JSON and cleanup order |
| P2 | `Register`, `UserName`, `WriterEscape` | In-memory HTTP requests, a test SQL driver and task lifetime checking |
| Later | Gin-style routing, GORM-style queries, Redis-style commands and CLI | Verify that external package authors can implement these patterns before connecting to live services. |

**Historical verification.** Six independently written Go comparisons ran locally and passed `go vet`. HTTP used `httptest` and SQL used an in-memory test driver. The Go and proposed examples matched the names and order of all 22 occurrences of `.Name(`, including duplicates. This count excludes built-ins and argument spelling.

**Design status.** The suite defines 25 expectations, with 14 accepts and 11 rejections. These counts describe design cases. Separately, [the Gown runner](../tests/api.py) now executes the 14 accepted cases at O0 and O2 and checks the other 11 at their required diagnostic locations. The external projects’ public documentation provided the call patterns. Compatibility with live servers or drivers, performance and memory safety still require testing.

Treat each JSON entry as a separate package. Build for its `stage` and `profile` and compare `expect`. For `reject`, check `diagnostic.category` and `primary_line`. An earlier syntax failure cannot establish the intended rejection. For `accept`, verify execution or link dependencies against `contract`. Record missing features as unsupported with a reproducer. Continue the remaining independent cases. Once the suite passes, follow the [next implementation unit](roadmap.md#next-implementation-unit) in the same run. The P2 row covers the final stage of this suite, while the [roadmap](roadmap.md) also covers compiler and platform work.

## Official documentation and reference projects

These sources document existing names, calls and behavior. Gown proposes its own movement, borrowing and cleanup rules.

- **Go conventions**　[Language specification](https://go.dev/ref/spec) · [Effective Go](https://go.dev/doc/effective_go) · [Code review guidance](https://go.dev/wiki/CodeReviewComments) · [Module layout](https://go.dev/doc/modules/layout) · [Error wrapping](https://go.dev/blog/go1.13-errors) · [defer](https://go.dev/blog/defer-panic-and-recover)
- **Standard packages**　[os](https://pkg.go.dev/os) · [io](https://pkg.go.dev/io) · [bytes](https://pkg.go.dev/bytes) · [bufio](https://pkg.go.dev/bufio) · [slices](https://pkg.go.dev/slices) · [maps](https://pkg.go.dev/maps) · [encoding/json](https://pkg.go.dev/encoding/json) · [context](https://pkg.go.dev/context) · [net/http](https://pkg.go.dev/net/http) · [database/sql](https://pkg.go.dev/database/sql) · [testing](https://pkg.go.dev/testing)
- **Routing and data**　[Gin](https://gin-gonic.com/en/docs/quickstart/) · [chi](https://github.com/go-chi/chi) · [GORM](https://gorm.io/docs/method_chaining.html) · [pgx](https://pkg.go.dev/github.com/jackc/pgx/v5) · [go-redis](https://redis.io/docs/latest/develop/clients/go/)
- **Tools and services**　[Cobra](https://pkg.go.dev/github.com/spf13/cobra) · [Viper](https://github.com/spf13/viper) · [Zap](https://github.com/uber-go/zap) · [Testify](https://github.com/stretchr/testify) · [errgroup](https://pkg.go.dev/golang.org/x/sync/errgroup) · [gRPC](https://pkg.go.dev/google.golang.org/grpc)
- **Systems**　[TinyGo GPIO](https://tinygo.org/docs/concepts/peripherals/gpio/) · [unix](https://pkg.go.dev/golang.org/x/sys/unix) · [cgo](https://pkg.go.dev/cmd/cgo) · [Rust borrow checking](https://rustc-dev-guide.rust-lang.org/borrow-check.html) · [Rust destruction](https://rustc-dev-guide.rust-lang.org/mir/drop-elaboration.html) · [LLVM frontend](https://llvm.org/docs/Frontend/PerformanceTips.html)

## TCP ownership

Use [net.Listen and net.Dial](language.md#tcp-streams) for the bounded IPv4 API. A listener and a connection each have one owner. Pass a connection by value to `go echo(c, done)` or use an exclusive stream interface for synchronous I/O. Context variants let a different task cancel an outstanding operation without acquiring a second connection owner.
