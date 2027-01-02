# Reusing Go code in Gown

Use [go1.27.5](go-language-plan.md#source-verification) for current work. The [manifest](../upstream/go1.27.5/source.json) identifies the exact tree and files. Retain original attribution for [Gown 1.0.0](release-plan.md#final-distribution) and earlier ports. Reuse applies to implementation, fixtures, tables, tests and tools. A reused test is evidence about that case only.

Start from the Go implementation. Keep working algorithms and change their data flow to satisfy Gown's ownership, borrowing and low-level requirements. Go source compatibility is outside the goal. Gown has one language and one safety model. A runtime design that depends on implicit aliasing must be adapted before it can be used.

## Assignment and initialization

Read the pinned [address and assignment analysis](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/escape/assign.go#L14-L125) to distinguish whole variables, indexed destinations and source expressions. Go tracks escape and reassignment. Gown requires definite initialization on all continuing paths. Preserve the existing [move analysis](../compiler/gownc/src/borrowck/moves.rs) and [fixed-slot analysis](../compiler/gownc/src/borrowck/initialized.rs). The new diagnostic trace is Gown-specific. Compare the first invalid use in MIR order and retain a reachable move as the cause. See [the path examples](memory-model.md#tracing-a-vacant-element).

## Selector and slice origins

Go's [expression analysis](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/escape/expr.go#L68-L100) follows selectors, indexes and slices back to their source. Gown uses that distinction for a [nested view](memory-model.md#nested-views-of-a-field). The returned offset belongs to a buffer. Keep its enclosing record field when checking overlap. Preserve the separate [view extent](../compiler/gownc/src/borrowck/view_bounds.rs) used for bounds and lifetime checks.

## Allocation and failed growth

[Go mallocgc](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/malloc.go#L1067-L1080) treats zero size separately and [newarray](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/malloc.go#L2183-L2192) checks the allocation size before allocating. [Gown's existing buffer operations](../compiler/gownc/src/llvm/buffer.ll) retain the zero descriptor and conservative growth bound. Gown explicitly releases the transferred allocation after a failed resize. The cleanup path is specific to its ownership model. No Go allocator or garbage collector is linked.

## Scheduling and stack retirement

In Go 1.27.5, [findRunnable](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/proc.go#L3454-L3465) checks for competing runnable work and [goexit0](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/proc.go#L4506-L4524) switches away from the completed goroutine before retiring it. Gown keeps pinned FIFO queues and yields on pending socket operations. [The loopback case](../tests/scheduler/socket.gown) tests those two observable properties. It makes no scheduling guarantee for an infinite loop without a suspension point. Gown frees the task stack after returning to the scheduler, without Go's goroutine cache.

## Nested worker captures

[Go 1.27.5 flowClosure](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/escape/escape.go#L254-L279) associates each free use with its canonical enclosing variable and chooses a capture mode. The [Gown walker](../compiler/gownc/src/sema/tasks.rs) propagates free names through both direct and group launches. The binding type decides whether to copy a scalar, retain a handle, move an owner or reject a stack loan. Enclosing lexical declarations still hide outer variables. The parser preserves its nesting limit across launches.

## Selection, cancellation and cleanup

The tagged [select regression](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/test/chan/select.go) calls two send expressions on every selection, including disabled arms and the final default. The [Gown version](../tests/pass/select-evaluation.gown) preserves the ten evaluations and adds an order check and one owned byte per expression. [select.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/select.go) separates the readiness poll, wait registration and removal of losing registrations. [Gown lowering](../compiler/gownc/src/sema/select.rs) reserves named send sources and discards losing temporaries. The [pool test](../tests/scheduler/select-cancel.gown) observes all waiters before closing the gate and checks the cancellation result after wakeup.

## Channel handoff and queued ownership

[Go 1.27.5 sending](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/chan.go#L228-L252) distinguishes a waiting receiver from an available queue slot. [Receiving](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/chan.go#L602-L636) clears a consumed slot. Exercise both paths with the Gown [synchronous](../examples/channel-transfer.gown) and [buffered](../tests/pass/channel-buffered.gown) programs. A channel carries a moved descriptor and a cleanup obligation in place of a shared garbage-collected pointer. [The transfer checker](../compiler/gownc/src/sema/channels.rs) retains the borrow origin even for an explicit dereference.

## Binding receivers

The [tagged method-value branch](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/call.go#L920) distinguishes a bound receiver from a method expression. [Gown](../compiler/gownc/src/sema/methods.rs) binds borrowed receivers to their original storage. It moves an owned value receiver at binding time. A local synchronous callback can carry a receiver borrow through checked calls. The existing [projection checker](../compiler/gownc/src/sema/interfaces.rs) also requires the original method permissions when narrowing an interface.

## Generic methods on concrete records

The [Go 1.27.5 call checker](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/call.go) resolves method selectors before argument inference. [Gown specialization](../compiler/gownc/src/sema/packages.rs) keys the finite set of instances by the receiver identity and method name. The [call checker](../compiler/gownc/src/sema/mod.rs) preserves evaluation order, accounts for the receiver when matching callbacks and checks explicit and inferred calls against the same constraint. [Cases](../compiler/gownc/tests/generic_methods.rs) adapt `src/internal/types/testdata/spec/methods.go` and add exclusive receiver and package checks. General interface constraints and arbitrary expression receivers are outside this subset.

## Promoted keys in struct literals

The `go1.27.5` [struct literal checker](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/literals.go#L159-L209) resolves a key to an index path and detects overlaps as each path is inserted. [Gown](../compiler/gownc/src/sema/literals.rs) searches each depth in order, reserves storage by parent slot and field index and reports both source positions on a collision. Gown uses embedded values with a complete earlier layout. It never follows a pointer to initialize a field. [Tests](../compiler/gownc/tests/promoted.rs) adapt the tagged `src/internal/types/testdata/spec/structLits.go` examples and add visibility, ambiguity and move-order cases.

## Decimal digits and statement boundaries

At `go1.27.5`, [scanner.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/syntax/scanner.go) tracks `nlsemi` and validates separators in digit sequences. The [lexer](../compiler/gownc/src/frontend/lexer.rs) applies the keyword rule to Gown tokens, checks each decimal run at its original byte position, then removes separators for numeric conversion. Gown keeps decimal interpretation for leading zeros and continues across a newline after `mut`. [Regression cases](../compiler/gownc/tests/scanner.rs) adapt the tagged `scanner_test.go` examples to these rules. [The precedence example](../tests/pass/go-tokens.gown) checks multiplication, shifts and bit clearing at the same precedence with left association.

## Native field offsets

The [ABI pass](../compiler/gownc/src/sema/abi.rs) adapts [Go field placement](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types/size.go#L165-L181) and [trailing alignment](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types/size.go#L485-L541) for nonempty records composed of integers and earlier native records. The [Go queries](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unsafe/unsafe.go#L184-L219) inform the names. Gown limits operands to a named object or direct field, returns `int` and omits managed references, zero-size fields and special atomic alignment. The file retains the Go copyright notice and references the bundled license and patent grant.

## Checked address conversion

[Go's conversion pass](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/walk/convert.go#L20-L31) distinguishes address arithmetic from ordinary conversions. [Go Add](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unsafe/unsafe.go#L218-L227) uses bytes. [Gown](../compiler/gownc/src/sema/abi.rs) keeps the original variable, requires exact element alignment and compares the quotient with the element count before forming a typed address. This avoids adding a potentially overflowing byte displacement. Integer-to-pointer conversion remains unavailable.

## Raw access to integer storage

The [Go Pointer contract](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unsafe/unsafe.go#L21-L62) distinguishes a pointer with an origin from an integer holding an address. Gown retains the original identifier and access mode at the conversion site. It requires an immediate dereference in the same function's `unsafe` block and never materializes an untracked address. The source syntax and checks are specific to Gown.

## Deferred cleanup order

[Go's statement walker](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/walk/stmt.go#L106-L125) distinguishes calls that can be registered repeatedly in a loop. [Gown](../compiler/gownc/src/sema/defer.rs) replays outer registrations in reverse order, drains the [nested queue](../compiler/gownc/src/sema/defer/queue.rs) between them and checks that deferred reads outlive no owner. The [move checker](../compiler/gownc/src/borrowck/moves.rs) uses the receiver consumed by field release to distinguish a previous cleanup from an ordinary move. This is an independent ownership check.

## Borrowed result flow

[Go's escape analysis](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/escape/call.go#L59-L69) connects callee results to the calling expression. [Gown's view lowering](../compiler/gownc/src/sema/views.rs) follows result bindings in reverse to the one borrowed parameter. A view cannot extend the owner's lifetime by moving it to the heap. This is a Gown implementation of the origin check. No Go source text is copied here.

## Current source identity

The [pinned VERSION file](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/VERSION) includes build metadata on a second line. Gown stores the first line alone without a terminator in [VERSION](../VERSION). The [compiler driver](../cmd/gown/src/distribution.rs) embeds this value. The [release tools](../scripts/release_id.py) check the spelling and [source verification](../scripts/go_source.py) compares the exact ID with the tag, manifest and official tree. Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) with every distribution.

The current [Go version command](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/go/internal/version/version.go#L65-L94) reads the tool version when called without files. Gown follows the Go version line including operating system and architecture. The [driver](../cmd/gown/src/cli.rs) adapts the help templates, flag errors and status codes. Binary inspection, build information flags and Go module metadata are outside this command. The [desktop checks](../tests/desktop.py) exercise the output and a rejected extra argument. The [installed consumers](testing.md#installed-consumers) test the release compiler independently of a source checkout.

## Release identity in go1.0.1

This is historical provenance for the CLI. The earlier port took its seven-byte identifier from [golang/go at 2fffba7](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/VERSION). Preserve the original [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS) with that code. The original [findgoversion](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/dist/build.c) reads the distribution file first.

[runVersion](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/version.go) supplies the no-argument rule and output format in the [CLI](../cmd/gown/src/main.rs). Substitute the tool name and use the embedded value. Check both the normal command and an extra argument in the [desktop suite](../tests/desktop.py). Keep Gown's existing short options and validate the installation separately in [clean extraction tests](../tests/installed.py).

## Template execution in go1.0.1

Adapt [New and Parse](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/template.go) and the [lexer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/parse/lex.go) into the [template parser](../src/text/template/parse.gown). A compact sequence of token kinds and offsets refers to a single owned source. `Parse` mutates its exclusive receiver and returns an error. There is no second owner aliasing the template.

The [interpreter](../src/text/template/exec.gown) follows [evalPipeline](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec.go#L291-L310) and [evalCall](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec.go#L456-L505). Preserve the type of an upstream result through the next command, count it as the final argument and validate it before dispatch. The available formatter takes a string followed by integers. This specialized signature exercises the element-type check without keeping a reflected function value alive. Compare [the original tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec_test.go#L469-L475) with the [adapted tests](testing.md#go-101-template-execution). The built-ins cover both forms of mismatch. User-registered functions remain open.

## Template HTML escaping in go1.0.1

The [writer path](../src/text/template/funcs.gown) follows [HTMLEscape](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/funcs.go#L247-L295), including empty writes before adjacent replacements and the final write. A five-byte scratch buffer holds one entity while the writer borrows it. `HTMLEscapeString` uses [html.EscapeString](../src/html/escape.gown) to return an independent owner. The [quoted script](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec_test.go#L363-L367) tests the helper directly. See the [license](../upstream/go1.0.1/LICENSE) and [patent notice](../upstream/go1.0.1/PATENTS).

The change to `htmlApos` in this tag only explains the existing numeric reference. The change to [evalCall](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/text/template/exec.go#L491-L503) concerns an argument arriving from an earlier pipeline command. Track it independently from [HTML escaping](testing.md#go-101-template-escaping).

## Scalar reflection in go1.0.1

Follow [TypeOf](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/type.go#L942-L947) and [DeepEqual](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/deepequal.go#L125-L140), including the nil checks before value comparison. [Gown lowering](../compiler/gownc/src/sema/reflect.rs) records an opaque type identity for each supported scalar. The [Kind values](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/type.go#L190-L220) distinguish these types after Gown aliases are resolved. Type zero represents nil. Named types and composites need identities beyond a simple kind.

The compiler evaluates the operands before resolving the result. Gown can use the known type and the existing string comparison without unpacking a Go interface or exposing a runtime pointer. See the [upstream equality cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/all_test.go#L639-L670), [nil type query](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/reflect/all_test.go#L701-L703), [Gown cases](testing.md#go-101-scalar-reflection), [license](../upstream/go1.0.1/LICENSE) and [patent notice](../upstream/go1.0.1/PATENTS).

## Server certificate selection in go1.0.1

[The internal selector](../src/crypto/tls/selection.gown) adapts [getCertificateForName](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/crypto/tls/common.go) and [the server's selection order](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/crypto/tls/handshake_server.go). [The SNI regression](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/crypto/tls/handshake_server_test.go) supplies the name `snitest.com`. See the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS).

Borrow a name-to-slot map and one status response buffer per configured certificate. An empty buffer means no staple. Select one index before deciding whether to send a response. The transport must use that same configuration and index for the certificate chain, associated key operations and any stapled response. Reject a missing certificate list or an invalid selected index before sending anything.

The caller supplies a parsed [ASCII DNS name](https://www.rfc-editor.org/rfc/rfc6066.html#section-3) with internationalized labels already encoded. The helper folds ASCII case, strips trailing dots as the tagged code does and bounds the remaining input to 253 bytes. Label validation and X.509 checks belong to the provider. Progressive wildcard lookup reproduces the historical dispatch rule. It cannot authenticate a peer. The test uses an explicit package mapping and opaque bytes. No public TLS import, certificate parser, handshake, key operation or network access is involved.

## Unicode 17 and UTF-8 in go1.27.5

The [generator](../scripts/unicode_tables.py) reads the [pinned Go tables](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unicode/tables.go), verifies the version and White_Space, and copies all ten sets of range triples, 336 case ranges and 94 exceptional folds. Run `python3 -B scripts/go_source.py --mirror target/go --write` to refresh the port. Omit `--write` to compare. Preserve [LICENSE](../src/slices/LICENSE) and [PATENTS](../src/slices/PATENTS).

[UTF-8 decoding](../src/unicode/utf8/utf8.gown) adapts Go's [lead classes and second-byte bounds](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unicode/utf8/utf8.go#L99-L128) and [boundary pairs](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unicode/utf8/utf8_test.go#L50-L69). Gown uses integer code points, exclusive destination loans and checked UTF-8 for strings. Invalid prefixes consume one byte. Byte buffers preserve NUL and malformed input.

## White space in go1.27.5

Keep all 25 scalars in sync across the [public predicate](../src/unicode/letter.gown), [byte decoder](../src/internal/space.gown), [bounds analysis](../compiler/gownc/src/borrowck/limits.rs) and [tests](../tests/trim.py). U+180E now stays in both trimmed text and PEM headers. It cannot separate MIME parameters.

## White space in go1.0.1

The archived [Go 1.0.1 table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/tables.go) included U+180E and 25 other characters. The [active table](#white-space-in-go1275) supersedes it.

## Splitting and joining bytes in go1.0.1

[The byte package](../src/bytes/split.gown) adapts [the tagged scanners](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go) and the existing [string split](../src/strings/split.gown). Preserve the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Keep each field in its own buffer and cap the initial reservation by the actual number of matches. Predicate splitting records transitions in one pass so the callback runs once per code point. Preserve malformed bytes when splitting with an empty separator. The join borrows each element and returns fresh storage. Check the separator product and each length addition before allocation in both packages.

## Searching and trimming bytes in go1.0.1

[Byte searches](../src/bytes/search.gown) adapt [bytes.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go) using the same loop structure as the earlier [string port](../src/strings/search.gown). Keep the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Decode in the requested direction. `IndexRune` compares the full input integer with each decoded value. A malformed byte decodes to `RuneError` and preserves its original offset. `Runes` uses the current integer representation. A predicate leaves a single input buffer as the origin of the returned view. A borrowed cutset adds a second input, so the cutset functions return owned copies. Empty results remain safe to borrow.

## Repetition and replacement in go1.0.1

Use [strings.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [bytes.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go) with the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). The [string](../src/strings/replace.gown) and [byte](../src/bytes/replace.gown) implementations retain the original non-overlapping traversal and limit, including insertion at successive decoded boundaries. Copy unchanged inputs for independent ownership. [Check lengths](../src/internal/size.gown) before multiplication against the Gown allocation limit. [Static predictions](../compiler/gownc/src/borrowck/limits/sequences.rs) use the same count model and wide signed products. No transformed payload is materialized by the compiler.

## Byte count boundaries in go1.0.1

For empty patterns, [Count](../src/bytes/bytes.gown) now calls [RuneCount](../src/unicode/utf8/utf8.gown) as in [bytes.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go). [Static counting](../compiler/gownc/src/borrowck/search.rs) matches the [tagged decoder](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/utf8/utf8.go), including its original upper bound. Keep the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). This change affects byte arrays with legacy encodings. The stricter rules for constructing Gown strings stay in force.

## Word boundaries and byte mapping in go1.0.1

Adapt [strings.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [bytes.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go) with their [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). [Word boundaries](../src/internal/word.gown) preserve the original handling of non-ASCII punctuation. The [text](../src/strings/case.gown) and [byte](../src/bytes/case.gown) loops remember the preceding input directly. This preserves the ordered state of the original closure. Byte mapping sizes the encoded replacement before writing out-of-range results. The byte path preserves NUL and encodes a surrogate result as U+FFFD. Each path produces independent storage.

## Simple case folding in go1.0.1

[SimpleFold](../src/unicode/letter.gown) uses [letter.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter.go) and the 94 special pairs in [tables.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unicode/tables.go). A switch represents the small table in Gown. Other code points use lower and upper mappings. [The common comparison](../src/internal/fold.gown) adapts [strings.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [bytes.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/bytes.go). Use two independent byte offsets so different encodings of equivalent characters stay aligned. Decode borrowed [text](../src/strings/case.gown) and [bytes](../src/bytes/bytes.gown) separately. Keep the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS).

## Unicode character predicates in go1.0.1

[The Gown predicates](../src/unicode/graphic.gown) adapt [graphic.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/graphic.go), [digit.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/digit.go) and [letter.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter.go). Preserve the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). The [shared tables](../compiler/gownc/src/unicode.rs) contain 1,892 ranges from [tables.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unicode/tables.go). The compiler derives private start and end offsets and [emits a checked reader](../compiler/gownc/src/llvm/unicode.rs) in the same order. Gown searches by inclusive endpoints and checks the stride. Latin-1 follows the same path, with the upstream property bits as an independent test. User-defined range tables and the exported category maps remain separate work.

## Unicode case mapping in go1.0.1

[The Gown functions](../src/unicode/letter.gown) adapt [the simple case algorithm](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter.go). The [read-only table](../compiler/gownc/src/llvm/unicode.ll) contains every row of [_CaseRanges](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unicode/tables.go). Check the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Use integer code points in the current scalar representation. Gown performs the binary search and computes paired offsets relative to the start of the range. The private LLVM reader bounds both indices and sign-extends each 32-bit value. The package needs no allocator and does not consult a host locale. Locale-specific cases and multi-character mappings are separate operations.

## Mapping strings in go1.0.1

[The mapping loop](../src/strings/case.gown) uses the tagged [Map and case wrappers](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go). Check the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Copy the unchanged prefix at the first change, grow the output as required and invoke the callback once per input code point. Preserve the drop behavior for negative callback results. Encode U+FFFD for zero, surrogate values and values outside the Unicode range. The upstream identity test shares its storage. Gown gives the caller a separate owner so the result survives source replacement.

Use the same lowercasing for the server name lookup after its ASCII check. Preserve the different [Unix](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_unix.go) and [Windows](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_windows.go) prefix checks in [filepath](../src/path/filepath/path.gown).

## Code point searches in go1.0.1

[The search and trim operations](../src/strings/search.gown) follow [strings.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go) and [the tagged test tables](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go). See the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Advance and retreat by UTF-8 widths. Keep byte indices and the tagged conversion to a byte when the integer passed to `IndexRune` is below 128. The predicate searches preserve the tagged truth inversion used by trimming. `FieldsFunc` appends a new owner at each boundary and evaluates the predicate once per input character. A predicate trim can return a view with one borrowed origin. Cutset forms have two borrowed strings and return an independent owner. The source's invalid byte strings remain byte-slice inputs in Gown.

## String splitting in go1.0.1

[Splitting and joining](../src/strings/split.gown) adapts [explode, genSplit, Fields and Join](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings.go). The [native cases](../tests/pass/go-split.gown) use the [four upstream tables](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/strings_test.go#L170-L295) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Copy pieces into independent UTF-8 owners. Bound capacity by the actual number of matches. Join reads each piece under a shared loan, including the single-element case. The tagged TLS selector uses both operations on server names.

## String operators in go1.0.1

Adapt [concatstring and cmpstring](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/runtime/string.goc#L142-L192) in [LLVM](../compiler/gownc/src/llvm/string.ll). Sum the lengths with an overflow check, reserve a trailing zero for a nonempty string and copy each input in order. The empty result uses a zero descriptor. Compare bytes as unsigned values through the common prefix, then compare lengths. The [lowering](../compiler/gownc/src/sema/text.rs) combines two operands at a time. A chain can allocate intermediate owners. The [test program](../tests/pass/go-string-ops.gown) adapts [Ken's string examples](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/ken/string.go) with explicit clones when a source is reused after assignment. See the [license](../upstream/go1.0.1/LICENSE) and [patent notice](../upstream/go1.0.1/PATENTS).

## String results in go1.0.1

Follow [Go 1 byte-wise comparison](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/doc/go_spec.html#L3047) and the [string comparison lowering](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/walk.c#L1005-L1045). Gown reuses its existing [length and byte comparison](../compiler/gownc/src/llvm/string.ll) and [checks temporary ownership](memory-model.md#strings-returned-to-a-comparison) before LLVM emission. Use the same input lifetime for ordered comparisons.

## Compound assignment in go1.0.1

The [scanner](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/go/scanner/scanner.go) selects a complete assignment token before a shorter operator. The [parser](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/go.y) lowers compound assignment, increment and decrement through `OASOP`. The [Gown parser](../compiler/gownc/src/frontend/mod.rs) shares its arithmetic operator table with the formatter and builds one update node. The [type checker](../compiler/gownc/src/sema/mod.rs) holds the evaluated destination across the read, calculation and write. This preserves one move of an owned key. The existing shift, arithmetic and access checks apply at both compiler entry points.

The [native cases](../tests/pass/go-assign.gown) adapt [bug317](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/fixedbugs/bug317.go) and [the operator cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/named.go) to Gown's integer buffers and borrowed inputs. Use [the upstream license](../upstream/go1.0.1/LICENSE) and [patent notice](../upstream/go1.0.1/PATENTS). Named numeric types remain open.

## Go 1.27.5 data boundaries

Compare [the December patch](https://go.dev/doc/devel/release#go1.27.0) with [go1.27.4](https://github.com/golang/go/compare/go1.27.4...go1.27.5). Gown's record decoder already stops at its first failure and only installs a fully checked value. The [Go repeated-error test](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/json/v2_decode_test.go) informs [the regression](../tests/structured.py). Gown checks both an unknown long key and a partially built nested record. The allocator budget measures requests from Gown including resizes. Go's dynamic object model, pointer cycles and indentation APIs remain outside this comparison.

[The disposition reader](../src/mime/multipart/disposition.gown) adapts [ParseParams](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/mediatype/mediatype.go#L52-L94) and [multipart](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/mime/multipart/multipart.go). The two packages share the [token scanner](../src/internal/mime-token.gown). General `mime.ParseMediaType` retains its earlier continuation support. The part accessors select only the ordinary name, ordinary filename and one extended filename. They re-read the owned header and return independent strings. They use Gown's validated text conversion, preserve literal plus signs and apply the host's `filepath.Base`. Preserve [LICENSE](../src/slices/LICENSE) and [PATENTS](../src/slices/PATENTS).

## Multipart boundaries in go1.0.1

The [multipart reader](../src/mime/multipart/multipart.gown) follows [NextPart and the tagged delimiter checks](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/multipart/multipart.go#L179-L274). A final closing marker must match exactly. A missing newline after this marker still gives `io.EOF`. A normal delimiter must include a newline. The first delimiter selects CRLF or LF. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

The [nested test](../tests/pass/go-multipart.gown) uses [TestNested](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/multipart/multipart_test.go#L382-L430) and the [nested MIME fixture](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/multipart/testdata/nested-mime). Keep the boundary lines, folded headers and inner texts. Substitute a small attachment payload and feed the source in seven-byte chunks. Gown borrows the input only during construction and returns independent part owners. This buffers the full input and copies each returned part. Lazy reads, canonical header maps, form handling and multipart writing remain open.

## File errors in go1.0.1

[Portable errors and predicates](../src/os/file.gown) follow [error.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/os/error.go). [Unix classification](../compiler/gownc/src/llvm/file-error-posix.ll) uses [the POSIX comparisons](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/os/error_posix.go). [Windows classification](../compiler/gownc/src/llvm/file-error-windows.ll) uses [the access denial change](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/os/error_windows.go#L25-L30) and [system codes](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/syscall/ztypes_windows.go#L8-L20). See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

[Classify the failed stream open](../compiler/gownc/src/llvm/file.ll) before releasing path storage. Keep a static cause, so an error can outlive the borrowed path. On Windows clear stale system status before the call and read [the native cause](https://learn.microsoft.com/en-us/cpp/c-runtime-src/reference/get-doserrno?view=msvc-170) to distinguish access denial from sharing violations. Use the CRT code if no system cause was recorded. Keep Gown's existing `file not found` text. General `PathError` and `SyscallError` records remain open.

## Time parsing and formatting in go1.0.1

The [layout reader](../src/time/layout.gown), [parser](../src/time/parse.gown) and [formatter](../src/time/format.gown) follow the [tagged implementation](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/format.go). Advance indices into borrowed strings and construct an owned result. Preserve [the two-byte minimum after seconds](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/format.go#L716-L735), the year cutoff at 69, space folding and fixed-width zero fields. The tagged parser consumes explicit fractions with zeros. Nines are useful for formatting. The short `-07` offset token is consumed on input. Use `-0700` or `-07:00` on output.

The [native program](../tests/pass/go-time-format.gown) adapts all 17 [format rows](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L222-L241) and 25 [parse rows](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L296-L326). Use an explicit offset and name to reproduce the Pacific sample on every host. Gown currently returns static error descriptions. Go's structured `ParseError`, its dynamic messages and full named-zone lookup remain open. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Calendar and zones in go1.0.1

[Calendar extraction](../src/time/calendar.gown) follows the [year cycles and day offsets](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L612-L701) and [clock arithmetic](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L345-L380). Use floor division for dates before year 1. [UTC tests](../tests/pass/go-calendar.gown) include all six [Go fixtures](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L49-L56). Month and weekday currently share Gown's signed integer representation.

[Zone selection](../src/time/zone.gown) uses the [Windows standard interval, transition dates and Pacific example](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/zoneinfo_windows.go#L20-L143). Compute the two boundaries for the requested year. A zero standard month covers every instant with the base offset alone. Copy up to seven capital letters from the Windows name or seven printable ASCII bytes from a Unix abbreviation. A longer name becomes empty. The offset remains available. Named location files and historical Windows rule changes remain open. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Unix time in go1.0.1

[Calendar methods](../src/time/time.gown) follow the [Go time representation and comparisons](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L34-L69), [epoch](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L230-L239), [Unix methods](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L759-L771) and [normalization](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L865-L880). The [clock adapter](../compiler/gownc/src/llvm/time.ll) implements [Time.Add](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time.go#L559-L584) for both user calls and overdue timer delivery. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

The [current clock rules](#timestamp-arithmetic-in-go1275) update this historical baseline. Values from `Now` and `After` include monotonic readings. Ordinary time arithmetic uses whole seconds and a normalized fraction. Fixed-size values carry their location without pointers. A local marker distinguishes the default from UTC. See the [host zone checks](testing.md#go-101-calendar-and-zones) for offset and abbreviation lookup. [The native program](../tests/pass/go-time.gown) adapts [Unix round trips](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L93-L187) and [addition to the next second](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/time_test.go#L723-L732).

## Time layouts in go1.0.1

[Layout registration](../compiler/gownc/src/sema/services.rs) and the [native cases](../tests/pass/go-time-layouts.gown) use the [complete public layout table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/time/format.go#L40-L57). Preserve the spacing, the number of fractional digits and both corrected colons. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

[Resolve the import](../compiler/gownc/src/sema/constants.rs) before looking up a layout. Use the existing string literal rules for a shared argument, an owned copy or a map key. Reject writes at the source location and point back to the import. Keep the calendar and zone checks separate from the layout table.

## SQL execution in go1.0.1

The [command adapter](../compiler/gownc/src/llvm/sql.ll) follows the early return in [DB.Exec](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/database/sql/sql.go#L328-L343). The [conversion code](../compiler/gownc/src/sema/services.rs) follows [subsetTypeArgs](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/database/sql/convert.go#L20-L30) and the integer cases in [DefaultParameterConverter](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/database/sql/driver/types.go). Record the one-based argument position and preserve the first failure. No callback can receive an invalid argument. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

The existing Gown test harness now accepts a second typed callback for commands. The [test](../tests/pass/sql-exec.gown) exercises the same query path after a command. The command borrows a signed integer slice and returns an ID and a row count. A failed result retains its error where Go would return a nil interface. Other argument classes, custom converters, connections, prepared statements and retries remain open.

## ASN.1 lengths in go1.0.1

The [Gown implementation](../src/encoding/asn1/asn1.gown) follows [parseBase128Int and parseTagAndLength](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/asn1/asn1.go#L352-L409) and [marshalInt64 and int64Length](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/asn1/marshal.go#L99-L125). Before consuming another length octet, reject a prefix at or above `1 << 23`. Keep the patched signed 31-bit length limit across hosts. A leading zero in the long form is an error. The upstream table still accepts `81 01` for length one. Preserve that case.

Use a signed destination and a byte count in place of reflection and a borrowed remainder. Write to the destination only after validating every input byte. Signed decoding starts with sign extension, which keeps the 64-bit minimum representable. Preserve the structural and syntax error prefixes. The tag mismatch text omits Go's reflection metadata. Typed errors, other ASN.1 types and field parameters remain open. The [header test](../src/encoding/asn1/asn1_test.gown) adapts the [entire tagged table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/asn1/asn1_test.go#L272-L292). See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## PEM blocks in go1.0.1

The [Gown reader and writer](../src/encoding/pem/pem.gown) adapt the tagged [getLine, Decode, Encode and lineBreaker](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/pem/pem.go). Keep the next byte position independent of the trimmed end. Strip CR only before LF and discard trailing spaces and tabs. A rejected block resumes scanning without recursion. Every nonempty line step advances, including a final whitespace-only line.

The reader borrows the input, validates UTF-8 and NUL constraints on labels and header text, then decodes binary content with the existing [Base64 implementation](../src/encoding/base64/base64.gown). Return the owned block fields separately with a consumed byte count. Pointer results, a record owning a map and a mixed owned and borrowed result list are outside this implementation. `Encode` builds the complete output before one writer call. It propagates a failed write or reports a short one. Header iteration order is unspecified. The closing prefix follows this tag, including its treatment of the label. Empty payloads emitted by the writer round-trip as empty buffers.

The [native cases](../tests/pass/go-pem.gown) use inert bytes in place of the [upstream fixtures](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/pem/pem_test.go). See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## MIME headers in go1.0.1

[Extension lookup](../src/mime/type.gown) and its [nine entries](../tests/pass/go-mime.gown) preserve the case-sensitive built-in table in [type.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/type.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). There is no mutable registry yet. Reading a host MIME database and registering new mappings require separate platform and synchronization work.

The [media type port](../src/mime/mediatype.gown) follows the tagged [grammar](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/grammar.go) and [parser](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/mediatype.go). Return the original error with empty results even when checking the first token or subtype. Go's nil map becomes an owned zero map in Gown. Map insertion takes the key and value. Losing a partial parse drops all of its storage.

[Extended parameters](../src/mime/continuation.gown) keep a flat table of numbered sections and a separate set of base names. This preserves the lookup order without aliasing a writable nested map. Validate UTF-8 after joining sections so one character may span several sections. Share [hex decoding](../src/internal/unhex.gown) with URL queries. A literal plus sign stays a plus in a MIME parameter.

The [tagged tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/mime/mediatype_test.go) cover token errors, quoted text, RFC 2231, duplicate names and serialization. The formatter accepts ASCII parameter values. Keep extension lookup and multipart handling separate. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Flag declarations in go1.0.1

[FlagSet](../src/flag/flag.gown) adapts the [declarations and parse loop](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/flag/flag.go) and [testParse](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/flag/flag_test.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). The first patch corrects pointer and value examples. Use a typed name with a fresh shared borrow for each read. The set owns copies of declared names, usage, defaults and current values. Parsing consumes the argument slice and preserves its unparsed suffix. Registration currently copies the existing columns. Parsing invalid booleans returns an error and leaves the previous value intact. Use explicit error returns for help and duplicate declarations. Pointer destinations, global flags, exit policies, custom values and additional numeric kinds remain open.

## Integer conversion in go1.27.5

[The integer routines](../src/strconv/parse.gown) use the current [parser](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/atoi.go) and [formatter](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/itoa.go) with the bundled [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). Track separator placement while parsing and defer separator errors until after digit and overflow checks. Clamp unsigned overflow to the requested width. Preserve the range error even if a one-bit negative result has the same magnitude as its clamped limit. Gown represents the four parse causes as named error identities. Its existing `Atoi` diagnostics stay separate.

For formatting, fill 65 ASCII bytes backwards using the general quotient and remainder path for every base. Convert the initialized suffix into an independent string. Compute the unsigned magnitude of the signed minimum without overflowing a signed negation. An unsupported formatting base returns an empty string, as with Gown's `FormatFloat`. The upstream formatter panics instead.

## Integer and boolean parsing in go1.0.1

[Value parsing](../src/strconv/parse.gown) adapts [atoi.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/atoi.go) and [atob.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/atob.go). The [fixture](../tests/pass/go-parse-values.gown) uses the [integer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/atoi_test.go) and [boolean](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/atob_test.go) tables under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). These are the scalar parsers behind the tagged flag values. Bound widths before shifting, keep the unsigned range signal separate from syntax failure and return Gown errors. The structured `NumError` fields remain open. Keep the existing `Atoi` decimal diagnostics.

## Signed integer formatting in go1.0.1

The [formatter](../src/fmt/format.gown) uses [format.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/fmt/format.go) for scratch storage, integer digits, signs, padding and prefixes. The [printing loop](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/fmt/print.go#L995) supplies flag parsing, width and precision, operand order and diagnostic text. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

The patch increases the scratch array from 64 to 65 bytes. The [new test](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/fmt/fmt_test.go#L465) exercises every byte. Gown keeps a nonpositive magnitude until division ends. The minimum value always fits. Larger padding goes straight to the destination. Check field sizes before multiplication or negation, bound padding to one million per field and treat an unfinished precision as a missing verb. Preserve whole UTF-8 code points in malformed formats. The final byte-to-text conversion is private to the bundled implementation.

The public calls use signed integer arguments, the declared [variadic ownership rules](language.md#function-arguments) and the original Go flag spellings. Retain the existing `fmt.Errorf` signature. Track the other Go argument classes, printing to writers and scanning in the [inventory](go1-baseline.md#inherited-package-review).

## Variadic calls in go1.0.1

The [parameter parser](../compiler/gownc/src/frontend/mod.rs) adapts [tryVarType](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/go/parser/parser.go). The [call checker](../compiler/gownc/src/sema/mod.rs) follows [ascompatte](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/walk.c#L1467-L1492) for the last argument. Go can pass a slice descriptor with other references still active. Gown moves the original owner on expansion. The ordinary buffer constructor evaluates all remaining expressions when packing a new slice. An empty tail provides an empty owner. The MIR and ABI use the same buffer parameter for either form.

The [example](../examples/variadic.gown) adapts the integer summation and forwarding cases in [test/ddd.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/ddd.go). See the [license](../upstream/go1.0.1/LICENSE), [patent grant](../upstream/go1.0.1/PATENTS) and [coverage limits](language.md#function-arguments). This inherited feature supports the signed integer formatting patch. Other element types and callable forms remain open.

## JSON field names in go1.0.1

The [encoder change](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/json/encode.go#L414) expands the punctuation accepted by `isValidTag`. [Parsing a field](../compiler/gownc/src/frontend/mod.rs) applies that test before generating any adapter. Gown reports malformed explicit tags at compile time. The Go encoder falls back to the field name. The [existing adapter](../compiler/gownc/src/sema/json.rs) already sends both tags and values through [quote](../src/encoding/json/encode.gown).

The [range lookup](../compiler/gownc/src/frontend/unicode.rs) adapts [letter.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/unicode/letter.go) and reads [shared data](../compiler/gownc/src/unicode.rs) with the 647 letter and 72 decimal digit triples from [tables.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/unicode/tables.go) in their original order. Combine the 16-bit and 32-bit arrays within each category and preserve the stride. This pins character membership to Unicode 17.0.0 across Rust versions. The [Go notices](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS) accompany the port.

The [record case](../tests/data/json/tagkeys.gown) adapts [TestStructTagObjectKey](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/json/tagkey_test.go). Gown also needs [typed error paths](../compiler/gownc/src/llvm/issues.rs). Split the private error descriptor at the first and last separators so a key containing a vertical bar survives a failed transaction.

## Nested capture flow in go1.0.1

[escfunc, esc and flow](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/esc.c) analyze a closure independently and follow parameter references to the original binding. The [regressions](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/escape2.go) include a captured reference sent across a channel in foo125, a nested reference in foo129 and an asynchronous escape in foo132.

Gown's [capture walk](../compiler/gownc/src/sema/tasks.rs) follows the same value flow at each launch. [Gown ownership](memory-model.md#nested-worker-captures) transfers an available owner in a task packet and rejects an escaping borrow. No implicit heap promotion extends a loan. [Compiler cases](../compiler/gownc/tests/closures.rs) check original and intermediate bindings, parameter shadowing and callbacks. The adapted cases cover directly launched children. General function values and synchronous closures still need separate baseline review. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## HTML and query escaping in go1.0.1

[escape and EscapeString](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/html/escape.go#L202) supply the [HTML implementation](../src/html/escape.gown). Keep the five replacements and scan to the first affected byte. The input is borrowed. The unchanged path explicitly copies it into the owned result. The other path uses a byte buffer in place of Go's writer.

[shouldEscape, escape and unescape](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/url/url.go#L67) supply [query component encoding](../src/net/url/url.gown). The first pass counts replacements or checks percent syntax. The second fills a pre-sized output buffer. The [existing UTF-8 validator](../src/internal/utf8.gown) checks the decoded buffer before promotion to text. The borrowed input survives success and failure. Gown reports malformed escapes through a static error. Go's typed EscapeError with the offending bytes, other URL modes and HTML unescaping remain open.

[Sixteen Go cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/url/url_test.go#L308) retain the original input, output and error expectations in the [Gown fixture](../tests/pass/go-escape.gown). Include [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS) with the adaptation.

## Hexadecimal conversion in go1.0.1

The current [Go 1.27.5 conversion code](https://github.com/golang/go/blob/go1.27.5/src/encoding/hex/hex.go) supersedes the old decoding behavior. Preserve complete pairs on error for buffers, strings and appends. Gown consumes the append destination and borrows its source. The original dump implementation and its provenance follow.

[The Gown package](../src/encoding/hex/hex.gown) adapts [hex.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/hex/hex.go) with the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Reuse the [shared digit decoder](../src/internal/unhex.gown) and the [existing typed error payload](../compiler/gownc/src/llvm/codec-error.ll). For this codec the payload records the offending byte. [Printed errors](../compiler/gownc/src/llvm/hex-print.ll) follow the original [quoted code point format](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/fmt/format.go). Keep the odd-length cause separate. Render the rows of `Dump` directly into checked owned storage. `InvalidByteError.Error` and direct error printing use the same Gown renderer. Follow the Latin-1 branch of [strconv.IsPrint](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strconv/quote.go). Printing drops its temporary string.

[Streaming output](../src/encoding/hex/dump.gown) follows the same revision of `dumper.Write` and `Close`, including the eight digits of the low 32 offset bits, the gap after column eight and the printable suffix. [The adapter](../compiler/gownc/src/llvm/hex-dumper.ll) holds one exclusive writer reference and 18 bytes inline for the right column. Gown binds the result to a local, like a scanner. Calling `Close` explicitly flushes the tail and leaves the writer open. Gown checks header and short writes, preserves the first failure, makes repeated close safe and rejects writes to a closed stream. The adapter can also supply `io.Writer`. Deferred close remains open.

[Buffer writes](../compiler/gownc/src/llvm/bytes.ll) follow [buffer.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/buffer.go) under the same [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). A short first write gets 64 heap bytes so a move never leaves a pointer into the previous owner. Grow to twice the old capacity plus the write size, then copy once. Unified string and byte descriptors share the write path. Reject overlapping live views. Direct calls preserve known lengths and opaque writer calls invalidate them.

The same [source](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/buffer.go) supplies `NewBuffer`, `NewBufferString`, `Read`, `ReadByte`, `Next` and `UnreadByte`. Keep the original allocation, current offset and last read together. Moving a buffer transfers all three. A nonempty read view points into the allocation, while cleanup always frees the original base. Growth copies the unread suffix into a fresh allocation. The byte constructor moves the owner and the string constructor copies the text. [Length analysis](../compiler/gownc/src/borrowck/limits/byte_buffer.rs) distinguishes the returned prefix from the remaining buffer and forgets values overwritten by a read.

[The buffer helpers](../src/bytes/buffer.gown) adapt `WriteRune`, `ReadRune`, `UnreadRune`, `ReadBytes`, `ReadString` and `String` from the same pinned source. Reuse [Go's UTF-8 codec](../src/unicode/utf8/utf8.gown), its fast path for integer values below 128 and a four-byte temporary. Reverse decoding inspects only the consumed prefix. As in go1.0.1, `ReadBytes` advances the offset without changing the previous read flag. Gown requires [valid NUL-free UTF-8](../src/internal/utf8.gown) before copying text. A failed `ReadString` conversion takes priority over EOF. Invalid `String` requests fail compilation when proven or trap at runtime. Raw byte output remains exact.

`ReadFrom` and `WriteTo` adapt [buffer.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/buffer.go). Reclaim consumed space with an overlapping move when it creates a 512-byte window. Otherwise grow once and lend the spare region to the reader. Preserve partial progress with a terminal error. Check impossible counts and bound empty reads as in Gown's `io.CopyBuffer`. Use [one identity per error](../compiler/gownc/src/mir/mod.rs) from [io.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/io/io.go), [pipe.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/io/pipe.go) and `buffer.go` even for nested imports. Keep the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Compare `io.ErrShortWrite` across buffer, hex, PEM and copy paths. Gown has no recoverable allocation panic for `bytes.ErrTooLarge`.

The [length and capacity checker](../compiler/gownc/src/sema/views.rs) follows the expression checks for `OLEN` and `OCAP` in [typecheck.c](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/typecheck.c). [The call counter](../tests/pass/go-length-temp.gown) adapts [const4.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/test/const4.go) to owned slices and a borrowed counter. Evaluate each operand once, including known lengths. Gown binds owned temporaries privately and emits their cleanup after measurement.

[Read-only cursors](../src/internal/reader.gown) adapt [bytes/reader.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/bytes/reader.go) and [strings/reader.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/strings/reader.go). Keep the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). The [native implementation](../compiler/gownc/src/llvm/reader.ll) stores a borrowed descriptor, current byte offset and previous rune offset. Use the pinned 31-bit seek bound even on 64-bit hosts. Preserve the previous rune after a seek, `ReadAt` or unsuccessful read, as this revision does. For text, decode through a byte view at arbitrary offsets to avoid constructing invalid string values. A shared input can back multiple independent mutable positions. Propagate the input lifetime through reborrows and scanner adapters.

## Native file and time behavior

[Go file.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/os/file.go#L936-L954) prioritizes a write error over a close error. [Gown's file adapter](../src/os/file.gown) already implements that rule. The [binary demonstration](testing.md#file-and-collection-demonstration) also checks [Join and ToSlash](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/path/filepath/path.go) with the host separator, and uses [Before](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/time/time.go#L281-L290) for an explicit deadline. Ordinary file reads remain synchronous. A failed open never transfers a live descriptor.

## Current Go stream operations

[ReadAll](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io.go#L709-L751) starts with 512 bytes, switches blocks below one sixteenth free, then grows from 256 by half. [Gown](../src/io/copy.gown) transfers each block to an owner slice and keeps its initialized length separately. The final copy returns independent storage. The full single block transfers directly. Retain valid bytes before errors and bound stalled reads as for `CopyBuffer`. Preserve [LICENSE](../src/slices/LICENSE) and [PATENTS](../src/slices/PATENTS).

The [Go tests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io_test.go) cover exact and early completion. Meeting the requested length suppresses a final error in `CopyN`, `ReadAtLeast` and `ReadFull`. The older stream behavior below records the starting point.

## Stream operations in go1.0.1

[The io package](../src/io/copy.gown) adapts [io.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/io/io.go) and [its tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/io/io_test.go). Retain the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Reuse Gown's checked `CopyBuffer` loop with a shrinking window for `CopyN`. Cap the initial allocation at the requested count. Reject invalid counts and stop after 100 consecutive empty reads. As in this tag, a bounded loop reports an error delivered with a read, while `ReadAtLeast` suppresses EOF when the returned data meets its minimum.

[Call resolution](../compiler/gownc/src/sema/mod.rs) selects concrete buffer transfers in the original destination-first order. The [WriteTo adapter](../compiler/gownc/src/llvm/bytes.ll) preserves argument evaluation order. Direct buffer and HTTP text writes avoid the general byte conversion. Dynamic discovery of optional methods on arbitrary interface values remains open.

`LimitReader` and `TeeReader` adapt the same [source](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/io/io.go). [The reader state](../compiler/gownc/src/llvm/io-reader.ll) holds borrowed interfaces and a remaining count. A [concrete buffer destination](../compiler/gownc/src/llvm/copy-n.ll) gets the limited reader through `ReadFrom`. Report EOF if it finishes successfully below the requested count. The tee preserves an error returned together with input bytes unless its write fails. Gown checks both counts and reports an invalid short write even when the writer omits its error. Direct construction of a public `LimitedReader` record and access to its fields remain open.

The [19 public interface definitions](../compiler/gownc/src/sema/resources.rs) follow the same tagged `io.go`. Flatten embedded method sets into sorted names for projection. `ReadAt` permits a shared receiver, while methods that advance a cursor or change state use exclusive access. Keep byte and rune values as Gown integers. File close consumes its owner and cannot implement a borrowed `Closer`.

[SectionReader](../compiler/gownc/src/llvm/section.ll) stores a borrowed positional reader, a base, length and relative cursor. The [checked read and seek operations](../src/io/copy.gown) validate offsets before addition. Match this tag's clipped positional reads and rejection of seeks past the end. A partial read from the underlying source still propagates its error.

[MultiReader and MultiWriter](../compiler/gownc/src/llvm/multi.ll) originally used the loop and error order from [multi.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/io/multi.go). [The original cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/io/multi_test.go) provide all three input schedules and the sample output. The Gown test compares independent buffers byte for byte. Keep the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Reserve an array of borrowed interface pointers per call site in the caller's frame. Gown checks the individual arguments in source order. Expansion of a slice of interface values would require stored borrows and remains unsupported.

### MultiReader in go1.27.5

The current [multiReader.Read](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/multi.go#L17-L42) advances on every exact EOF. The [Go tests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/multi_test.go#L287-L323) include a reader that returns one byte and EOF on every call. A repeated call to that reader would duplicate data. See also the [exact EOF contract](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io.go#L37-L44).

The [Gown helper](../src/io/copy.gown) checks counts and distinguishes a direct EOF from a wrapped cause. The [LLVM loop](../compiler/gownc/src/llvm/multi.ll) provides the last-input flag and increments the cursor before returning bytes. It retries immediately only after an empty EOF. The [bounded examples](../tests/pass/go-multi.gown) check counts, byte order and both levels of a nested reader. Preserve the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

Gown keeps loans to all endpoints until the last use of the adapter. The caller owns the descriptors. Do not copy Go's GC-specific clearing of upstream references. Optimized flattening, `WriterTo` forwarding and slices of stored interfaces remain outside this port.

## ASCII85 in go1.0.1

The [Go 1.0.1 encoder and decoder](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/ascii85/ascii85.go) provide `MaxEncodedLen`, `Encode` and `Decode` in the [Gown package](../src/encoding/ascii85/ascii85.gown). In the Go patch the zero branch advances the input by four before continuing. Gown advances a shared-source index by the block length before either output path. It keeps Go's five-byte scratch window, uint32 packing, zero abbreviation, ignored whitespace and final padding. Checked narrowing masks each output byte.

The [Go test pairs and corrupt inputs](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/ascii85/ascii85_test.go) supply the [native cases](../tests/pass/go-ascii85.gown). Include [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS). The [bounds checker](../compiler/gownc/src/borrowck/limits.rs) counts only proven nonzero groups when excluding compression. The [shared error representation](architecture.md#structured-json-adapters) preserves the offset of `CorruptInputError` with no heap allocation. `NewEncoder` and `NewDecoder` remain open.

## Base32 and Base64 streams in go1.27.5

Go's [Base32](https://github.com/golang/go/blob/go1.27.5/src/encoding/base32/base32.go) and [Base64](https://github.com/golang/go/blob/go1.27.5/src/encoding/base64/base64.go) implementations supply the write boundaries, final flush, refill sizes, padding and error order. The shared [writer](../src/internal/block-encoder.gown) and [reader](../src/internal/block-reader.gown) adapt those operations to borrowed endpoints. A [single adapter layout](../compiler/gownc/src/llvm/block-stream.ll) keeps the selected alphabet and buffers alive for the same scope as the loan. [Base32](../src/encoding/base32/stream.gown) delivers a saved error with the last buffered output. [Base64](../src/encoding/base64/stream.gown) also handles short unpadded tails. Zero-length requests do no work. The shared reader rejects invalid counts and stops after 100 empty reads without an error. A short write with no error returns io.ErrShortWrite.

## Test contexts in go1.27.5

[Context and runCleanup](https://github.com/golang/go/blob/go1.27.5/src/testing/testing.go) expose the current test context and cancel it before cleanup functions. [Gown](../compiler/gownc/src/llvm/test_context.ll) uses the existing WithCancel and channel lifetime operations on the first request through a mutable receiver. The retained context supports the usual context methods even when testing is the only direct import. See the [comparison](standard-library.md#reproduce-the-test-context-comparison), [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Test cleanup in go1.27.5

[Cleanup and runCleanup](https://github.com/golang/go/blob/go1.27.5/src/testing/testing.go) maintain one stack per test and call the most recently registered function first. [Gown](../src/testing/cleanup.gown) uses exclusive access to the stack during registration and the test owner's automatic drop for execution. Each callback owns an existing once-function wrapper. Retaining the original test's borrow and panic recovery are outside this implementation. See the [comparison](standard-library.md#reproduce-the-test-cleanup-comparison), [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Formatted test messages in go1.27.5

[Logf, Errorf, Fatalf and Skipf](https://github.com/golang/go/blob/go1.27.5/src/testing/testing.go) format messages with fmt.Sprintf before logging and changing test state. [Gown](../src/testing/testing.gown) uses the existing [integer formatter](../src/fmt/format.gown) with owned integer packs. Non-integer variadic inputs remain open. See the [comparison](standard-library.md#reproduce-the-formatted-test-message-comparison), [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Test termination in go1.27.5

[FailNow, Fatal, Skip, SkipNow and Skipped](https://github.com/golang/go/blob/go1.27.5/src/testing/testing.go) update per-test state and use Goexit to unwind the calling goroutine. [Gown](../src/testing/testing.gown) uses checked returns through direct helpers with exclusive borrows. Test helpers that may stop execution have no return values. See the [comparison](standard-library.md#reproduce-the-test-termination-comparison), [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Test helper attribution in go1.27.5

[Helper and frameSkip](https://github.com/golang/go/blob/go1.27.5/src/testing/testing.go) record marked functions per test and select the nearest unmarked caller. The [Go helper cases](https://github.com/golang/go/blob/go1.27.5/src/testing/helperfuncs_test.go) supply the marked and unmarked call patterns. [Gown](../src/testing/helper.gown) uses numeric function identities and compiler-supplied source coordinates on direct calls taking a borrowed test state. The [comparison](standard-library.md#reproduce-the-test-helper-location-comparison) covers seven aligned failures. Subtest parent frames and panic recovery remain outside this port. See the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Test attributes in go1.27.5

[Attr](https://github.com/golang/go/blob/go1.27.5/src/testing/testing.go) checks the key before the value, reports the offending quoted string and emits a structured record for verbose tests. Gown calls the ported unicode, unicode/utf8 and strconv routines on borrowed text. The [attribute cases](https://github.com/golang/go/blob/go1.27.5/src/testing/testing_test.go) supply the six malformed ASCII examples and the event prefix in the [comparison](standard-library.md#reproduce-the-test-attribute-comparison). See the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Test helpers in go1.27.5

[TB, Name, Log, Fail and Error](https://github.com/golang/go/blob/go1.27.5/src/testing/testing.go) supply the method set, test name and output visibility rules. [Gown](../src/testing/testing.gown) passes a borrowed test state, restricts messages to one string and records the first failure location. A separate test process supplies the selected name. The [compiler](../compiler/gownc/src/sema/interfaces.rs) restricts implementations to the bundled record. See the [comparison](standard-library.md#reproduce-the-test-helper-comparison), [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Test flags and coverage metadata in go1.27.5

The [Go test package](https://github.com/golang/go/blob/go1.27.5/src/testing/testing.go) reads a test binary marker and parsed flags. Gown configures the [bundled test package](../src/testing/flags.gown) during compilation and passes [driver flags](../cmd/gown/src/main.rs) to each test. Ordinary binaries receive false defaults even without a separate flag initialization step. This differs from Go calls to Short or Verbose before flag parsing. The [cover block fields](https://github.com/golang/go/blob/go1.27.5/src/testing/cover.go) keep their integer widths. The [disabled coverage result](https://github.com/golang/go/blob/go1.27.5/src/testing/newcover.go) applies until instrumentation is available. See the [comparison](standard-library.md#reproduce-the-testing-flag-comparison), [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Atomic pointers in go1.27.5

[Pointer methods](https://github.com/golang/go/blob/go1.27.5/src/sync/atomic/type.go) use the [pointer functions](https://github.com/golang/go/blob/go1.27.5/src/sync/atomic/doc.go) to load, publish, exchange and conditionally replace an address. [Gown](../compiler/gownc/src/llvm/atomic_pointer.ll) retains the shared state of an Int64 counter and keeps the reference alive through the returned handle. The [upstream tests](https://github.com/golang/go/blob/go1.27.5/src/sync/atomic/atomic_test.go) inform the [identity comparison](standard-library.md#reproduce-the-atomic-pointer-comparison). The Go reference uses unsafe.Pointer only on the Go side. See the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Atomic values in go1.27.5

[Value](https://github.com/golang/go/blob/go1.27.5/src/sync/atomic/value.go) publishes the first payload before exposing its dynamic type. [The Gown implementation](../compiler/gownc/src/llvm/atomic_value.ll) uses the same publication order with a separate three-state marker and one statically checked integer. Gown reports invalid stores before code generation. The [Go tests](https://github.com/golang/go/blob/go1.27.5/src/sync/atomic/value_test.go) supply the empty, nil, concurrent swap and conditional replacement cases in the [comparison](standard-library.md#reproduce-the-atomic-value-comparison). See the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Atomic counters in go1.27.5

[The typed wrappers](https://github.com/golang/go/blob/go1.27.5/src/sync/atomic/type.go) and [function contracts](https://github.com/golang/go/blob/go1.27.5/src/sync/atomic/doc.go) supply the [operation table](../compiler/gownc/src/atomic.rs). Gown uses checked references and [LLVM atomic instructions](../compiler/gownc/src/llvm/atomic.rs) for both entry points. The desktop uintptr width maps to uint64. Typed workers retain the same state while regular integers remain copyable. The [arithmetic and contention tests](https://github.com/golang/go/blob/go1.27.5/src/sync/atomic/atomic_test.go) inform the [boundary cases](../tests/pass/go-atomic.gown) and [comparison](standard-library.md#reproduce-the-atomic-counter-comparison). The [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS) apply to adapted code.

## Context callbacks in go1.27.5

[AfterFunc and afterFuncCtx](https://github.com/golang/go/blob/go1.27.5/src/context/context.go) arbitrate cancellation and stopping once per registration. [Gown](../compiler/gownc/src/llvm/afterfunc.ll) uses the selection lock, retained context handles and the existing timer worker adapter. Active sources use a scheduled waiter. The Gown implementation does not call a custom context's AfterFunc method. The [Go callback tests](https://github.com/golang/go/blob/go1.27.5/src/context/x_test.go) inform the [comparison](standard-library.md#reproduce-the-context-callback-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Cancellation causes in go1.27.5

[Cause and the three cause-aware constructors](https://github.com/golang/go/blob/go1.27.5/src/context/context.go) distinguish the cancellation status from its origin. The [Gown implementation](../compiler/gownc/src/llvm/context.ll) adapts that first-event rule to lazy observation of a retained parent chain. It uses the normal Gown error representation, including wrapping and offset information. The [Go cause and race tests](https://github.com/golang/go/blob/go1.27.5/src/context/x_test.go) inform the [comparison](standard-library.md#reproduce-the-cancellation-cause-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Context deadlines in go1.27.5

[WithDeadline and WithTimeout](https://github.com/golang/go/blob/go1.27.5/src/context/context.go) use the earlier parent limit and preserve the absolute deadline independently of cancellation. The [Gown implementation](../compiler/gownc/src/llvm/context.ll) follows that policy with a retained parent chain and the existing selection clock. The timer context stores the original timestamp separately from the mutable event. The [upstream deadline and canceled timeout cases](https://github.com/golang/go/blob/go1.27.5/src/context/x_test.go) inform the [controlled comparison](standard-library.md#reproduce-the-context-deadline-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Context values in go1.27.5

The [Go context implementation](https://github.com/golang/go/blob/go1.27.5/src/context/context.go) separates request-scoped lookup from cancellation in valueCtx and withoutCancelCtx. The [Gown version](../compiler/gownc/src/llvm/context.ll) adapts the iterative lookup for integer keys and values. It returns an explicit presence flag in place of the Go type assertion. The [Go root, value and detachment tests](https://github.com/golang/go/blob/go1.27.5/src/context/x_test.go) inform the [comparison](standard-library.md#reproduce-the-context-value-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Buffer pools in go1.27.5

The [Go pool](https://github.com/golang/go/blob/go1.27.5/src/sync/pool.go) may drop entries and may ask New for a fresh value when Get misses. The [Gown adaptation](../compiler/gownc/src/llvm/pool.ll) limits the cache to 64 owned byte buffers and serializes access through a short gate. It releases overflow and drains retained buffers on the last release. It has no garbage collector, processor-local queues or victim cache. The [Go tests](https://github.com/golang/go/blob/go1.27.5/src/sync/pool_test.go) motivate the empty, cached and fallback checks in the [comparison](standard-library.md#reproduce-the-buffer-pool-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Shared maps in go1.27.5

The [Go sync.Map wrappers](https://github.com/golang/go/blob/go1.27.5/src/sync/map.go) delegate to a [concurrent hash trie](https://github.com/golang/go/blob/go1.27.5/src/internal/sync/hashtriemap.go). The [Gown adaptation](../compiler/gownc/src/llvm/sync_map.ll) keeps the compound operation boundaries and zero value behavior for integer keys and values. It reuses Gown's grouped map behind a gate. A private snapshot allows Range callbacks to access the same map without retaining an entry address across mutations. The [Go map operations and nested Range cases](https://github.com/golang/go/blob/go1.27.5/src/sync/map_test.go) inform the [comparison](standard-library.md#reproduce-the-shared-map-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Condition variables in go1.27.5

[Cond.Wait, Signal and Broadcast](https://github.com/golang/go/blob/go1.27.5/src/sync/cond.go) use the runtime's [ticket-based notification list](https://github.com/golang/go/blob/go1.27.5/src/runtime/sema.go). The [Gown adaptation](../compiler/gownc/src/llvm/cond.ll) reserves a ticket before unlocking and rechecks it after a scheduler pause. The associated lock is retained for the life of the condition and any L handles. [Go signal generations and broadcast tests](https://github.com/golang/go/blob/go1.27.5/src/sync/cond_test.go) inform the [comparison](standard-library.md#reproduce-the-condition-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Cached functions in go1.27.5

[OnceFunc, OnceValue and OnceValues](https://github.com/golang/go/blob/go1.27.5/src/sync/oncefunc.go) share one initialization and zero, one or two results across callers. [Gown adapters](../compiler/gownc/src/llvm/oncefunc.rs) use the [same initialization phases](runtime.md#waiting-for-one-initialization) as Once.Do. Gown moves owners into a stored initializer, copies scalars and retains shared handles. The result must be copyable. The [Go call count cases](https://github.com/golang/go/blob/go1.27.5/src/sync/oncefunc_test.go) inform the [comparison](standard-library.md#reproduce-the-once-function-comparison). Panic recovery and replay are outside this implementation. Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Running an initializer in go1.27.5

[Once.Do](https://github.com/golang/go/blob/go1.27.5/src/sync/once.go) separates a completed fast path from serialization of the initializer. The [Gown adaptation](../compiler/gownc/src/llvm/once.ll) distinguishes a successful claim from publication after the callback returns. A caller observing an unfinished claim parks or yields. [TestOnce](https://github.com/golang/go/blob/go1.27.5/src/sync/once_test.go) supplies the ten-caller pattern for the [comparison](standard-library.md#reproduce-the-once-comparison). Gown checks lifetime and aliasing in a synchronous literal and has no recoverable panic. Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Mutexes and read adapters in go1.27.5

The [public mutex and Locker](https://github.com/golang/go/blob/go1.27.5/src/sync/mutex.go), [internal mutex](https://github.com/golang/go/blob/go1.27.5/src/internal/sync/mutex.go) and [read-write implementation](https://github.com/golang/go/blob/go1.27.5/src/sync/rwmutex.go) define the acquisition, writer exclusion, release and RLocker behavior. The [Gown lock runtime](../compiler/gownc/src/llvm/mutex.ll) uses writer tickets and scheduler pauses in place of the Go runtime semaphores and starvation heuristics. A captured lock holds a reference to the same allocation. Adaptations of the [mutex cases](https://github.com/golang/go/blob/go1.27.5/src/sync/mutex_test.go) and [read-write cases](https://github.com/golang/go/blob/go1.27.5/src/sync/rwmutex_test.go) drive the [comparison](standard-library.md#reproduce-the-lock-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Explicit work counts in go1.27.5

[WaitGroup.Add, Done and Wait](https://github.com/golang/go/blob/go1.27.5/src/sync/waitgroup.go) register work and release waiting tasks when the counter reaches zero. The [Gown implementation](../compiler/gownc/src/llvm/group.ll) keeps a separate count for automatic registrations and retains the group across [worker captures](../compiler/gownc/src/sema/tasks.rs). This preserves the requirement that Go workers complete cleanup before Wait can observe completion. The [barrier and misuse tests](https://github.com/golang/go/blob/go1.27.5/src/sync/waitgroup_test.go) drive the [comparison](standard-library.md#reproduce-the-wait-group-comparison). Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

## Embedded data imports in go1.27.5

The [Go registration step](https://github.com/golang/go/blob/go1.27.5/src/time/tzdata/tzdata.go) makes the embedded archive available to time. Gown binds the [same archive](../src/time/tzdata/zoneinfo.zip) during [LLVM emission](../compiler/gownc/src/llvm/zoneinfo.rs). It shares the [stored ZIP member reader](../src/time/zoneinfo.gown) with the implicit named lookup path. Gown uses the pinned archive directly for deterministic desktop results. [Two seasonal examples](../tests/pass/go-tzdata.gown) adapt the regions in [tzdata_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/tzdata_test.go). Keep the [archive notice](../src/time/tzdata/README), [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Function timers in go1.27.5

[AfterFunc and goFunc](https://github.com/golang/go/blob/go1.27.5/src/time/sleep.go) schedule an independent call and leave the public channel nil. The [timer state transitions](../compiler/gownc/src/llvm/afterfunc.ll) adapt stop, modify and unlockAndRun from [runtime/time.go](https://github.com/golang/go/blob/go1.27.5/src/runtime/time.go). Gown specializes the [callback packet](../compiler/gownc/src/llvm/afterfunc.rs) using the existing checked worker signature. A retained waiter replaces the Go runtime timer heap. The [tests](standard-library.md#reproduce-the-function-timer-comparison) adapt firing, cancellation and reset behavior from [sleep_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/sleep_test.go). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Caller supplied time zones in go1.27.5

[The file reader](../src/time/zonefile.gown) adapts the count and section layout from [zoneinfo_read.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo_read.go) and uses the same lookup rules as [zoneinfo.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo.go). The [comparison](standard-library.md#reproduce-the-caller-supplied-zone-comparison) extends [zoneinfo_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo_test.go) to each archived region. Gown checks both headers in a 64-bit file, limits the abbreviation width, and copies the borrowed bytes into an immutable table. Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Zone bounds in go1.27.5

[The interval adapter](../src/time/bounds.gown) adapts Time.ZoneBounds in [time.go](https://github.com/golang/go/blob/go1.27.5/src/time/time.go) and the half-open lookup range from [zoneinfo.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo.go). Windows uses the rules in [zoneinfo_windows.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo_windows.go) around the requested year. [Unix](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo_unix.go) recognizes named TZ settings. Gown uses a bounded host lookup fallback for unnamed rules. The [comparison](standard-library.md#reproduce-the-zone-boundary-comparison) uses every explicit transition in the tagged archive. Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Named time zones in go1.27.5

Copy [lib/time/zoneinfo.zip](https://github.com/golang/go/blob/go1.27.5/lib/time/zoneinfo.zip) and its [IANA notice](../src/time/tzdata/README) without modification from the pinned tag. The Git blob for the 408,467-byte archive is `46c90a2b806a92fcd3291449fe448ce8db4d1753`. [Archive access](../compiler/gownc/src/llvm/zoneinfo.rs) bounds-checks byte reads. [Member selection and TZif lookup](../src/time/zoneinfo.gown) adapt the stored-member path and time-zone block selection from [zoneinfo_read.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo_read.go) and first-zone selection and binary search from [zoneinfo.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo.go). [Recurring rules](../src/time/tzset.gown) adapt tzset and tzruleTime.

[The oracle](standard-library.md#reproduce-the-named-location-comparison) uses the exact archive to avoid differences between host installations. Gown uses value keys and omits the ZONEINFO and host path search. Keep the Go [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) with the adapted code.

## Daylight saving status in go1.27.5

[The local rule selection](../src/time/zone.gown) adapts Time.IsDST in [time.go](https://github.com/golang/go/blob/go1.27.5/src/time/time.go) and lookup in [zoneinfo.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo.go) to the two existing host implementations. [The reference comparison](standard-library.md#reproduce-the-daylight-saving-comparison) includes the Sydney, Brisbane, UTC and fixed-zone cases from [time_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/time_test.go). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Detailed timestamp parse errors in go1.27.5

[ParseError](../src/time/parseerror.gown), [the parser](../src/time/parse.gown) and [diagnostic formatting](../src/time/fault.gown) adapt ParseError.Error, newParseError, quote, skip and parse from [format.go](https://github.com/golang/go/blob/go1.27.5/src/time/format.go). Retain the original layout, original value, two failure elements and message in the separately owned result of ParseDetailed or ParseInLocationDetailed. The ordinary error retains its existing copy semantics. [The comparison](standard-library.md#reproduce-the-parse-error-comparison) adapts the cases in [format_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/format_test.go). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Duration operations and diagnostic text in go1.27.5

[The interval implementation](../src/time/interval.gown) adapts the duration methods, Month.String and Weekday.String from [time.go](https://github.com/golang/go/blob/go1.27.5/src/time/time.go) and Time.GoString and quote from [format.go](https://github.com/golang/go/blob/go1.27.5/src/time/format.go). Use package functions for the integer aliases. Round checks the distance to the signed limit before the final operation. The [public examples](../tests/pass/go-timecalc.gown) and [comparison](standard-library.md#reproduce-the-duration-calculation-comparison) adapt [time_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/time_test.go). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Timer controllers in go1.27.5

[The controller runtime](../compiler/gownc/src/llvm/time.ll) adapts [Timer.Stop and Timer.Reset](https://github.com/golang/go/blob/go1.27.5/src/time/sleep.go), [Ticker.Stop and Ticker.Reset](https://github.com/golang/go/blob/go1.27.5/src/time/tick.go) and the [runtime timer synchronization rules](https://github.com/golang/go/blob/go1.27.5/src/runtime/time.go). Gown replaces Go's shared controller pointer with a movable owner and retains a channel reference when reading C. A zero Gown controller starts disabled and supports a first Reset. Reject nonpositive ticker periods before emission when known.

[The regression program](../tests/pass/go-timers.gown) and the [controlled comparison](standard-library.md#reproduce-the-timer-control-comparison) adapt [sleep_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/sleep_test.go) and [tick_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/tick_test.go). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Sleep and recurring ticks in go1.27.5

[The time channel functions](../src/time/tick.gown) adapt [sleep.go](https://github.com/golang/go/blob/go1.27.5/src/time/sleep.go) and [tick.go](https://github.com/golang/go/blob/go1.27.5/src/time/tick.go). Preserve nonpositive sleep and tick behavior, one pending value, skipped ticks and the scheduled delivery time from sendTime. The [runtime](../compiler/gownc/src/llvm/time.ll) advances to the next future period as in [runtime/time.go](https://github.com/golang/go/blob/go1.27.5/src/runtime/time.go). Use the existing selection lock and channel lifetime.

[Real-clock tests](../tests/pass/go-ticks.gown) and [controlled comparisons](standard-library.md#reproduce-the-recurring-tick-comparison) adapt [tick_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/tick_test.go) and [sleep_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/sleep_test.go). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Timestamp encoding in go1.27.5

[Binary and Gob methods](../src/time/binary.gown) adapt [time.go](https://github.com/golang/go/blob/go1.27.5/src/time/time.go). Preserve the UTC minute sentinel, big-endian fields and signed offset seconds in version 2. Reject malformed nanoseconds and out-of-range offset remainders before constructing a Gown value. [Text and JSON methods](../src/time/text.gown) follow [format_rfc3339.go](https://github.com/golang/go/blob/go1.27.5/src/time/format_rfc3339.go) with Gown's shared layout parser and formatter. Keep the Go encoder's error strings. Parse errors use Gown categories.

[The native regression](../tests/pass/go-timewire.gown) and [reference checks](standard-library.md#reproduce-the-timestamp-encoding-comparison) adapt [time_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/time_test.go), including the signed remainder regression and invalid JSON cases. Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Parsing in a location in go1.27.5

[The layout parser](../src/time/parse.gown) shares the default and lookup location distinction from [format.go](https://github.com/golang/go/blob/go1.27.5/src/time/format.go). Follow [lookupName](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo.go) when a known abbreviation refers to the other season. The host adapter supplies offsets at specific instants. It can check nearby transitions and sample seasons, but does not enumerate a historical zone database.

[The AST cases](../tests/pass/go-locparse.gown) adapt TestParseInLocation in [format_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/format_test.go) using fixed offsets for both meanings. The [comparison](standard-library.md#reproduce-the-location-parser-comparison) adds numeric and named layouts. Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Calendar arithmetic in go1.27.5

[Date, AddDate and location conversion](../src/time/date.gown) follow [norm, Date and Time.AddDate](https://github.com/golang/go/blob/go1.27.5/src/time/time.go) and the fixed offset representation in [zoneinfo.go](https://github.com/golang/go/blob/go1.27.5/src/time/zoneinfo.go). A local civil time uses an initial lookup and a second lookup at the adjusted instant. Gown uses an opaque location value, with UTC as its zero. FixedZone copies up to seven bytes and reports longer names through the error result. Dynamic zone loading is pending.

[Calendar tests](../tests/pass/go-dates.gown) and the [Go reference](standard-library.md#reproduce-the-calendar-arithmetic-comparison) adapt [time_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/time_test.go). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Calendar layouts in go1.27.5

[Token recognition](../src/time/layout.gown), [parsing](../src/time/parse.gown) and [output](../src/time/format.gown) follow [the pinned format.go](https://github.com/golang/go/blob/go1.27.5/src/time/format.go). Reuse the longest matching zone and ordinal tokens, named-zone rules, optional fractions, month lengths and day-of-year consistency checks. Fold a surplus of fractional digits into nanosecond precision by truncation. The previous test expecting failure after nine digits is now a positive regression. Gown stores a zone abbreviation in a bounded timestamp word and returns a zero time with a category error on failure.

[The native fixture](../tests/pass/go-timelayout.gown) and [Go comparison](standard-library.md#reproduce-the-calendar-layout-comparison) adapt [format_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/format_test.go). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Duration text in go1.27.5

[The duration implementation](../src/time/duration.gown) adapts [ParseDuration, leadingFraction and unitMap](https://github.com/golang/go/blob/go1.27.5/src/time/format.go) and [Duration.format](https://github.com/golang/go/blob/go1.27.5/src/time/time.go). Accumulate unsigned magnitudes up to 2⁶³ and check the remaining space before adding each term. Signed formatting divides first to avoid negating the minimum integer. The standard time.Duration alias uses the package function FormatDuration. Errors identify the category without retaining the supplied text.

The [native cases](../tests/pass/go-duration.gown) and [comparison](standard-library.md#reproduce-the-duration-text-comparison) adapt [time_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/time_test.go), omitting inputs that cannot be Gown strings. The [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) apply.

## Timestamp arithmetic in go1.27.5

[Timestamp methods](../src/time/time.gown), [unit conversions and rounding](../src/time/units.gown) and [clock shifts](../compiler/gownc/src/llvm/time.ll) adapt [time.go](https://github.com/golang/go/blob/go1.27.5/src/time/time.go). Preserve the millisecond and microsecond quotient and remainder, comparison clock selection, elapsed bounds, ISO Thursday rule, half-up rounding and removal of monotonic data. Gown stores the reading and its validity separately. The general remainder uses bounded modular addition because Gown uses signed nanoseconds. The [compiler](../compiler/gownc/src/sema/services.rs) registers all 19 reference layouts from [format.go](https://github.com/golang/go/blob/go1.27.5/src/time/format.go).

[The comparisons](standard-library.md#reproduce-the-timestamp-comparison) adapt the unit, subtraction, ISO week, day-of-year and rounding cases from [time_test.go](https://github.com/golang/go/blob/go1.27.5/src/time/time_test.go). The [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) cover these sources. The earlier port remains the origin of the calendar, layout parser and platform zone helpers.

## JPEG writing in go1.27.5

[The encoder](../src/image/jpeg/writer.gown) and [tables](../src/image/jpeg/tables.gown) adapt [writer.go](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/writer.go). Reuse the exact quantization and Huffman tables, component order, fixed-point transform, chroma averaging, coefficient rounding, run coding, marker order, stuffing and bit padding. A concrete Options value and two typed entry points replace the optional pointer and dynamic type tests. The shared Image path still handles arbitrary premultiplied inputs.

[writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/writer_test.go) informs the [comparison](standard-library.md#reproduce-the-jpeg-writing-comparison). Use positive origins for the planar comparison. On the pinned implementation, image.Rect(-3, 4, -2, 5) at 4:1:1 yields an empty chroma plane and the Go writer panics. Gown rejects this layout without writing. [The license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) cover the adapted code.

## JPEG pixel decoding in go1.27.5

The [reader](../src/image/jpeg/decode.gown), [Huffman tables](../src/image/jpeg/huffman.gown), [scans](../src/image/jpeg/scan.gown) and [integer transforms](../src/image/jpeg/dct.gown) adapt [reader.go](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/reader.go), [huffman.go](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/huffman.go), [scan.go](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/scan.go) and [dct.go](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/dct.go). Preserve the canonical slow path without byte lookahead, restart numbering, progressive run and refinement rules, zigzag order and signed 32-bit transforms. Reject oversubscribed Huffman tables. A flat tiled sample buffer supports different expansion factors per component. The public result owns its RGBA64 storage.

[Reader tests](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/reader_test.go) and [transform tests](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/dct_test.go) inform the [two comparisons](standard-library.md#reproduce-the-jpeg-pixel-comparison). The [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) apply to adapted sources.

## JPEG frame headers in go1.27.5

[The header decoder](../src/image/jpeg/reader.gown) adapts [reader.go](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/reader.go). Preserve the supported frame types, component and selector checks, JFIF stop condition, Adobe APP14 transform and RGB component identifiers. Use a short-lived bufio.Reader, an owned component table and the existing image.Config. A zero byte after a single marker prefix counts as stuffed data. A zero byte after repeated fill bytes is rejected.

[The fixture](../tests/pass/go-jpeg.gown) and [comparison](standard-library.md#reproduce-the-jpeg-header-comparison) adapt [reader_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/jpeg/reader_test.go) and exercise the pinned JPEG files. They retain the source notices with the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## GIF writing in go1.27.5

[The frame writer](../src/image/gif/writer.gown) and [public operations](../src/image/gif/encode.gown) adapt [writer.go](https://github.com/golang/go/blob/go1.27.5/src/image/gif/writer.go). Keep power-of-two palette padding, transparent-index comparison, the NETSCAPE2.0 repeat extension, LSB-first LZW and 255-byte sub-blocks. Use explicit EncodePaletted to preserve existing indices and a value Options for Plan 9 quantization. Gown validates nonempty frame bounds, index storage, delay, repeat count and disposal ranges before narrowing. The generic interface currently uses Floyd–Steinberg without custom quantizer or drawer fields.

[The fixture](../tests/pass/go-gifencode.gown) and [reference](standard-library.md#reproduce-the-gif-writing-comparison) adapt the offset, global palette, invalid frame and mismatched delay cases in [writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/gif/writer_test.go). They retain the Go notices with the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## GIF sequences in go1.27.5

[The GIF owner and DecodeAll](../src/image/gif/animation.gown) adapt [reader.go](https://github.com/golang/go/blob/go1.27.5/src/image/gif/reader.go). Use a slice of owned image.Paletted records with matching delay and disposal slices. Preserve extension processing, the absent loop count of -1 and the first-frame API. Track a shared pixel budget before allocating each frame. [Regression cases](../tests/pass/go-gifall.gown) and the [comparison](standard-library.md#reproduce-the-gif-sequence-comparison) adapt [reader_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/gif/reader_test.go) and use Go to write fresh multi-frame fixtures. Retain the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## GIF headers and first frames in go1.27.5

[The decoder](../src/image/gif/reader.gown) and [frame operations](../src/image/gif/frame.gown) port header and extension handling, descriptor bounds, transparent palette extension, the end-of-data check and row order from [reader.go](https://github.com/golang/go/blob/go1.27.5/src/image/gif/reader.go). DecodeConfig uses image.Config with an owned palette. Decode returns the concrete image.Paletted. A bounded byte buffer retains a frame's compressed bytes and the final sub-block offset for the LZW padding check. The caller receives an independent color table.

[The regression](../tests/pass/go-gif.gown) and [comparison](standard-library.md#reproduce-the-gif-comparison) adapt TestDecode, TestBounds, TestTransparentIndex, TestNoPalette and the two pixel range tests from [reader_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/gif/reader_test.go). They retain the source notices with the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Writing PNG images in go1.27.5

[Output framing and scanline filters](../src/image/png/writer.gown) and [the indexed writer](../src/image/png/palette.gown) adapt [writer.go](https://github.com/golang/go/blob/go1.27.5/src/image/png/writer.go). Retain the compression level mapping, CRC over type and payload, smallest palette bit depth, trimmed alpha chunk and filter scoring order. The generic image interface supplies premultiplied components. EncodeNRGBA64 and EncodePaletted preserve the concrete data through explicit shared references. The writer stages compressed rows before splitting IDAT. Direct grayscale output, other automatic format choices and a buffer pool remain open.

[The fixture](../tests/pass/go-pngencode.gown) and [comparison](standard-library.md#reproduce-the-png-writing-comparison) adapt the round trips from [writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/png/writer_test.go) and check partial writes. The source retains the notices with the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## PNG pixel decoding in go1.27.5

[Chunk handling](../src/image/png/reader.gown), [row reconstruction](../src/image/png/paeth.gown) and [pixel decoding](../src/image/png/decode.gown) adapt [reader.go](https://github.com/golang/go/blob/go1.27.5/src/image/png/reader.go) and [paeth.go](https://github.com/golang/go/blob/go1.27.5/src/image/png/paeth.go). Keep all five filters, Paeth tie order, the Adam7 table and transparency rules. The pinned [inflater](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/inflate.go) wraps a source that only supplies Read in bufio. The same wrapping gives the final IDAT check the same read-ahead behavior in the [comparison](standard-library.md#reproduce-the-png-pixel-comparison).

Use a bounded copy of the framed IDAT bytes and a concrete straight-alpha result to keep all data under one owner at each step. Interlaced passes write directly to their destination coordinates. [The fixture](../tests/pass/go-pngdecode.gown) adapts reader_test.go. The source and drivers retain notices under the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## PNG configuration in go1.27.5

[image.Config](../src/image/config.gown) adapts [image.go](https://github.com/golang/go/blob/go1.27.5/src/image/image.go) with a model name and an owned palette. [The PNG reader](../src/image/png/reader.gown) ports checkHeader, IHDR, PLTE, tRNS, chunk ordering, CRC validation and the DecodeConfig stop conditions from [reader.go](https://github.com/golang/go/blob/go1.27.5/src/image/png/reader.go). Use a temporary exclusive io.Reader loan and the existing CRC32 and binary implementations. The PNG errors carry text and retain short-input identity through io.ErrUnexpectedEOF. Typed error assertions and exact dynamic diagnostic details remain open.

[The fixture](../tests/pass/go-png.gown) and [comparison](standard-library.md#reproduce-the-png-header-comparison) adapt the palette and dimension cases from [reader_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/png/reader_test.go). Extract test data inside the project for comparison. The code retains the notices with the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## YCbCr image storage in go1.27.5

[The plane implementation](../src/image/ycbcr.gown) adapts [ycbcr.go](https://github.com/golang/go/blob/go1.27.5/src/image/ycbcr.go). It keeps the six scale pairs, division toward zero, offset formulas and opaque scan. The positive upper bound uses a rearranged ceiling calculation to avoid overflow. Allocate each plane independently after validating the total size. Use the existing color conversion for RGBA64At. Ratios are integer constants with a record wrapper for String. Shared SubImage views remain open.

[The fixture](../tests/pass/go-ycbcr.gown) and [Go comparison](standard-library.md#reproduce-the-planar-image-comparison) adapt TestYCbCr and TestYCbCrSlicesDontOverlap from [ycbcr_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/ycbcr_test.go). Source and drivers retain the notices under the [Go license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Drawing and indexed images in go1.27.5

Adapt [names.go](https://github.com/golang/go/blob/go1.27.5/src/image/names.go) and the Paletted methods in [image.go](https://github.com/golang/go/blob/go1.27.5/src/image/image.go) in [names.gown](../src/image/names.gown) and [paletted.gown](../src/image/paletted.gown). Uniform copies the concrete RGBA64 value. A palette moves into the image. Access to a missing palette slot yields transparent black.

Port clipping, the generic premultiplied blend and traversal direction from [draw.go](https://github.com/golang/go/blob/go1.27.5/src/image/draw/draw.go) to [draw.gown](../src/image/draw/draw.gown). [FloydSteinberg](../src/image/draw/floyd.gown) preserves the four-channel signed error calculation and neighbor weights. [The fixture](../tests/pass/go-draw.gown) adapts draw_test.go and clip_test.go. [The comparison](standard-library.md#reproduce-the-drawing-comparison) runs against the pinned implementation. Use DrawWithin to express overlapping transfers through one exclusive reference. The copies retain the Go notices and use the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Image geometry and pixel buffers in go1.27.5

[Point and Rectangle](../src/image/geom.gown) follow [geom.go](https://github.com/golang/go/blob/go1.27.5/src/image/geom.go). [Layout and interfaces](../src/image/image.gown), [premultiplied and straight buffers](../src/image/rgba.gown) and [alpha, gray and CMYK buffers](../src/image/gray.gown) adapt [image.go](https://github.com/golang/go/blob/go1.27.5/src/image/image.go). [The native program](../tests/pass/go-image.gown) and [the Go comparison](standard-library.md#reproduce-the-image-comparison) adapt [geom_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/geom_test.go) and [image_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/image_test.go). See the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

Gown copies named plain fields and moves any owning image. The common borrowed interfaces use Bounds and RGBA64At. A concrete At returns a value of the native pixel type. The same-type setter preserves the original components. Set uses the shared RGBA protocol. The checked allocator traps for invalid dimensions. The pixel accessors also check externally supplied offsets against the actual storage. Mutable subimages, dynamic ColorModel values and format registration remain open.

## Color models and palettes in go1.27.5

[Color values](../src/image/color/color.gown), [model functions](../src/image/color/model.gown), [palette selection](../src/image/color/palette.gown) and [YCbCr and CMYK conversions](../src/image/color/ycbcr.gown) adapt [color.go](https://github.com/golang/go/blob/go1.27.5/src/image/color/color.go) and [ycbcr.go](https://github.com/golang/go/blob/go1.27.5/src/image/color/ycbcr.go). [Plan9 and WebSafe](../src/image/color/palette/palette.gown) use the index and component arithmetic from [gen.go](https://github.com/golang/go/blob/go1.27.5/src/image/color/palette/gen.go). [The native case](../tests/pass/go-color.gown) and [comparison](standard-library.md#reproduce-the-color-and-palette-comparison) follow [color_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/color/color_test.go) and [ycbcr_test.go](https://github.com/golang/go/blob/go1.27.5/src/image/color/ycbcr_test.go). See the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

Gown borrows a color for one RGBA call. A model function returns a concrete value. The port keeps Go's integer coefficients, saturation, rounding and earliest nearest neighbor. Palette storage keeps 16-bit premultiplied channels. A fresh table replaces each mutable global slice. Dynamic Model, ModelFunc, stored interface values and Go's concrete-type shortcuts remain open. For example, applying NRGBAModel to a transparent straight color can lose its unobservable RGB components. Keep the original value for a same-type copy.

## ZIP writers in go1.27.5

[Local records](../src/archive/zip/fields.gown), [central directory and ZIP64 records](../src/archive/zip/directory.gown) and [stream lifecycle](../src/archive/zip/writer.gown) follow [writer.go](https://github.com/golang/go/blob/go1.27.5/src/archive/zip/writer.go) and [register.go](https://github.com/golang/go/blob/go1.27.5/src/archive/zip/register.go). [Writer checks](../tests/pass/go-zip-writer.gown) adapt [writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/archive/zip/writer_test.go). See the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

The [LLVM adapter](../compiler/gownc/src/llvm/zip-writer.ll) retains a checked destination and passes Gown state to the port. CreateHeader consumes the header. A write through a failed entry returns the creation error. SetOffset returns an error for invalid calls. Streaming output writes directly to the endpoint and Flush synchronizes DEFLATE. Go can choose different blocks or buffer writes longer. Gown keeps UTF-8 names and comments, raw DOS timestamps and caller-supplied extra fields. CreateRaw, Copy, AddFS, custom compressors, legacy text encodings and time-zone conversion remain open.

## ZIP readers in go1.27.5

[The record definitions](../src/archive/zip/struct.gown), [directory reader](../src/archive/zip/reader.gown), [ZIP64 fields](../src/archive/zip/zip64.gown), [member streams](../src/archive/zip/member.gown) and [file opener](../src/archive/zip/open.gown) follow [struct.go](https://github.com/golang/go/blob/go1.27.5/src/archive/zip/struct.go) and [reader.go](https://github.com/golang/go/blob/go1.27.5/src/archive/zip/reader.go). [The Go comparison](../tests/stdlib/zip-oracle.go) uses [the reader tests](https://github.com/golang/go/blob/go1.27.5/src/archive/zip/reader_test.go) and [their inputs](https://github.com/golang/go/tree/go1.27.5/src/archive/zip/testdata). [The native fixture](../tests/pass/go-zip.gown) includes zip64-2.zip and two archives generated by the Go driver. The [manual](language.md#reading-zip-and-zip64-archives) uses dd.zip. See the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

Gown owns snapshots so an archive can outlive its ReaderAt and a Member can outlive its archive. Local offsets, names and body bounds are checked at construction. The port accepts single-disk archives with valid UTF-8, checks compressed storage against the input extent and rejects encrypted data. It reports malformed DEFLATE streams as ErrFormat. Reader.Open accepts exact valid file paths and rejects duplicate matches. Metadata preserves raw extra fields and DOS timestamps. Go's time-zone conversion, filesystem directory handles, custom decompressors and legacy text encodings remain open.

## USTAR archives in go1.27.5

The [header](../src/archive/tar/common.gown) and [formatting routines](../src/archive/tar/format.gown) adapt the USTAR fields from [common.go](https://github.com/golang/go/blob/go1.27.5/src/archive/tar/common.go), [format.go](https://github.com/golang/go/blob/go1.27.5/src/archive/tar/format.go) and [strconv.go](https://github.com/golang/go/blob/go1.27.5/src/archive/tar/strconv.go). [Writer](../src/archive/tar/writer.gown) follows [writer.go](https://github.com/golang/go/blob/go1.27.5/src/archive/tar/writer.go) for path splitting, TypeRegA promotion, entry limits, padding and the trailer. [Reader](../src/archive/tar/reader.gown) follows [reader.go](https://github.com/golang/go/blob/go1.27.5/src/archive/tar/reader.go) for Next, unread bytes, truncation and body EOF. [The fixture](../tests/pass/go-tar.gown) reuses the writer.tar entries from [writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/archive/tar/writer_test.go). See the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

The port accepts ASCII USTAR with octal fields. Other encodings and extensions require separate support. Gown records use integer seconds for ModTime. The size mismatch error has a fixed message and invalid headers use ErrHeader or ErrFieldTooLong. Short writes without an error become io.ErrShortWrite. The [adapter](../compiler/gownc/src/llvm/tar.ll) passes exclusive stream loans and checked records to Gown. No Go runtime, archive utility or filesystem extraction is involved.

## Bzip2 decompression in go1.27.5

[Reader state](../src/compress/bzip2/bzip2.gown), [block decoding](../src/compress/bzip2/block.gown) and [output runs](../src/compress/bzip2/reader.gown) follow [bzip2.go](https://github.com/golang/go/blob/go1.27.5/src/compress/bzip2/bzip2.go). [Bit input](../src/compress/bzip2/bit_reader.gown) and [move-to-front ordering](../src/compress/bzip2/move_to_front.gown) adapt [bit_reader.go](https://github.com/golang/go/blob/go1.27.5/src/compress/bzip2/bit_reader.go) and [move_to_front.go](https://github.com/golang/go/blob/go1.27.5/src/compress/bzip2/move_to_front.go). [The Huffman decoder](../src/compress/bzip2/huffman.gown) uses the longest-first assignment from [huffman.go](https://github.com/golang/go/blob/go1.27.5/src/compress/bzip2/huffman.go). Gown visits each supported length in descending order, bounds the bit depth and rejects oversubscribed tables before decoding.

[The native fixture](../tests/pass/go-bzip2.gown) and [Go comparison](standard-library.md#reproduce-the-bzip2-comparison) adapt [bzip2_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/bzip2/bzip2_test.go). The input source is borrowed. The reader allocates workspace for the largest supported block at construction and retains terminal errors. A private table associates structural reasons with stable errors. Gown supports inspection of these reasons through errors.As and errors.AsType. Direct construction from arbitrary text is outside this subset.

## Gzip framing in go1.27.5

[The reader](../src/compress/gzip/gunzip.gown) adapts [gunzip.go](https://github.com/golang/go/blob/go1.27.5/src/compress/gzip/gunzip.go). It validates the fixed header, traverses extra fields in bounded chunks and checks the optional header CRC. It processes concatenated members iteratively, clears history at each boundary and verifies the data CRC and size. [The writer](../src/compress/gzip/gzip.gown) follows [gzip.go](https://github.com/golang/go/blob/go1.27.5/src/compress/gzip/gzip.go) for default headers, compression flags, Flush, Close and trailer order. Both use [the shared CRC-32 loop](../src/hash/crc32/update.gown) and the existing Gown flate implementation.

[The fixture](../tests/pass/go-gzip.gown) adapts all 15 table entries from [gunzip_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/gzip/gunzip_test.go) and the writer checks from [gzip_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/gzip/gzip_test.go). The [bidirectional comparison](standard-library.md#reproduce-the-gzip-comparison) checks content and framing. The port consumes optional fields without returning their metadata. It writes default headers, reports a fixed invalid-level message and treats short output as an error. Reset and application access to Header remain open.

## Zlib framing in go1.27.5

[The reader](../src/compress/zlib/reader.gown) follows the header, dictionary and checksum checks in [reader.go](https://github.com/golang/go/blob/go1.27.5/src/compress/zlib/reader.go). [The writer](../src/compress/zlib/writer.gown) adapts the level flags, header check, lazy output and trailer from [writer.go](https://github.com/golang/go/blob/go1.27.5/src/compress/zlib/writer.go). Both share [the Adler-32 update loop](../src/hash/adler32/update.gown) with hash/adler32 and use the Gown DEFLATE implementation. The compiler obtains private state operations from the checked flate signatures only inside the bundled zlib package. Importing either package in an application exposes its public surface.

[The native fixture](../tests/pass/go-zlib.gown) adapts the 14 vectors from [reader_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/zlib/reader_test.go) and level and dictionary checks from [writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/zlib/writer_test.go). The [bidirectional comparison](standard-library.md#reproduce-the-zlib-comparison) checks Go headers and checksums separately from the variable DEFLATE payload. Gown copies dictionary history at construction, uses a fixed error message for invalid levels, treats the dictionary argument to NewWriterLevelDict as present even for an empty slice, and guards against short writes. Construct a fresh stream to change endpoints.

## Raw DEFLATE output in go1.27.5

[Matching and tokenization](../src/compress/flate/deflate.gown) adapt the window, match lengths, four-byte hash and token fields from [deflate.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/deflate.go), [deflatefast.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/deflatefast.go) and [token.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/token.go). The port uses greedy matches and a bounded hash chain for positive levels. [Canonical lengths and codes](../src/compress/flate/huffman_code.gown) and [the output bits](../src/compress/flate/huffman_bit_writer.gown) follow [huffman_code.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/huffman_code.go) and [huffman_bit_writer.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/huffman_bit_writer.go). A fixed code-length alphabet describes the dynamic tables. Block boundaries and compressed sizes can differ.

[Native tests](../tests/pass/go-deflate.gown) adapt [deflate_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/deflate_test.go) and [writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/writer_test.go). The [Go decoder comparison](standard-library.md#reproduce-the-deflate-writer-comparison) checks interoperability at every level. The invalid-level message is fixed. Gown keeps the destination loan on the writer returned alongside the status. Discarding the writer ends the loan and drops its buffers. Construct a new writer to change destinations.

## Raw DEFLATE input in go1.27.5

[Reader state](../src/compress/flate/inflate.gown) and [Huffman tables](../src/compress/flate/huffman.gown) adapt [inflate.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/inflate.go). [History copies](../src/compress/flate/dict_decoder.gown) follow [dict_decoder.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/dict_decoder.go). The decoder reads canonical codes one bit at a time, counts the compressed bytes consumed for typed errors and resumes an overlapping match after a short destination fills. The shared compressed stream layout owns the ring and tables and retains only the reader loan.

The [native cases](../tests/pass/go-flate.gown) adapt all 28 TestStreams vectors in [flate_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/flate_test.go), the out-of-range literal count from [reader_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/reader_test.go) and partial reads in [inflate_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/flate/inflate_test.go). The [comparison](standard-library.md#reproduce-the-deflate-reader-comparison) uses the pinned Go compressor at every supported level. Read sizes and the point at which EOF accompanies the last bytes can vary. A new reader replaces Reset.

## LZW streams in go1.27.5

[The Gown writer](../src/compress/lzw/writer.gown) adapts [writer.go](https://github.com/golang/go/blob/go1.27.5/src/compress/lzw/writer.go) including the initial clear code, variable-width packing, linear probing and dictionary reset. [The Gown reader](../src/compress/lzw/reader.gown) adapts [reader.go](https://github.com/golang/go/blob/go1.27.5/src/compress/lzw/reader.go) including the next-code special case and the full-dictionary state. One integer stores each prefix and suffix pair. The [stream boundary](../compiler/gownc/src/llvm/lzw.ll) retains the endpoint loan and lends storage to checked Gown operations.

[Known vectors and error cases](../tests/pass/go-lzw.gown) and [comparisons](standard-library.md#reproduce-the-lzw-comparison) follow [reader_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/lzw/reader_test.go) and [writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/compress/lzw/writer_test.go). Gown uses integer order constants and an error with a fixed message for invalid literal width. It reads one byte at a time to preserve trailing input. A fresh handle replaces resetting an existing borrowed endpoint.

## Gob streams in go1.27.5

[The encoder](../src/encoding/gob/encode.gown) uses the singleton framing, signed complement, byte-reversed floats and unsigned prefix from [encode.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/gob/encode.go) and [encoder.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/gob/encoder.go). [The decoder](../src/encoding/gob/decode.gown) adapts [decode.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/gob/decode.go), [decoder.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/gob/decoder.go) and [incremental reads](https://github.com/golang/go/blob/go1.27.5/src/internal/saferio/io.go). The [compiler](../compiler/gownc/src/sema/gob.rs) resolves the named argument before creating a loan. Fixed basic type IDs need no reflection or type registration.

[The native cases](../tests/pass/go-gob.gown) and [wire comparison](standard-library.md#reproduce-the-gob-comparison) adapt [codec_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/gob/codec_test.go) and [encoder_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/gob/encoder_test.go). Gown enforces valid text, checks the entire frame, reports short writes and requires exclusive stream access. User-defined type descriptors, containers other than bytes, interface values and custom codecs are pending.

## JSON v2 in go1.27.5

The [v2 package](../src/encoding/json/v2/arshal.gown) and [compiler adapters](../compiler/gownc/src/sema/json.rs) adapt [arshal.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/v2/arshal.go) and [arshal_default.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/v2/arshal_default.go). The versioned package declares json. Its private symbols use a distinct prefix. The compiler selects a checked adapter from the resolved import and value type. It shares the existing integer, record and map machinery. The v2 path uses jsontext validation and quoting, Base64 for bytes, exact field names, zero values for null and a depth counter for unknown members.

The [runtime cases](../tests/pass/go-json-v2.gown) and [comparison](standard-library.md#reproduce-the-json-v2-comparison) adapt [arshal_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/v2/arshal_test.go). Fresh destinations match the tested Go cases. Gown replaces the entire value on success, preserves it on failure and sorts map keys. Readers and writers operate on an entire value in memory.

## Shared template parser in go1.27.5

[Node and tree storage](../src/text/template/parse/node.gown) adapts [node.go](https://github.com/golang/go/blob/go1.27.5/src/text/template/parse/node.go) and [parse.go](https://github.com/golang/go/blob/go1.27.5/src/text/template/parse/parse.go). [Tokenization](../src/text/template/parse/lex.gown) follows [lex.go](https://github.com/golang/go/blob/go1.27.5/src/text/template/parse/lex.go). A flat sequence of owned terms represents an action. Tree.Parse validates a replacement before dropping the previous root. The [text interpreter](../src/text/template/parse.gown) uses the same parser with SkipFuncCheck and checks its built-in function set before emitting instructions. Delims follows [template.go](https://github.com/golang/go/blob/go1.27.5/src/text/template/template.go).

The [comparison](standard-library.md#reproduce-the-template-tree-comparison) and [execution cases](../tests/pass/go-template-parse.gown) adapt [parse_test.go](https://github.com/golang/go/blob/go1.27.5/src/text/template/parse/parse_test.go) and [lex_test.go](https://github.com/golang/go/blob/go1.27.5/src/text/template/parse/lex_test.go). Go accepts a final pipe before the closing delimiter and drops it when rendering the pipeline. An older Gown test expected rejection. The updated test executes that input and checks the result. Consecutive separators still fail.

## Text scanning in go1.27.5

The [scanner](../src/text/scanner/scanner.gown) adapts [Go scanner.go](https://github.com/golang/go/blob/go1.27.5/src/text/scanner/scanner.go). The port keeps the numeric token and flag values, number and separator checks, character escapes, identifier rules, comments and one-character lookahead. Offsets refer to an owned snapshot. A read error returns to the caller alongside any retained prefix. ScanWith passes the identifier callback directly. ErrorCount and LastError let callers choose how to report errors. The [native tests](../tests/pass/go-text-scanner.gown) and [comparison](standard-library.md#reproduce-the-text-scanner-comparison) use cases from [scanner_test.go](https://github.com/golang/go/blob/go1.27.5/src/text/scanner/scanner_test.go).

## Tab-aligned output in go1.27.5

The [Gown writer](../src/text/tabwriter/tabwriter.gown) adapts [Go tabwriter.go](https://github.com/golang/go/blob/go1.27.5/src/text/tabwriter/tabwriter.go). Its streaming scan preserves the escape state and forced flush boundaries across writes. It measures hard and soft cells and writes padding in chunks of eight. Linking cells to the preceding row implements the column blocks in Go's recursive formatter without growing the native call stack. The [writer cases](../tests/pass/go-tabwriter.gown) and [comparison](standard-library.md#reproduce-the-tab-writer-comparison) adapt [Go tabwriter_test.go](https://github.com/golang/go/blob/go1.27.5/src/text/tabwriter/tabwriter_test.go).

## Canonical JSON in go1.27.5

[Gown canonical.gown](../src/encoding/json/jsontext/canonical.gown) adapts [Go object ordering](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/jsontext/value.go) and [number formatting](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/internal/jsonwire/encode.go). The native sort compares big-endian UTF-16 byte keys. The default path rejects duplicate names before sorting. The [fixture](../tests/pass/go-jsontext-canonical.gown) adapts [Go value_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/jsontext/value_test.go).

Go's AppendFloat comment describes quoted nonfinite values. The pinned implementation passes those values through strconv as bare `NaN`, `+Inf` and `-Inf`. [Differential testing](standard-library.md#reproduce-the-canonical-json-comparison) confirms these spellings. Only finite results are JSON numbers. The public helper keeps negative zero. Canonicalize converts negative zero to zero and clamps overflow. Known unsupported bit sizes fail Gown compilation. Dynamic widths use a checked trap.

## Raw JSON values in go1.27.5

[Go value.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/jsontext/value.go) supplies the unvalidated copy, zero value behavior and default formatting rules. [Gown value.gown](../src/encoding/json/jsontext/value.gown) returns owned bytes for MarshalJSON and integer values for the [kind constants](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/jsontext/token.go). Reuse the checked JSON scanner for structural validation, then decode and re-encode strings. Object identity and minimal name spelling together implement Go's duplicate-name check. Compact and Indent retain the raw string spelling.

The [fixture](../tests/pass/go-jsontext-value.gown) adapts [Go value_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/jsontext/value_test.go) and checks independent storage through mutations. [Compare 66,130 lines](standard-library.md#reproduce-the-json-value-comparison) for strict and permissive modes.

## JSON string quoting in go1.27.5

The [Gown implementation](../src/encoding/json/jsontext/quote.gown) follows [Go quote.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/jsontext/quote.go). The [writer](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/internal/jsonwire/encode.go) supplies the short escapes, lowercase control escapes and replacement rule. The [decoder](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/internal/jsonwire/decode.go) supplies the ordering of error checks, prefix handling and recovery after an unpaired surrogate. Use the existing Gown UTF-8, UTF-16 and hexadecimal helpers.

Gown splits Go's generic input into byte and string entry points. It uses an ordinary error or `io.ErrUnexpectedEOF` without the Go syntax error wrapper. [The fixture](../tests/pass/go-jsontext-quote.gown) and [comparison](standard-library.md#reproduce-the-json-string-comparison) adapt [encode_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/internal/jsonwire/encode_test.go) and [decode_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/internal/jsonwire/decode_test.go).

## Template escaping in go1.27.5

[Go funcs.go](https://github.com/golang/go/blob/go1.27.5/src/text/template/funcs.go) supplies HTML NUL handling, JavaScript escaping, control byte write boundaries and query escaping. [Gown funcs.gown](../src/text/template/funcs.gown) uses the Unicode 17 tables and UTF-8 decoder. The variadic form joins owned strings without separators, matching the string-only case of Go's argument formatting. The [HTML package](../src/html/template/escape.gown) delegates to the text package following [Go escape.go](https://github.com/golang/go/blob/go1.27.5/src/html/template/escape.go).

The [writer and template cases](../tests/pass/go-template-escape.gown) adapt [Go TestJSEscaping](https://github.com/golang/go/blob/go1.27.5/src/text/template/exec_test.go) and [HTML examples](https://github.com/golang/go/blob/go1.27.5/src/html/template/example_test.go). [Compare both writers](standard-library.md#reproduce-the-template-escaping-comparison) across the Unicode range and malformed inputs. These helpers perform no context inference.

## Regular expression replacement in go1.27.5

[Go syntax/parse.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/parse.go) recognizes both named group spellings. The [Gown compiler](../src/regexp/compile.gown) stores byte positions into the owned pattern. [Name access and text conversion](../src/regexp/names.gown) and [template expansion](../src/regexp/replace.gown) adapt [Go regexp.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/regexp.go). A Gown copy owns its compiled instructions and tables. Loading a pattern rejects NUL and invalid UTF-8 before conversion to text.

The replacement loop uses the existing owned index rows to reproduce Go's empty match handling. A literal replacement skips capture extraction. The [fixture](../tests/pass/go-regexp-replace.gown) and [comparison](standard-library.md#reproduce-the-regular-expression-replacement-comparison) adapt cases from [Go all_test.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/all_test.go) for ambiguous references, duplicate names and unmatched groups.

## Regular expression captures in go1.27.5

[Go syntax/compile.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/compile.go) assigns a pair of instructions to each capture. [Gown compile.gown](../src/regexp/compile.gown) tracks the group number and whether each sequence or alternative can match empty text. Using an optional plus for all stars changed the winning capture of `(a*?)*` in 18 longest-mode comparisons. Restoring the [Go distinction](../src/regexp/compile.gown) between nullable and consuming bodies fixes those cases.

[Go exec.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/exec.go) saves capture offsets along alternative paths. The [Gown version](../src/regexp/exec.gown) records one pair per queued or pending thread and repeats the search for each requested group. [Submatch results](../src/regexp/submatch.gown) adapt [Go regexp.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/regexp.go) with owned text and byte buffers. The [native fixture](../tests/pass/go-regexp-captures.gown) and [comparison](standard-library.md#reproduce-the-regular-expression-capture-comparison) draw on [Go find_test.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/find_test.go).

## Regular expression search in go1.27.5

[Go regexp.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/regexp.go) supplies Find, FindAll, Split, limits and empty-match handling for [find.gown](../src/regexp/find.gown). Borrow the input and make independent results. [Go exec.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/exec.go) visits branches in order, saves a candidate and prunes lower priority paths. [Gown exec.gown](../src/regexp/exec.gown) uses a stack in each queue for that traversal. [Go compile.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/compile.go) supplies the optional-plus form of a star with a nullable body. Gown uses the ordinary loop for a body that consumes input on every match.

See [Go find_test.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/find_test.go), [all_test.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/all_test.go), the [native fixture](../tests/pass/go-regexp-find.gown) and the [comparison](standard-library.md#reproduce-the-regular-expression-search-comparison).

## Compiled regular expressions in go1.27.5

The [Gown API](../src/regexp/regexp.gown) adapts [Go regexp.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/regexp.go) to return an owned program and borrow the search input. [Go parse.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/parse.go) and [perl_groups.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/perl_groups.go) supply escape, group and class semantics for [parse.gown](../src/regexp/parse.gown). [Go compile.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/compile.go) supplies fragments, alternatives and repetition. [Gown compile.gown](../src/regexp/compile.gown) builds instructions directly on closing a group. Each fragment has one output slot and alternatives use explicit joins. This avoids pointers into growable storage.

[Go exec.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/exec.go) supplies the two work queues and per-position instruction deduplication. The [Gown executor](../src/regexp/exec.gown) expands zero-width transitions iteratively. Boolean results need no capture history. Current limits and unsupported features are listed in [the manual](language.md#compiling-and-matching-regular-expressions). Error results carry a reason without Go's syntax.Error wrapper or expression fragment. The native and [comparison tests](standard-library.md#reproduce-the-pattern-matching-comparison) adapt [all_test.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/all_test.go) and [find_test.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/find_test.go).

## Regular expression primitives in go1.27.5

[Go regexp.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/regexp.go) supplies the metacharacters and prefix scan for [QuoteMeta](../src/regexp/regexp.gown). Replace the mutable lookup bitmap with an ASCII switch. An untouched input needs an explicit clone to produce an owner. The output builder grows on demand. [Go all_test.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/all_test.go) provides the literal cases.

[Go prog.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/prog.go) and [parse.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/parse.go) define [instruction matching and flags](../src/regexp/syntax/prog.gown). Gown uses integer fields, a borrowed receiver and an owned rune buffer. The port keeps the singleton fold cycle, short linear scan and longer binary search. Unknown empty assertions and malformed odd ranges return no match. The API assumes sorted disjoint pairs. [Go prog_test.go](https://github.com/golang/go/blob/go1.27.5/src/regexp/syntax/prog_test.go) motivates the boundary and character range cases. See [native tests](../tests/pass/go-regexp.gown) and the [Go comparison](standard-library.md#reproduce-the-regular-expression-comparison).

## CSV batches in go1.27.5

[Go ReadAll](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/reader.go) and [WriteAll](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/writer.go) supply the loops and error behavior in [batch.gown](../src/encoding/csv/batch.gown). ReadAll transfers rows into a fresh slice and returns an empty slice on failure. WriteAll borrows rows and uses Flush followed by Error to expose the underlying buffered error. See [reader tests](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/reader_test.go), [writer tests](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/writer_test.go), [native cases](../tests/pass/go-csv-batch.gown) and the [comparison](standard-library.md#reproduce-the-csv-batch-comparison).

## CSV reader in go1.27.5

[Go reader.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/reader.go) supplies delimiter checks, physical line handling, comment and blank line rules, quoting, byte positions and width inference. [Gown reader.gown](../src/encoding/csv/reader.gown) reads complete physical lines through bufio.Reader.ReadBytes. It counts raw bytes before normalizing CRLF, builds each field in its own buffer and validates Gown text before conversion. Rows own the returned strings. The [native wrapper](../compiler/gownc/src/llvm/csv-reader.ll) replaces the position table only after parsing a record. An invalid configuration and a final EOF preserve the previous positions.

[Go reader_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/reader_test.go) supplies inputs for the [native cases](../tests/pass/go-csv-reader.gown) and [comparison](standard-library.md#reproduce-the-csv-reader-comparison). Gown exposes ErrBareQuote, ErrQuote and ErrFieldCount as direct causes. ErrTrailingComma remains available but unused. ParseError wrappers, slice reuse and binary string fields remain open.

## CSV writer in go1.27.5

[Go writer.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/writer.go) supplies the buffer, delimiter, quoting and line-ending rules. [Go reader.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/reader.go) supplies validDelim. [Gown writer.gown](../src/encoding/csv/writer.gown) scans ASCII punctuation in one forward pass over shared UTF-8 strings, copies whole runs and reports the first write failure. The [native wrapper](../compiler/gownc/src/llvm/csv-writer.ll) keeps a buffered writer and two scalar settings. Error reads the remembered failure directly. Gown accepts valid text fields without NUL. Go's arbitrary string bytes and WriteAll over a nested string slice remain open. [Go writer_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/writer_test.go) informs [the native tests](../tests/pass/go-csv-writer.gown) and [Go comparison](standard-library.md#reproduce-the-csv-writer-comparison).

## JSON formatting in go1.27.5

[Go indent.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/indent.go) supplies the HTML escapes, lists of punctuation, handling of empty containers and trailing whitespace rules. [Gown indent.gown](../src/encoding/json/indent.gown) validates a borrowed slice before appending to a caller's buffer. It checks and skips quoted runs again while formatting. The second pass avoids a rollback copy. Bad input returns a fixed syntax error without Go's SyntaxError offset. HTMLEscape accepts arbitrary bytes.

[Go encode.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/encode.go) supplies MarshalIndent's two operations. Gown's [typed adapter](../compiler/gownc/src/sema/json.rs) writes the same shape as Marshal and moves the encoded bytes to a private helper. It explicitly copies the final bytes out of the local buffer. [TestCompactAndIndent, TestIndentPrefix and TestCompactSeparators](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/scanner_test.go) inform the [native cases](../tests/pass/go-json-indent.gown) and [byte comparison](standard-library.md#reproduce-the-json-formatting-comparison).

## JSON validation in go1.27.5

[Go scanner.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/scanner.go) defines the value, string, literal, numeric and container transitions for Valid. [Gown scanner.gown](../src/encoding/json/scanner.gown) groups consecutive transitions, shares the existing whitespace and hexadecimal readers and uses an owned stack of closing bytes. Object keys and colons are consumed together. A close also completes one value in the parent. The depth limit applies even when the deepest container is empty. [TestValid](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/scanner_test.go) and [TestUnmarshalMaxDepth](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/decode_test.go) supply syntax and depth cases for the [native fixture](../tests/pass/go-json-valid.gown) and [comparison](standard-library.md#reproduce-the-json-validation-comparison).

## XML element values in go1.27.5

[Go xml.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/xml/xml.go) supplies Name, Attr, StartElement, EndElement, ProcInst, SyntaxError and their value operations. [Gown tokens.gown](../src/encoding/xml/tokens.gown) replaces shared string and slice backing with independent ownership. [Go TestCopyTokenStartElement](https://github.com/golang/go/blob/go1.27.5/src/encoding/xml/xml_test.go) is exercised through the concrete Copy method in the [fixture](../tests/pass/go-xml-tokens.gown). The generic Token interface and CopyToken still need a representation for the alternatives. Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## XML text output in go1.27.5

[Go xml.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/xml/xml.go) supplies EscapeText, Escape, the XML character ranges, the nine replacement sequences and the write order. [Gown xml.gown](../src/encoding/xml/xml.gown) uses exclusive writer access and borrowed source bytes. It keeps one reusable five-byte buffer for replacements. Only the public newline-escaping mode is wired. The [invalid character and write error tests](https://github.com/golang/go/blob/go1.27.5/src/encoding/xml/xml_test.go) feed the [Gown fixture](../tests/pass/go-xml-escape.gown). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) with these ports.

## ASCII85 streams in go1.27.5

[The pinned Go implementation](https://github.com/golang/go/blob/go1.27.5/src/encoding/ascii85/ascii85.go) supplies the leading fragment, 816-byte blocks, final flush, whitespace filtering and separate pending input error. The [Gown stream implementation](../src/encoding/ascii85/stream.gown) reuses the buffer operations. The [adapter](../compiler/gownc/src/llvm/block-stream.ll) keeps two 1,024-byte areas inline, with a checked exclusive borrow of the reader or writer. The writer detects short writes and calls after close. The decoder detects invalid byte counts and limits empty reads to avoid an unbounded loop. The [native tests](../tests/pass/go-ascii85-stream.gown) include the pinned internal whitespace test.

## Hexadecimal streams in go1.27.5

[Go's hex.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/hex/hex.go) supplies the 1,024-byte staging area, complete-pair count and buffered error rules. [Gown stream methods](../src/encoding/hex/stream.gown) keep unread offsets and validate counts returned by external implementations. A short write without an error becomes io.ErrShortWrite. [LLVM storage](../compiler/gownc/src/llvm/hex-stream.ll) keeps scratch data inline. No Gown owner can acquire or free it. The adapter retains an exclusive loan of its interface until the last use.

## Variable-length integers in go1.27.5

The [binary implementation](../src/encoding/binary/varint.gown) and [boundary cases](../tests/pass/go-varint.gown) adapt [varint.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/binary/varint.go) and [varint_test.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/binary/varint_test.go). Complement a negative word before converting to unsigned so the signed minimum is representable. A shared slice decoder may inspect the eleventh byte to report overflow. The exclusive stream reader stops at ten bytes. It rejects an out-of-range integer from a Gown ByteReader. The [compiler](../compiler/gownc/src/borrowck/limits/varint.rs) tracks initialized lengths and known bytes through writes, reads and appends.

## Map and part cursors in go1.27.5

The [pull lowering](../compiler/gownc/src/sema/range/pull.rs) extends the same Go iter protocol to [maps/iter.go](https://github.com/golang/go/blob/go1.27.5/src/maps/iter.go) and [slices/iter.go](https://github.com/golang/go/blob/go1.27.5/src/slices/iter.go). Each step advances one position before reading a stored key or value. A shared map loan prevents changes that could invalidate the index. The [part scanner](../compiler/gownc/src/sema/range/parts.rs) reuses the [string](../src/strings/iter.gown) and [byte](../src/bytes/iter.gown) operations for both range and pull. Pull copies the current part into an independent result. Range retains a borrowed view. Stop and exhaustion suppress later scans. The [tests](../tests/pass/go-iter-entries.gown) cover these ownership and evaluation differences.

## No-op close in go1.27.5

[The wrapper](../compiler/gownc/src/llvm/io-nop.ll) shares [io.go](https://github.com/golang/go/blob/go1.27.5/src/io/io.go) behavior with the [ioutil.go](https://github.com/golang/go/blob/go1.27.5/src/io/ioutil/ioutil.go) forwarding entry. See the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). A private method table borrows the receiver. Only a checked Read and WriteTo pair creates a second callable slot. The wrapper can borrow an already projected io.Reader. That projection does not expose further methods. Repeated closes leave the source untouched. The [Go comparison](standard-library.md#reproduce-the-nopcloser-comparison) changes only borrow and pointer syntax.

## Offset writers in go1.27.5

[The native adapter](../compiler/gownc/src/llvm/offset.ll) and [checked operations](../src/io/offset.gown) adapt [io.go](https://github.com/golang/go/blob/go1.27.5/src/io/io.go) and [io_test.go](https://github.com/golang/go/blob/go1.27.5/src/io/io_test.go) under the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). Store a relative cursor with a borrowed WriterAt and an immutable base. Gown rejects an unrepresentable write range before calling the target. A negative or oversized returned count leaves the position unchanged. The [comparison](standard-library.md#reproduce-the-offset-writer-comparison) uses a custom WriterAt to record each access and model partial writes.

## Discard writers in go1.27.5

[The discard implementation](../src/io/discard.gown) and [comparison program](../tests/stdlib/discard.gown) adapt [io.go](https://github.com/golang/go/blob/go1.27.5/src/io/io.go) and the legacy [ioutil entry](https://github.com/golang/go/blob/go1.27.5/src/io/ioutil/ioutil.go) under the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). Each use obtains a fresh addressable receiver. An owned 8 KiB block replaces the shared Go pool for ReadFrom. Invalid counts, accumulated count overflow and repeated empty reads are errors. Forward an exposed WriterTo on a no-op closer or byte buffer before selecting the read loop.

## Buffered split functions in go1.27.5

[The port](../src/bufio/split.gown) uses [scan.go](https://github.com/golang/go/blob/go1.27.5/src/bufio/scan.go) and [scan_test.go](https://github.com/golang/go/blob/go1.27.5/src/bufio/scan_test.go) under the [Go license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). Gown borrows the input and returns independent token storage. Reuse the checked UTF-8 decoder and the [Unicode whitespace function](../src/internal/space.gown). A zero-length result stands for a missing token or a genuine blank line, distinguished in ScanLines by the advance. [The reference program](../tests/stdlib/split-funcs.gown) compares every byte.

## Scanner selection in go1.27.5

[Scanner.Scan and Split](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/scan.go) and [the upstream tests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/scan_test.go) inform [Gown token selection](../src/bufio/stream.gown), [line scanning](../src/bufio/scan.gown) and [the scanner state](../compiler/gownc/src/llvm/scanner.ll). Retain unread bytes across tokens, including the last bytes of malformed UTF-8 returned with an error. Preserve the full-buffer retry and terminal error. The reader stays exclusively borrowed. Check the four selectors before lowering, guard text conversion and reject late configuration on the control-flow graph. Custom split callbacks remain open.

## Scanner buffers in go1.27.5

[Scanner.Buffer and Scan](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/scan.go) and [TestHugeBuffer](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/scan_test.go) guide [the read loop](../src/bufio/stream.gown) and [shared split boundaries](../src/bufio/scan.gown). The caller transfers storage. The scanner uses its full capacity, compacts unread data, preserves a final read error and caps growth. It keeps offsets to avoid retaining a pointer into replaced storage. The static replacement sequence is read-only. Standalone split calls still return independent tokens.

## Buffered output in go1.27.5

The [writer](../src/bufio/writer.gown) follows [Writer in bufio.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/bufio.go#L579-L831) and [the Go tests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/bufio_test.go). Preserve counts, short-write behavior, Unicode encoding and the distinction between reader and writer errors. The [native descriptor](../compiler/gownc/src/llvm/bufio-writer.ll) owns the buffer and holds an exclusive sink loan, queued size and saved failure. Reject invalid counts and stop a zero-progress direct write. Wrapping a buffered writer creates a separate owner. The initial sink projection retains Write only. Optional underlying WriteString and ReadFrom delegation, Reset and AvailableBuffer remain open.

## Stream and file errors in go1.27.5

The [error table](../compiler/gownc/src/mir/mod.rs) uses the public names and messages from [io.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io.go), [bufio.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/bufio.go) and [scan.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/scan.go). Share [the internal OS identities](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/oserror/errors.go) across io/fs and os, retaining the existing Gown `file not found` diagnostic. Stalled copy, discard, buffer and decoder operations use one io.ErrNoProgress value. Gown disallows reassigning these package errors and still diagnoses access to consumed files before execution.

## Buffered input in go1.27.5

[The reader loop](../src/bufio/reader.gown) and [its checked descriptor](../compiler/gownc/src/llvm/bufio-reader.ll) follow [Reader in bufio.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/bufio.go#L29-L334) and [its tests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/bufio/bufio_test.go). Preserve the single-read path, unread interval, pending error, last byte and last rune size. Reject invalid read counts before any index calculation. The reader owns a separate window even around an existing buffered reader. Keep the input exclusively borrowed until the last operation, including use through another wrapper.

## Borrowed reader results in go1.27.5

Adapt [Peek, ReadSlice and ReadLine](https://github.com/golang/go/blob/go1.27.5/src/bufio/bufio.go) and the [upstream tests](https://github.com/golang/go/blob/go1.27.5/src/bufio/bufio_test.go) in [reader.gown](../src/bufio/reader.gown) and [the comparison](../tests/stdlib/reader-windows.gown). Preserve delayed errors, the offset of the first unexamined byte, and the CR rewind at a split line terminator. Gown tracks the borrowed range alongside the other results and checks the last use statically. The files retain the Go copyright and refer to the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Reading owned records and writing buffered data in go1.27.5

Adapt [collectFragments, ReadBytes, ReadString, WriteTo and writeBuf](https://github.com/golang/go/blob/go1.27.5/src/bufio/bufio.go) in [the reader](../src/bufio/reader.gown) and the [transfer checks](../tests/pass/go-reader-owned.gown) from [bufio_test.go](https://github.com/golang/go/blob/go1.27.5/src/bufio/bufio_test.go). Preserve full fragments until the final copy and validate Gown text once. Forward through the binding checked for both Read and WriteTo. Keep unread bytes on a failed write and reject short writes without errors. The separate destination ReaderFrom optimization remains open. Retain the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Custom expansion in go1.27.5

[Go env.go](https://github.com/golang/go/blob/go1.27.5/src/os/env.go) supplies the scanner, width rules and ExpandEnv delegation. [Gown env.gown](../src/os/env.gown) lends the name to `func(&string) string` and copies the owned replacement into a single output buffer. With no substitutions the result still has independent storage. The [18 original examples](https://github.com/golang/go/blob/go1.27.5/src/os/env_test.go) use a fixed lookup table in [go-expand.gown](../tests/pass/go-expand.gown). Additional checks cover a Unicode key, repeated calls, bound state, forwarded names and live output after input replacement. Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) with these files.

## Environment lookup and paths in go1.27.5

Adapt [os/env.go](https://github.com/golang/go/blob/go1.27.5/src/os/env.go), [os/file.go](https://github.com/golang/go/blob/go1.27.5/src/os/file.go), file_unix.go, file_windows.go and the two path implementations in [env.gown](../src/os/env.gown). Preserve the name scanning rules and desktop directory defaults. Tests draw on env_test.go and os_test.go. Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). New host bindings copy POSIX bytes or transcode Windows wide strings. Lookup rejects values that cannot form Gown text. Windows TempDir uses GetTempPathW. Custom expansion callbacks and environment mutation remain open.

## Embedded files in go1.27.5

Use [embed.go](https://github.com/golang/go/blob/go1.27.5/src/embed/embed.go), [the loader](https://github.com/golang/go/blob/go1.27.5/src/cmd/go/internal/load/pkg.go) and [embed_test.go](https://github.com/golang/go/blob/go1.27.5/src/embed/internal/embedtest/embed_test.go) for directive syntax, exact files, sorted names, binary search and independent reads. [Gown's FS](../src/embed/embed.gown) uses parallel immutable descriptor arrays and copies the chosen result. Each text binding requires valid Gown text. An explicit [loader](../cmd/gown/src/project.rs) supplies file bytes. Retain the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

The [matcher](../compiler/gownc/src/embed.rs) adapts the star, question mark and character classes in [path.Match](https://github.com/golang/go/blob/go1.27.5/src/path/match.go). The [walk](../cmd/gown/src/project/embedded.rs) follows `resolveEmbed` and the [module name rules](https://github.com/golang/go/blob/go1.27.5/src/cmd/vendor/golang.org/x/mod/module/module.go). Gown uses its own `gown.mod` boundary and Rust's Unicode alphabetic predicate. It rejects backslashes, trailing spaces and project control directories, and never follows embedded links. The desktop comparison covers directory contents, direct wildcard matches, hidden files and single Unicode matches.

## Embedded directory entries in go1.27.5

[ReadDir](../src/embed/embed.gown) adapts [embed.go](https://github.com/golang/go/blob/go1.27.5/src/embed/embed.go). Gown stores only file paths and finds the lower bound of the directory prefix. It gathers immediate children and sorts their names. [The entry methods](../src/io/fs/readdir.gown) follow [readdir.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/readdir.go) and [format.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/format.go). Each Gown entry owns a metadata record. FileInfoToDirEntry takes ownership. Info returns a fresh snapshot. [The comparison](standard-library.md#reproduce-the-embedded-directory-comparison) combines the nested directories in [embed_test.go](https://github.com/golang/go/blob/go1.27.5/src/embed/internal/embedtest/embed_test.go) with the entry checks in [readdir_test.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/readdir_test.go).

## Opening embedded files in go1.27.5

[Open and its handle methods](../src/embed/open.gown) adapt [embed.go](https://github.com/golang/go/blob/go1.27.5/src/embed/embed.go). [Borrowed file interfaces](../src/io/fs/file.gown) use the method sets in [fs.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/fs.go) and the direct provider branches in [readfile.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/readfile.go) and [readdir.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/readdir.go). A Gown function cannot return a borrowed interface by value. The concrete handle owns its snapshot and supports interface projection during a call. The direct filesystem interfaces require the corresponding method and omit Go's embedded FS. The general Open fallback and structured PathError wrappers remain open.

The [native program](../tests/pass/go-embed-open.gown) adapts the offset checks from [embed_test.go](https://github.com/golang/go/blob/go1.27.5/src/embed/internal/embedtest/embed_test.go) and the directory checks from [testfs.go](https://github.com/golang/go/blob/go1.27.5/src/testing/fstest/testfs.go). [The additional comparison](standard-library.md#reproduce-the-embedded-handle-comparison) includes invalid seek origins and reads at the end of a file.

## File metadata in go1.27.5

[The Gown helpers](../src/io/fs/stat.gown) reuse the method calls from [stat.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/stat.go) and [readlink.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/readlink.go). Gown checks the borrowed provider's methods before lowering the call. Return a concrete FileInfo or owned link text with an error. The direct interfaces omit the Go method that returns a dynamic file handle.

[The embedded provider](../src/embed/open.gown) supplies the three methods directly. Look up base names, lengths, directories and modes as in [embed.go](https://github.com/golang/go/blob/go1.27.5/src/embed/embed.go). This avoids constructing the owned file or directory snapshot that Gown's Open would return. The loader excludes links. Mirror Go's no-link behavior by using Stat for Lstat and returning ErrInvalid for ReadLink. The API currently returns the underlying cause directly. The full PathError object and runtime method selection for other file systems remain open.

[Provider checks](../tests/pass/go-fs-stat.gown) adapt [stat_test.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/stat_test.go) and [testfs.go](https://github.com/golang/go/blob/go1.27.5/src/testing/fstest/testfs.go). See the [comparison](standard-library.md#reproduce-the-file-metadata-comparison), [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Directory walks in go1.27.5

[Go walk.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/walk.go) supplies the preorder recursion, directory retry callback, error identities and skip rules in [Gown walk.gown](../src/io/fs/walk.gown). The [Go tests](https://github.com/golang/go/blob/go1.27.5/src/io/fs/walk_test.go) inform the [tree and error checks](../tests/pass/go-fs-walk.gown) and [differential trace](../tests/stdlib/fs-walk.gown). Keep the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) with these ports.

Gown uses a borrowed pair of direct provider methods. The caller lends the path and entry for one synchronous visit. A failed root lookup passes a zero entry because a borrowed DirEntry needs backing storage. The caller checks the error first. The walker discards invalid children before joining paths. The compiler checks the resolved entry type, receiver loan and call lifetime. The provider supplies lexical order and decides how to follow the initial Stat.

## File system patterns in go1.27.5

[Slash matching](https://github.com/golang/go/blob/go1.27.5/src/path/match.go) and [host matching](https://github.com/golang/go/blob/go1.27.5/src/path/filepath/match.go) both finish parsing a chunk after a mismatch. The [shared matcher](../src/path/match.gown) stops reading the borrowed name at that point. Only the slash implementation validates the remaining chunks. [The updated test](../tests/pass/go-path-match.gown) covers the original table and malformed suffixes from [match_test.go](https://github.com/golang/go/blob/go1.27.5/src/path/match_test.go).

[Glob](../src/io/fs/glob.gown) adapts [glob.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/glob.go) and [its tests](https://github.com/golang/go/blob/go1.27.5/src/io/fs/glob_test.go). Use the direct ReadDirFS route, inspect the parent for a literal and replace recursive prefix matching with an iterative traversal. The provider lends access to the directory. Each result owns its bytes. Ignore partial listings returned with errors and reject invalid child names before joining paths. The [pinned comparisons](standard-library.md#reproduce-the-pattern-comparisons) use the [Go license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Additional io interfaces in go1.27.5

[The compiler signatures](../compiler/gownc/src/sema/resources.rs) and [native tests](../tests/pass/go-io-writers.gown) adapt [io.go](https://github.com/golang/go/blob/go1.27.5/src/io/io.go) and [io_test.go](https://github.com/golang/go/blob/go1.27.5/src/io/io_test.go) under the [Go license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). These additions bring the table to 22 public interfaces from io.go. WriteByte uses the checked integer representation shared with bytes.Buffer. Direct string writes require a concrete writer with both borrowed signatures. After conversion to io.Writer, Gown retains only the projected method set. [The comparison](standard-library.md#reproduce-the-stream-writer-comparison) translates receiver and parameter spelling and narrows the known byte in Go.

## Host path localization in go1.27.5

[local.gown](../src/path/filepath/local.gown) adapts [path.go](https://github.com/golang/go/blob/go1.27.5/src/internal/filepathlite/path.go), [path_unix.go](https://github.com/golang/go/blob/go1.27.5/src/internal/filepathlite/path_unix.go) and [path_windows.go](https://github.com/golang/go/blob/go1.27.5/src/internal/filepathlite/path_windows.go) with cases from [path_test.go](https://github.com/golang/go/blob/go1.27.5/src/path/filepath/path_test.go). See the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). Both io/fs and filepath share a [borrowed component scan](../src/internal/fs-path.gown). A depth counter avoids allocating a cleaned path for IsLocal. The [Windows binding](../compiler/gownc/src/llvm/filepath-windows.ll) checks a suffixed device name in a temporary NUL-terminated UTF-16 buffer. The compiler emits the Windows import library directive with the call. Other hosts never query that library.

## File paths and mode flags in go1.27.5

[fs.gown](../src/io/fs/fs.gown) and [its path cases](../tests/pass/go-fs.gown) adapt [fs.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/fs.go) and [fs_test.go](https://github.com/golang/go/blob/go1.27.5/src/io/fs/fs_test.go) under the [Go license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). A byte scan over borrowed UTF-8 compares complete components. Named scalar types use a one-word record here. The package export maps its constructor to `fs.FileMode` for checked conversion from `uint32`. The [comparison](standard-library.md#reproduce-the-file-mode-comparison) removes only the Gown raw-word selector for Go. The type does not depend on host permission constants.

## Default logger in go1.27.5

The [package functions](../src/log/default.gown) and [comparison](../tests/stdlib/default-log.gown) adapt [log.go](https://github.com/golang/go/blob/go1.27.5/src/log/log.go) and [log_test.go](https://github.com/golang/go/blob/go1.27.5/src/log/log_test.go) under the [Go license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS). Reuse the local logger's record assembly. Gown publishes an immutable literal descriptor and flag bits through separate atomic operations. The [host adapter](../compiler/gownc/src/llvm/log-default.ll) uses descriptor 2 and checks the count. File lookup, a shared mutable writer, process termination and panic helpers remain open.

## Local loggers in go1.27.5

Adapt [log.go](https://github.com/golang/go/blob/go1.27.5/src/log/log.go) and [log_test.go](https://github.com/golang/go/blob/go1.27.5/src/log/log_test.go). [The Gown package](../src/log/log.gown) renders a header with the time package and submits one complete record. [The native descriptor](../compiler/gownc/src/llvm/logger.ll) holds the moved prefix and a nonescaping writer. An exclusive loan prevents concurrent mutation. [The compiler](../compiler/gownc/src/sema/formatting.rs) reuses the fmt argument order and spacing rules. File flags currently return an explicit error from Output. See the [output comparison](standard-library.md#reproduce-the-logger-comparison), [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Numeric FlagSet values in go1.27.5

Adapt [flag.go](https://github.com/golang/go/blob/go1.27.5/src/flag/flag.go) and [flag_test.go](https://github.com/golang/go/blob/go1.27.5/src/flag/flag_test.go). The [shared set](../src/flag/flag.gown) stores normalized spellings and owns all keys. Accessors borrow it again. Init retains declarations. Uint and Uint64 use the same width on all three desktop targets. [The std implementation](../src/flag/float.gown) can import decimal services. [The alloc implementation](../src/flag/alloc.gown) leaves Float64 out. Gown preserves the old value on failed conversion and leaves process exit to the caller. See [the comparison](standard-library.md#reproduce-the-flagset-comparison), [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Printing to writers, buffers and standard output in go1.27.5

Adapt [print.go](https://github.com/golang/go/blob/go1.27.5/src/fmt/print.go) and [fmt_test.go](https://github.com/golang/go/blob/go1.27.5/src/fmt/fmt_test.go). The [checked argument lowering](../compiler/gownc/src/sema/formatting.rs) applies the doPrint and doPrintln spacing rules. [The shared formatter](../src/fmt/format.gown) writes into a moved destination or a temporary owner. The latter is borrowed exactly once by an exclusive writer. [The console adapter](../src/fmt/print.gown) uses [a fixed precision-bounded native format](../compiler/gownc/src/llvm/stdout.ll) to report counts and failures. The compiler keeps the console helper private and out of alloc builds. See [the comparison](standard-library.md#reproduce-the-output-comparison), [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Appending numbers and quoting strings in go1.27.5

Adapt [itoa.go](https://github.com/golang/go/blob/go1.27.5/src/internal/strconv/itoa.go), [ftoa.go](https://github.com/golang/go/blob/go1.27.5/src/internal/strconv/ftoa.go), [quote.go](https://github.com/golang/go/blob/go1.27.5/src/strconv/quote.go) and [utf8.go](https://github.com/golang/go/blob/go1.27.5/src/unicode/utf8/utf8.go). The [integer implementation](../src/strconv/parse.gown) reverses only appended digits in place. The [float adapter](../src/strconv/float.gown) borrows the decimal formatter's result until copying finishes. [Quotes](../src/strconv/quote.gown) use the existing Unicode tables and [AppendRune](../src/unicode/utf8/utf8.gown). The internal decoder advances an index. Only public text results allocate independent owners. Escaped bytes are validated together before making a Gown string. See [the numeric comparison](standard-library.md#reproduce-the-numeric-append-comparison), [the quoting comparison](standard-library.md#reproduce-the-quoting-comparison), [license](../src/strconv/LICENSE) and [patent grant](../src/strconv/PATENTS).

## Inspecting errors in go1.27.5

Adapt [Unwrap and AsType](https://github.com/golang/go/blob/go1.27.5/src/errors/wrap.go) and [TestUnwrap and TestAsType](https://github.com/golang/go/blob/go1.27.5/src/errors/wrap_test.go). The [LLVM error helpers](../compiler/gownc/src/llvm/error.ll) strip a single prefix. The [type checker](../compiler/gownc/src/sema/errors.rs) resolves package aliases and reuses the concrete descriptor checks from errors.As. The result slot is zeroed per invocation and cannot escape. Gown returns the existing status for the error target and keeps only the most recent formatting prefix. See [the adapted tests](../tests/pass/go-error-inspection.gown), [the Go comparison](standard-library.md#reproduce-the-error-inspection-comparison) and [the license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

## Pulling slice sequences in go1.27.5

The [Gown implementation](../src/iter/iter.gown) follows [iter.go](https://github.com/golang/go/blob/go1.27.5/src/iter/iter.go) and [slices/iter.go](https://github.com/golang/go/blob/go1.27.5/src/slices/iter.go). The [compiler](../compiler/gownc/src/sema/range/pull.rs) lowers a directly recognized producer into one shared view and a private position. Advancing needs no suspended Go stack. Stop sets a terminal position and a deferred stop has no observable work outside the local frame. Local functions cannot escape or run in other tasks. The [cases](../tests/pass/go-iter-pull.gown) adapt the sequential, immediate stop and repeated stop behavior in [pull_test.go](https://github.com/golang/go/blob/go1.27.5/src/iter/pull_test.go). Arbitrary yield callbacks, panic propagation and goroutine exit are outside the current implementation.

## Special cases and first nonzero values in go1.27.5

The [special case port](../src/unicode/casetables.gown) takes the four overrides from [casetables.go](https://github.com/golang/go/blob/go1.27.5/src/unicode/casetables.go) and the fallback from [letter.go](https://github.com/golang/go/blob/go1.27.5/src/unicode/letter.go). Both predefined tables use the same overrides. As in Go's [strings](https://github.com/golang/go/blob/go1.27.5/src/strings/strings.go) and [bytes](https://github.com/golang/go/blob/go1.27.5/src/bytes/bytes.go), each special conversion maps one rune at a time. The compiler binds the requested method when it checks the table argument.

The [scalar helpers](../src/cmp/cmp.gown) and [slice and text helpers](../src/cmp/or.gown) adapt Or in [cmp.go](https://github.com/golang/go/blob/go1.27.5/src/cmp/cmp.go) and its [tests](https://github.com/golang/go/blob/go1.27.5/src/cmp/cmp_test.go). The [compiler](../compiler/gownc/src/sema/cmp.rs) evaluates all arguments before comparing any pair. Direct scalar calls avoid constructing a slice. Expanding a string slice moves the selected item out using Exchange and releases the rest. The compiler links only the helpers used by a call.

## Building and replacing strings in go1.27.5

The [Builder port](../src/strings/builder.gown) adapts [builder.go](https://github.com/golang/go/blob/go1.27.5/src/strings/builder.go) and its [tests](https://github.com/golang/go/blob/go1.27.5/src/strings/builder_test.go). A private initialized byte slice and a used length replace the unsafe self pointer, copy guard and uninitialized capacity. Grow follows the double-capacity-plus-request rule when it fits. Automatic Gown moves invalidate the previous owner. String validates the written prefix and returns an independent snapshot. The checker recognizes the bundled record by its nominal identity.

The [Replacer port](../src/strings/replacer.gown) follows the priority, progress and streaming rules of [genericReplacer.WriteString](https://github.com/golang/go/blob/go1.27.5/src/strings/replace.go) and [replace_test.go](https://github.com/golang/go/blob/go1.27.5/src/strings/replace_test.go). The owned pair slice is scanned in argument order. There is no lazy shared state. Empty keys may insert only at rune boundaries because inserting between continuation bytes can create invalid text. Silent short writes return io.ErrShortWrite. [The tests](../tests/pass/go-builder.gown) cover these Gown-specific decisions separately from the common Go corpus.

## String and byte cuts in go1.27.5

Adapt [strings.go](https://github.com/golang/go/blob/go1.27.5/src/strings/strings.go) and [bytes.go](https://github.com/golang/go/blob/go1.27.5/src/bytes/bytes.go) using the existing Gown search, replacement and UTF-8 primitives. Explicit Clone calls separate the results from the caller and from one another. The [byte port](../src/bytes/cut.gown) preserves Go's one replacement per invalid run. The [string port](../src/strings/cut.gown) can omit that scan because Gown validates strings at construction. The [compiler](../compiler/gownc/src/borrowck/limits/cut.rs) propagates proven lengths from the same search facts as Index and LastIndex. Compare the [ported cases](../tests/pass/go-cuts.gown) and [differential probe](../tests/stdlib/cuts.gown) with the upstream strings and bytes tests.

## String and byte sequences in go1.27.5

The [Go strings implementation](https://github.com/golang/go/blob/go1.27.5/src/strings/iter.go) and [Go bytes implementation](https://github.com/golang/go/blob/go1.27.5/src/bytes/iter.go) define the five producers. The [Gown string](../src/strings/iter.gown) and [byte](../src/bytes/iter.gown) scanners return a pair of bounds and the next position. Stop when the start is negative. A successful split at the end must be followed by one final empty piece. A line ending at the same position has no such piece.

The [compiler](../compiler/gownc/src/sema/range/parts.rs) binds each part as a shared view of its source. It keeps temporary inputs in the loop scope so early returns release them. A consumer that retains parts copies each piece into an independent owner. The [native cases](../tests/pass/go-part-sequences.gown) follow Go's [strings tests](https://github.com/golang/go/blob/go1.27.5/src/strings/strings_test.go) and [bytes tests](https://github.com/golang/go/blob/go1.27.5/src/bytes/bytes_test.go).

## Sequence consumers in go1.27.5

The [Go implementation](https://github.com/golang/go/blob/go1.27.5/src/slices/iter.go) supplies AppendSeq, Collect, Sorted, SortedFunc and SortedStableFunc. The [compiler](../compiler/gownc/src/sema/range/collect.rs) consumes the same projections as a range loop. Collect can allocate once because the supported source lengths are known at run time. AppendSeq takes the destination before borrowing its source and appends in order. A collected string receives its own allocation while its original map entry or slice element stays borrowed.

The [Gown sorting specializations](../src/slices/iter.gown) use the existing string heap ordering from [sort](../src/sort/sort.gown) and a fixed count table for the byte domain. A descriptor swap transfers text without duplicating it. Both public sorting paths share these functions. Compare against the [pinned iteration tests](https://github.com/golang/go/blob/go1.27.5/src/slices/iter_test.go) and the [independent output comparison](standard-library.md#reproduce-the-sequence-consumer-comparison).

## Map predicates and immediate iteration in go1.27.5

[Go maps/iter.go](https://github.com/golang/go/blob/go1.27.5/src/maps/iter.go) and [slices/iter.go](https://github.com/golang/go/blob/go1.27.5/src/slices/iter.go) supply projection, direction, stopping and clipping rules. [Range lowering](../compiler/gownc/src/sema/range.rs) lends the original source and uses ordinary loop edges for termination, break and continue. [Chunk views](../compiler/gownc/src/llvm/slice-chunk.ll) clamp the last range before adding the offset. The returned capacity is the number of exposed elements.

[Go maps.go](https://github.com/golang/go/blob/go1.27.5/src/maps/maps.go) supplies DeleteFunc. [Gown filtering](../compiler/gownc/src/llvm/map-delete.ll) walks backward through dense slots. Moving the last remaining entry to fill a hole cannot cause another predicate call on that entry. Text keys are borrowed during the call and released on deletion. The [package rules](../compiler/gownc/src/sema/maps.rs) route immediate All sequences to the checked Copy and Clone paths. These duplicate dynamic text keys and preserve inline integers. Source notices accompany the [iteration tests](../tests/pass/go-map-iterations.gown).

## Slice edits in go1.27.5

The [integer editing functions](../src/slices/edit.gown) use Go's [slices.go](https://github.com/golang/go/blob/go1.27.5/src/slices/slices.go) and [tests](https://github.com/golang/go/blob/go1.27.5/src/slices/slices_test.go). Insert and Delete use Replace with an empty range or an empty replacement. Consuming both owners excludes Go's overlap cases between the replacement and the destination. A growing suffix still moves backward. A shrinking suffix moves forward and the obsolete tail is cleared. Filtering starts at the first match. Compaction keeps the first member of each run. Repeat grows the initialized prefix in blocks.

A [private operation](../compiler/gownc/src/llvm/slice-owner.ll) shortens an existing owner after checking the new length. Clip also lowers the visible capacity without releasing the allocation. Public Gown slice expressions remain borrows. The [static checks](../compiler/gownc/src/borrowck/limits/slice_edits.rs) use the same capacity limit as the allocator and retain only proven result dimensions. Concat moves the inputs through a variadic collection. The caller can pass explicit clones to retain the originals. Keep the Go [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS) with the adapted source.

## Lists and rings in go1.27.5

[Go list.go](https://github.com/golang/go/blob/go1.27.5/src/container/list/list.go) supplies the circular sentinel, neighbor updates, ordered extension and same-element move rules. [Gown list](../src/container/list/list.gown) keeps a single owned slice of slots. Each handle records a slot, a generation and a [list identity](../compiler/gownc/src/llvm/list-identity.ll). Reinitialization changes identity. Removed slots can be reused safely. An element read takes the owner explicitly. Self-extension would overlap exclusive and shared arguments.

[Go ring.go](https://github.com/golang/go/blob/go1.27.5/src/container/ring/ring.go) supplies the traversal direction, link order and modular removal count. [Gown ring](../src/container/ring/ring.gown) holds a single cursor with explicit transfer between independent rings. A whole-turn unlink leaves the source unchanged and yields an empty ring. This avoids returning a second owner of the same cycle. The [reference probe](standard-library.md#reproduce-the-list-and-ring-comparison) compares observable ordering with Go.

## Sorting and heaps in go1.27.5

The [interface algorithms](../src/sort/interface.gown) adapt [sort.go](https://github.com/golang/go/blob/go1.27.5/src/sort/sort.go) and [zsortinterface.go](https://github.com/golang/go/blob/go1.27.5/src/sort/zsortinterface.go). Keep pattern-defeating quicksort, its pivot selection and heap fallback, and the stable in-place merge. Use exclusive interface borrows during mutation, explicit unsigned shifts for pattern breaking and temporary locals for returned index pairs. String slice sorting uses the heap fallback with owned string exchanges. The [heap implementation](../src/container/heap/heap.gown) follows [heap.go](https://github.com/golang/go/blob/go1.27.5/src/container/heap/heap.go). Expand the embedded sort method set, accept integer items and test the parent bound before computing child indices. The [comparison](standard-library.md#reproduce-the-sorting-and-heap-comparison) covers the output and tie order.

## Map hashing in go1.27.5

The [public API](https://github.com/golang/go/blob/go1.27.5/src/hash/maphash/maphash.go) supplies the 128-byte grouping, reset, independent clone and little-endian sum. The [64-bit Go fallback](https://github.com/golang/go/blob/go1.27.5/src/internal/runtime/maps/runtime_hash64.go) uses multiply and XOR. The [Gown implementation](../src/hash/maphash/hash64.gown) reads checked slices and multiplies through math/bits. Store the four runtime keys in each private seed. The [Windows provider](../compiler/gownc/src/llvm/maphash-seed-windows.ll) uses rand_s. [Ubuntu and macOS](../compiler/gownc/src/llvm/maphash-seed-posix.ll) use getentropy. A host failure traps before a value is used. Only the bundled package can invoke the seed source. The [Go grouping tests](https://github.com/golang/go/blob/go1.27.5/src/hash/maphash/maphash_test.go) inform the [native cases](../tests/pass/go-maphash.gown). Compare behavior across public calls, then [match the integer fallback with test keys](standard-library.md#reproduce-the-map-hash-comparison).

## Streaming checksums in go1.27.5

Use the [Go hash interfaces and implementations](https://github.com/golang/go/tree/go1.27.5/src/hash). The [Gown method sets](../src/hash/hash.gown) expand embedded interfaces into explicit borrowed methods. The [FNV implementation](../src/hash/fnv/fnv.gown) uses Go's offset bases, primes, order of XOR and multiplication, and high and low words. The [Adler-32](../src/hash/adler32/adler32.gown) running sum preserves Go's reduction interval. The [32-bit](../src/hash/crc32/crc32.gown) and [64-bit](../src/hash/crc64/crc64.gown) CRC digests retain the polynomial in the owner and compute each reflected entry on demand. Every sum appends in big-endian order using [encoding/binary](../src/encoding/binary/binary.gown). The [comparison fixture](../tests/pass/go-checksums.gown) uses values observed on the pinned Go build.

The [six encoding interfaces](../src/encoding/encoding.gown) follow [encoding.go](https://github.com/golang/go/blob/go1.27.5/src/encoding/encoding.go). The digest state identifiers, lengths and CRC table checksums follow the binary marshaling methods in the pinned packages. Gown generates each table entry on demand, writes the same big-endian bytes and validates the saved state before assignment. The [Go state generator](../tests/stdlib/hashstate/main.go) supplies the independent expected values.

## Base64 in go1.0.1

The current [Go 1.27.5 Base64 code](https://github.com/golang/go/blob/go1.27.5/src/encoding/base64/base64.go) supersedes the earlier padding and error checks. Preserve complete groups before trailing data, skip CR and LF between padding bytes, support both raw alphabets and move the append destination. The following paragraphs describe the original port.

[The tagged implementation](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/base64/base64.go) supplies the alphabets, sizing formulas, bit groups, padding and failure offsets for the [Gown package](../src/encoding/base64/base64.gown). The two unavailable mutable package globals become statically checked package member calls. A digit calculation replaces the two tables for these fixed alphabets. Encoding writes the last byte of each group first. Decoding uses the original byte index to distinguish wrong and missing padding and returns the output prefix on failure. A shortened result from `DecodeString` needs independent storage to survive cleanup of the working buffer.

The [tagged tests](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/encoding/base64/base64_test.go) provide 18 pairs, all nine malformed inputs and nine newline forms in the [fixture](../tests/pass/go-base64.gown). Keep the original [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS). The new offsets also apply to ASCII85. Typed inspection uses the existing Gown `errors.As` convention. Custom encodings, first-class encoding values, streaming constructors and dedicated `Error()` methods remain open.

## Forwarding multiple results in go1.0.1

The [ORETURN check](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/typecheck.c#L1460) and [ascompatte](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/gc/walk.c#L1422) in the 2009 Go compiler treat a sole multi-result call as an ordered result list. The [Gown checker](../compiler/gownc/src/sema/mod.rs) uses its existing call lowering and typed result temporaries. Each result must match exactly. Cleanup releases only the surrounding locals. The [compiler tests](../compiler/gownc/tests/results.rs) and [owner fixture](../tests/pass/results.gown) cover transfers and mismatches. See [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Import cycles in go1.27.5

Adapt [PackageError.Error and ImportStack.Pkgs](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/go/internal/load/pkg.go#L463-L492) to [Gown’s iterative traversal](../compiler/gownc/src/sema/sources.rs). Read the selected import in each active frame only when reporting a cycle. Keep the first closing edge as the primary source location. The package loader resolves exact requirements locally before consulting any unversioned snapshot. Check the [installed module](testing.md#reproducible-local-modules) without a checkout or network fetch.

## Repository snapshots in go1.0.1

The [Go selectTag loop](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/get.go#L340) ignores the installed version and searches for `go1`. Its [active case](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/tag_test.go#L89) includes 35 candidate labels. Earlier numeric, weekly and release comparisons are commented out in the source. The [dynamic lookup](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/cmd/go/vcs.go#L422) checks for a slash and a dot in the leading hostname before contacting a server.

The [Gown selector](../cmd/gown/src/project/repository.rs) applies those decisions to already materialized snapshots under the [package root](../cmd/gown/src/project.rs). It follows the existing `PATH@VERSION` layout, using `PATH@go1` for the matching checkout and plain `PATH` for the default. Actual directory names preserve case even on case-insensitive hosts. Local module names, mapped files and explicit version pins keep their own rules. Network retrieval, metadata discovery, installation and VCS updates remain open. No operation here changes a release tag. Keep [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS) with this work.

## Joining slash paths in go1.0.1

[Join](../src/path/join.gown) and its [test program](../tests/pass/go-path-join.gown) follow the [tagged implementation](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/path.go) and [argument forwarding table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/path_test.go). See the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Determine the first nonempty component and joined size in one pass. Copy the components and separators into a single buffer, then clean the slash path. Each package supplies its own separator and cleaning function.

Gown's earlier two-argument form borrowed both inputs. The tagged signature accepts a variadic tail, which Gown passes as an owned slice. For a caller that needs both names after the call, write `path.Join(strings.Clone(dir), strings.Clone(file))`. No package-specific rule changes how a shared input or a moved argument is checked.

## Slash path matching in go1.0.1

[Match and its helpers](../src/path/match.gown) follow the tagged [matching algorithm](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/match.go) and [table](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/match_test.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Carry byte offsets into the two shared strings so each star retry can follow the original byte order without constructing an invalid UTF-8 substring. The decoder handles the one-byte replacement case when a retry starts inside a code point. The earlier version returned immediately on a mismatch. The [go1.27.5 matcher](#file-system-patterns-in-go1275) now checks additional syntax. Expose a single sentinel for the import, including aliased imports.

## Host paths in go1.0.1

The two path changes in the first patch document the trailing separator rule for [slash paths](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/path.go) and [host paths](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path.go). Retain [path.Clean](../src/path/path.gown) and reuse its backtracking loop after removing the volume and normalizing separators. The [host implementation](../src/path/filepath/path.gown) adapts the tagged lexical operations, including the original [Windows volume scan](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_windows.go) and [Unix rules](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_unix.go). It builds independent strings except for the borrowed `Ext` suffix. The volume is never part of the backtracking window. `Rel` compares complete components and uses static errors.

The [host cases](../tests/pass/go-filepath.gown) derive from [the tagged tables](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path_test.go). Check host-specific byte values and expected strings independently. The [shared Join](../src/path/join.gown) uses the host separator from the [tagged path code](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/path.go). The [shared matcher](../src/path/match.gown) follows [host matching](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/match.go) and [the original Windows exclusions](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/path/filepath/match_test.go). Each package has a distinct `ErrBadPattern` identity. [Prefix matching](#mapping-strings-in-go101) uses simple case conversion on Windows. Filesystem traversal, absolute path expansion and symbolic link resolution remain open. Include [LICENSE](../upstream/go1.0.1/LICENSE) and [PATENTS](../upstream/go1.0.1/PATENTS).

## Choose the source

Begin each [work item](go-implementation-plan.md) with its named source and related tests at the pinned commit. Read the [Go 1.27 release notes](https://go.dev/doc/go1.27) and [subsequent patch entries](https://go.dev/doc/devel/release#go1.27.0). Compare against existing Gown behavior. For example, item 03 compares the current [multi-reader](https://github.com/golang/go/blob/go1.27.5/src/io/multi.go) and its [EOF tests](https://github.com/golang/go/blob/go1.27.5/src/io/multi_test.go) with [Gown stream helpers](../src/io/copy.gown).

When a Go file cannot be used directly, port the relevant algorithm and test cases. Write new code only for the parts that require a different implementation. Record the upstream path and symbol, the Gown destination and why ownership, borrowing, cleanup or the native boundary required each difference.

The Go 1.27.5 references below document the origin of existing Gown code. Verify the [inherited behavior](go-language-plan.md#inherited-work) before claiming coverage. Track both the original port and its current comparison.

Start with the narrowest working unit. Inspect its imports, generated inputs, initialization, target assumptions, memory model, build tags and license. Compare it with the smallest example required by Gown. Record the source path and commit before editing. Do not fetch from a moving branch during a build.

| Reuse option, in preferred order | Example | What to preserve |
|---|---|---|
| Use the upstream file or data unchanged | A channel regression, parsing cases, test vectors or a lookup table | Exact bytes, upstream path, commit, applicable notices and expected results |
| Adapt at the boundary | Supply fixed input to an upstream test or translate a test runner's assertions | Original operation, order, edge cases and failure conditions |
| Port the relevant code | Carry over a parser rule or algorithm into Rust, Gown or a runtime helper | Original logic, invariants, attribution and independent comparison cases |
| Replace only incompatible parts | Ownership transfer, loan checking, LLVM lowering, task stack management or host ABI | Document the incompatibility, the changed behavior and its regression test |

Use an existing implementation when it fits. Add missing checks, remove dependencies that conflict with the target and modify the smallest necessary surface. Avoid a parallel implementation when an existing Gown component already supplies the required behavior. Preserve upstream originals separately from adaptations so the next patch can be reviewed against the same base.

## Boundaries that affect reuse

- **Ownership.** Copying a reference in Go can preserve aliases. In native Gown, preserve the declared ownership and borrowing contract. Reject invalid moves and escaping loans before emitting code. Never hide a copy to make a port pass.
- **Compiler.** Keep Rust safety guarantees, typed MIR, source locations and the common validation path. A Go front-end rule can supply cases and logic even when the surrounding AST is different.
- **Runtime.** Check access to Go runtime internals, collector barriers, stack maps, goroutine state and assembly before porting. The [Go scheduler](https://go.dev/src/runtime/proc.go) depends on [runtime structures](https://go.dev/src/runtime/HACKING.md). Reuse its applicable algorithms and tests. Adapt scheduling and cleanup where the native stack and ownership model differ.
- **Build.** Preserve offline builds, native host linking and the `core`, `alloc` and `std` boundaries. Keep any reference compiler isolated from ordinary Gown builds. Reusing source does not automatically add Go package resolution or require linking the Go runtime.
- **Validation.** Run applicable upstream examples and the matching Gown tests. Record expected outputs, rejects and deliberate differences. Verify source locations, cleanup paths, optimization levels and [host results](testing.md#desktop-acceptance). Distinguish an unchanged upstream run, a ported case and an independently written regression.

## Systems programming

Gown aims to give developers the control over bytes, layout, memory and native interfaces familiar from C and C++. Work within the [current plan](release-plan.md) first. The following examples distinguish existing behavior from future design.

| Area | Gown decision | Verification |
|---|---|---|
| Ownership and borrowing | Copy small values. Move owners. Use `&T` for shared reads and `&mut T` for exclusive access. Track the origin of returned views. | Compile the [buffer round trip](../examples/channel-transfer.gown) and reject [sender reuse](../tests/fail/channel-moved.gown) at the next access. |
| Deterministic cleanup | Pair resource acquisition and release on normal returns, early returns and canceled worker exits. No hidden clone or mandatory tracing collector. | Count live owners and releases. Check both deferred cleanup and explicit close errors. |
| Binary operations | Keep bounds checks for borrowed buffers. Extend [word access](../examples/write-word.gown) with the [0.8.0 integer and bit operations](release-plan.md#080-integer-widths-and-binary-data). | Compare bytes at unaligned offsets in both orders. Reject invalid constant shifts and conversions. |
| Layout and ABI | Use explicit size, alignment and lifetime contracts for native layouts and the [C boundary](platform-abi.md). The 0.20.0 work expands the interface. | Compare offsets, sizes, return values and release responsibility with a C fixture on each desktop host. |
| Raw storage | Keep allocation policy, pointer arithmetic, alignment, aliasing and lifetime obligations visible. Require the [Gown safety boundary](language.md#scoped-raw-access) for raw dereferences. | [Scoped access tests](../compiler/gownc/tests/raw.rs) reject unauthorized access. Keep Rust's ban on unsafe code in the compiler. |

The last row is a design direction. It introduces no syntax in the current compiler. Direct C++ ABI support and embedded targets stay outside 1.0.0. A stable C interface can still connect a native library to Gown.

## Example adaptation

A Go implementation may pass a slice descriptor with shared access to the same storage. Preserve the algorithm while adapting its data flow. A read-only helper can borrow the input. A writer must have exclusive access for the duration of the write. A task taking a buffer receives its owner. A caller needing an independent copy requests one explicitly. Preserve diagnostics and source locations for violations.

The [Go channel relay](scheduler.md#upstream-channel-chain) demonstrates test reuse. A port of runtime code must also identify the actual upstream functions, what changed in their data structures and which checks cover the transferred logic. Count implementation reuse and test reuse separately.

## Integer operations

Gown 0.8.0 uses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. The [parser](../compiler/gownc/src/frontend/mod.rs) adapts the operator groups in [Token.Precedence](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/token/token.go). Gown parses short-circuit operators separately. [Compiler tests](../compiler/gownc/tests/bits.rs) distinguish address-taking from masking and check constant overflow, negative counts and full-width shifts.

The [integer range checks](../compiler/gownc/src/integer.rs) port the signed and unsigned cases of [representableConst](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/types/const.go) from that same revision. Gown uses an exact 128-bit intermediate for the eight integer ranges. The same limits drive the [constant evaluator](../compiler/gownc/src/sema/constants.rs), known-value diagnostics and runtime guards. [Boundary tests](../compiler/gownc/tests/widths.rs) cover narrowing, sign changes and the upper half of `uint64`.

The [binary package](../src/encoding/binary/binary.gown) ports the little- and big-endian read, write and append functions for 16-, 32- and 64-bit words from [binary.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/binary/binary.go). Each byte is selected with the upstream shift and an explicit mask to keep checked narrowing safe. The first store touches the last required index, so short input fails before any mutation. The reader borrows, the writer borrows exclusively and append consumes the buffer. See the [byte-order tests](../compiler/gownc/tests/byte_order.rs), [license](../src/encoding/binary/LICENSE) and [patent notice](../src/encoding/binary/PATENTS).

The [unaligned packet](../examples/packets.gown) uses the unsigned fields of `s` in [binary_test.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/binary/binary_test.go). [The expected output](../tests/smoke.py) uses bytes 15 through 29 at zero-based offsets in the upstream `big` and `little` arrays. The first byte is a sentinel, so the three fields start at unaligned offsets. The Gown program tests both writes and appends, checks the trailing neighbor and exercises `uint64` with all bits set.

## Floating-point operations

The 0.9.0 port uses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`.

| Go code | Gown adaptation and evidence |
|---|---|
| [scanNumber](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/scanner/scanner.go) | The [lexer](../compiler/gownc/src/frontend/lexer.rs) scans decimal digits, the optional point and an exponent with a required digit. It leaves other radices outside the grammar. |
| [representableConst and roundFloat32](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/const.go) | The [evaluator](../compiler/gownc/src/float.rs) checks the rounded value at each declared width. Gown uses finite, fixed precision constants. |
| [decimal.set, commonPrefixLenIgnoreCase and special](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/atof.go) | The [Gown functions](../src/strconv/float.gown) validate borrowed decimal text before conversion. The [runtime](../compiler/gownc/src/llvm/decimal.ll) terminates a private copy, calls the host converter at the requested width and frees the copy. |
| [fmtEFG](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/ftoa.go) | Keep the general-format exponent thresholds and fixed-width zero padding. Replay [90 numeric decimal cases](../tests/pass/go-formats.gown) from [ftoatests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/ftoa_test.go). Use the chosen decimal digits directly in shortest mode. Explicit precision uses the host library. |
| [shortFloat and uscale](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/uscale.go) | The [Gown port](../src/strconv/uscale.gown) keeps both rounding boundaries and the even-significand rule. LLVM supplies the raw bits, the full 128-bit product and a bounds-checked lookup. Use an owned byte buffer for the ASCII result. |
| [pow10tab.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/pow10tab.go) | The [unchanged table](../src/strconv/upstream/pow10tab.go) has Git blob ID `e1687f07076339e4c7a85c2115b34bc73156a2f9`. Embed its 696 pairs of 64-bit words as private data in [LLVM](../compiler/gownc/src/llvm/float.rs). Verify every binary power with [exact fractions](../tests/decimal_powers.py). |
| [atoftests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/strconv/atof_test.go) | The [first 20 decimal vectors](../tests/pass/go-decimals.gown) retain the inputs, expected text and syntax-error status. Check an extra parse of each output. |

Retain the [license](../src/strconv/LICENSE) and [patent grant](../src/strconv/PATENTS) alongside the library. Test host conversions in the C numeric locale. No Go tools are required for a native Gown build.

## Collections of owners

Gown 0.10.0 reuses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. Preserve the [license](../src/slices/LICENSE) and [patent grant](../src/slices/PATENTS).

- [nextslicecap](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/runtime/slice.go) supplies the doubling rule, the threshold of 256 and the transition to smaller increases. The [LLVM port](../compiler/gownc/src/llvm/owners.ll) checks the stride before calling the selected allocator. The stored capacity counts usable slots without allocator size-class rounding. Check the [threshold and later steps](../tests/pass/owner-growth.gown).
- [Delete and Clone](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/slices/slices.go) supply the tail move, tail clearing and independent destination. Gown moves a removed element to the caller and requires exclusive access. The [clone helper](../compiler/gownc/src/llvm/owners.rs) recursively copies payloads because sharing a Go slice header would duplicate ownership.
- The [clone and removal sample](../tests/pass/go-clone.gown) adapts `TestClone` and the single-element removal in `deleteTests` from [slices_test.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/slices/slices_test.go). Wrap each integer in its own buffer, modify the original and check the clone before removing first and last elements.

## Dynamic maps

Gown 0.11.0 uses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. Keep the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [grouped lookup](../compiler/gownc/src/llvm/map_groups.ll) ports [ctrlGroupMatchH2](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/runtime/maps/group.go) and [getWithKeySmall](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/runtime/maps/map.go). Retain the bytewise comparison, lowest candidate and full equality check. Walk contiguous groups and compact on deletion so only live slots require cleanup. The string fingerprint uses [sum64a.Write](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/hash/fnv/fnv.go).
- [Copy and EqualFunc](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/maps/maps.go) supply the iteration and early return rules in [map_api.ll](../compiler/gownc/src/llvm/map_api.ll). Gown's explicit copy owns independent key bytes. The [adapted TestCopy](../tests/pass/go-map-copy.gown) uses the same powers of two and added pair as [maps_test.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/maps/maps_test.go). String keys exercise the public count helpers. [Self-copy](../tests/fail/map-copy-alias.gown) would overlap a shared and an exclusive loan.

## Generic records and queues

Gown 0.12.0 uses Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. Retain the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- [The queue package](../examples/local/demo/queue.gown) ports [src/internal/fuzz/queue.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/fuzz/queue.go). Preserve the initial capacity of eight, doubling rule, logical head, circular indices and FIFO transfer during growth. Replace interface storage and nil clearing with a typed replacement in each consumed slot. Grow into an initialized prefix. A removed buffer has one owner.
- [The queue rotation case](../tests/pass/go-queue.gown) adapts [TestQueue](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/fuzz/queue_test.go). Check every length and element in the same order. A field borrow supplies the peek. The [second program](../examples/queue.gown) forces wraparound during growth with owned buffers.
- [Go's instance lookup](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/instantiate.go) provides the identity rule. The [Gown frontend](../compiler/gownc/src/frontend/instances.rs) uses a finite domain and canonical argument names. The normal package graph shares one declaration per package, name and argument. Gown still checks moves, field borrows and cleanup independently for each instance.

## Provenance and updates

For each imported unit, record the upstream repository, path, tag, full commit, local path, modifications and verification method. Keep the applicable copyright headers, license, notices and any separate file terms. Review the [Go license](https://go.dev/LICENSE), [patent grant](https://go.dev/PATENTS) and the selected files at that revision. Vendored third-party sources and generated inputs can carry different terms. Preserve required notices in distributed sources and include applicable license text and disclaimers in binary release materials. Avoid implying endorsement.

On an upgrade, compare the old pinned source with the new tag. Reapply documented differences and run the original and adapted tests where supported. If the change has no effect on Gown, explain why in the release evidence. Keep existing public Gown behavior unless the release contract explicitly permits a change.

## Method sets and streaming copies

These ports use Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [method checker](../compiler/gownc/src/sema/interfaces.rs) adapts [missingMethod](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/types2/lookup.go). Walk the required methods, distinguish fields, visibility, absence and wrong signatures, and stop at the first failure. Use Gown receiver modes and loan origins in the comparison. Embedded field promotion and type assertions remain outside this implementation.
- [CopyBuffer](../src/io/copy.gown) ports the [copyBuffer loop](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io.go). Keep the read and write order, byte counts, precedence of errors and EOF handling. Require a caller-owned scratch buffer. Omit optional method assertions and the fallback allocation. Return errors for invalid read counts, an empty buffer and repeated empty reads.
- [The copy regression](../tests/pass/go-copy-buffer.gown) adapts [TestCopyBuffer, TestCopyReadErrWriteErr and TestCopyLargeWriter](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io_test.go). Keep the one-byte buffer, original message, conflicting failures and excessive counts with and without a writer error. Compare each byte during the write. The [stream example](../examples/streams.gown) independently checks that a short final read is delivered before its error.

## Package files and module requirements

All sources below are from Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183`. The vendored module library uses the same [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [directory provider](../cmd/gown/src/project.rs) adapts [ParseDir](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/parser/interface.go) and [matchFile](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/build/build.go). Keep directory enumeration, extension filtering and hidden-file rules. Use `.gown`, reserve versioned entries and require one package name per directory.
- The [parser](../compiler/gownc/src/frontend/mod.rs) follows [MergePackageFiles](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/ast/filter.go) in deterministic file order. Preserve duplicate declarations for diagnostics and keep source positions. The [duplicate method test](../compiler/gownc/tests/modules.rs) adapts [TestFilterDuplicates](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/ast/filter_test.go). Distinguish methods by receiver type. Reject repetitions even if only the receiver mode differs.
- The manifest reader ports the `module` and `require` directive checks from [modfile/rule.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/vendor/golang.org/x/mod/modfile/rule.go). Reuse Gown's existing exact version parser and local path rules. No network, path rewriting or dependency solver is involved.

## Formatting and test discovery

These adaptations use Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` with its [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [formatter](../compiler/gownc/src/frontend/format.rs) adapts [Source](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/format/format.go) and [linebreak](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/printer/nodes.go). Parse first and limit blank lines. Keep Gown import order for deterministic initialization and check the printed tokens against the originals. The [CLI writer](../cmd/gown/src/format.rs) adapts the checks in [writeFile](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/gofmt/gofmt.go) to a temporary file beside each input.
- [Discovery](../compiler/gownc/src/testing.rs) ports [isTest and isTestFunc](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/go/internal/load/test.go). Preserve the lowercase boundary. Require a checked exclusive borrow of `testing.T`. The [test state](../src/testing/testing.gown) adapts [Fail](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/testing/testing.go) to store the first failure position. The exclusive loan prevents concurrent mutation.

## File output and portable path operations

The following sources are pinned to Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under this [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [WriteFile port](../src/os/file.gown) and [host adapter](../compiler/gownc/src/llvm/write-file.ll) follow [Create, WriteFile and File.Write](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/os/file.go). Preserve creation, truncation, short counts, explicit close and the first error. Gown borrows the data, uses a checked integer permission mask and consumes the handle on close.
- [Copy](../src/io/copy.gown) adapts the default buffer path in [copyBuffer](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/io/io.go). Use 32 KiB, reborrow both interfaces and delegate to the existing loop. Leave specialized method fast paths out.
- [Portable paths](../src/path/path.gown) adapt [path.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/path/path.go). Keep the root and parent boundary during backtracking. Use an owned buffer and a borrowed extension. The original two-input join has been replaced by [the go1.0.1 variadic Join](#joining-slash-paths-in-go101). [Path checks](../tests/data/streams/path_test.gown) use the matching [test tables](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/path/path_test.go) including the two-element join cases. Repeat every clean call on its own output.

## Structured JSON and typed causes

Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` supplies the following code under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [encoder](../src/encoding/json/encode.gown) adapts [appendString and mapEncoder.encode](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/json/encode.go). Preserve control characters through escaping and sort the extracted keys. The Gown version borrows valid UTF-8, appends into a moved byte buffer and sorts indexes into owned key copies. Encode byte buffers as arrays of numbers.
- The [adapters](../compiler/gownc/src/sema/json.rs) specialize the object and array loops in [decode.go](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/json/decode.go) for known layouts. Decode into a fresh owner, reject unrecognized fields and commit only on complete success. Required fields are opt-in.
- [Typed error matching](../compiler/gownc/src/llvm/issues.rs) adapts [as](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/errors/wrap.go) to Gown's static single-cause representation. Resolve a typed decoder descriptor and only then write through the exclusive target. The same printable message alone cannot satisfy the match.

## TCP streams

The [Go 1.0.1 TCP close change](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/tcpsock_posix.go#L107-L112) removes a write to the descriptor field after close. Gown's [close path](../compiler/gownc/src/llvm/net.ll) already takes the socket by value. An exclusive operation excludes another close, and a worker transfer makes subsequent use of the original owner a compile-time error. Exercise the distinction with [worker cleanup](../tests/data/net/close.gown) and a [live descriptor table](../tests/net_probe.c). Raw IP, UDP, Unix-domain connections and descriptor duplication require their own implementations.

The [host adapter](../compiler/gownc/src/llvm/net.c) adapts Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- Port the retry loops in [FD.Read and FD.Write](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/internal/poll/fd_unix.go) to the three desktop socket APIs. Preserve completed counts and retry interrupted or blocked operations. Gown uses its exclusive receiver and retained buffer loans in place of descriptor locks. The pooled path suspends the current task between readiness checks.
- Adapt the numeric loop from [parsePort](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/port.go) to bounded bytes. Require unsigned decimal ports and reject out-of-range values before creating a socket. This adapter omits service name lookup and DNS.

## HTTP services

The [static file handler](../src/net/http/files.gown) adapts [Dir and FileServer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/fs.go) and [StripPrefix](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/server.go#L714-L724). The [file fixture](../tests/pass/go-file-server.gown) follows [ExampleFileServer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/example_test.go#L53-L56) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Use an owned mux and a project-local directory. Lower the nested registration to literal references with static lifetime. Load the checked reader only for file routes. Each request defers closing the opened file. Reject traversal components before opening and enforce the existing wire format and size bounds. This supports trusted local text trees. The host open operation follows symlinks. Full file system interfaces and directory traversal semantics remain separate work.

[Content detection](../src/net/http/sniff.gown) follows the signature order in [sniff.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/sniff.go). The [fixture](../tests/pass/go-content-type.gown) includes all ten enabled [upstream cases](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/sniff_test.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). Bound a shared byte slice once and replace signature interfaces with checked prefix comparisons. Keep the four-byte minimum for byte-order masks and the original RAR spelling. MP4 matching was disabled in the tag.

[StatusText and the public constants](../src/net/http/status.gown) and their [test data](../tests/pass/go-http-status.gown) use [Go 1.0.1 status.go](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/status.go) under the [license](../upstream/go1.0.1/LICENSE) and [patent grant](../upstream/go1.0.1/PATENTS). The Gown switch returns a fresh string per call and the empty string on a miss. The compiler exposes public constants under the package qualifier so aliases work in calls and integer expressions.

The [redirect helper](../src/net/http/redirect.gown) adapts [Redirect and htmlReplacer](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/server.go#L725-L796) with the scheme test and percent checks from [net/url](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/url/url.go). Reuse Gown's `path.Split`, `path.Clean` and `html.EscapeString`. The [recorder cases](../tests/pass/go-http-redirect.gown) include both [TestRedirectMunging](https://github.com/golang/go/blob/2fffba7fe19690e038314d17a117d6b87979c89f/src/pkg/net/http/serve_test.go#L810-L828) targets under the same [Go 1.0.1 terms](../upstream/go1.0.1/LICENSE). Only the GET note uses the new numeric quote entities. The service bounds Location and rejects control characters before transmission. The helper does not implement the full URL authority parser or client redirect traversal.

The [checked transport](../src/net/http/transport.gown) adapts Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- Adapt the accept loop and shutdown wait in [Server.Serve and Server.Shutdown](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/server.go). Transfer each accepted socket into a checked worker. Limit simultaneous requests, cancel the pending accept and wait on an atomic active count.
- Adapt [parseRequestLine](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/request.go) and [ReadResponse](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/response.go) to checked byte offsets, a single request method and HTTP/1.1. Preserve the exact three-digit status check.
- Specialize [parseContentLength](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/transfer.go) for bounded decimal lengths. Reject duplicate lengths, transfer encodings and bodies on requests. Use the same source’s `body.readLocked` rule for premature EOF. The [transport tests](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/net/http/transport_test.go#L7639-L7662) supply the truncated reply expectation in [our loopback checks](../tests/data/net/service.gown). Gown discards the unfinished result and closes its single-use socket.

## Native declaration generation

The [header writer](../compiler/gownc/src/header.rs) adapts [exportParamName, writeExportHeader and writeExports](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/cgo/out.go) from Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS). Preserve the path-independent prologue, positional fallback, C linkage and signature traversal. Emit fixed-width native types directly from checked Gown declarations. A positional prefix keeps parameter names clear of C keywords. Borrowed arrays use a pointer to the whole array and ordinary shared borrows use const. The native boundary needs no Go runtime bridge.

[Go’s C function pointer example](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/cgo/doc.go#L223-L252) passes a callback to a foreign function. The [C++ caller](../examples/native/caller.cpp) exercises that sequence with the checked Gown function signature, C linkage and a temporary mutable record. Gown borrows the callback for one synchronous call. The host must release every borrow before returning.

## Measuring allocations in go1.27.5

Go’s [testing.B.StartTimer, StopTimer and ResetTimer](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/testing/benchmark.go#L130-L186) sample counters at measurement boundaries. The [Gown probe](../tests/stress/probe.c) records differences between completed phases using the external allocator. Check successful allocations against releases after each join. Measure the complete process workload with the same instrumentation on both revisions. See the [results and limits](testing.md#stored-samples).

## Documentation and diagnostics

Go 1.27.5 at `f5502b774a978526436e7e00b1ddcdd37467d183` supplies these adaptations under the [license](../compiler/gownc/src/llvm/scheduler/LICENSE) and [patent grant](../compiler/gownc/src/llvm/scheduler/PATENTS).

- The [API selector](../compiler/gownc/src/frontend/doc.rs) adapts [filterDecl, fileExports and filterFieldList](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/go/doc/exports.go) to Gown's parsed declarations and grouped members. Preserve original source order, report a generic declaration once and add the permissions determined by the signature.
- The [diagnostic formatter](../cmd/gown/src/diagnostics.rs) adapts [appendString](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/encoding/json/encode.go) to a Rust string. Emit control escapes, preserve UTF-8 text and escape Unicode line separators before writing a single record.

## Toolchain location

[Distribution checks](../cmd/gown/src/distribution.rs) port the executable-relative lookup from Go 1.27.5 [findGOROOT](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/go/internal/cfg/cfg.go) and the [compiler version check](https://github.com/golang/go/blob/f5502b774a978526436e7e00b1ddcdd37467d183/src/cmd/compile/internal/base/flag.go). Gown has a single native bin directory, embeds its bundled packages and reads only the adjacent distribution stamp. It has no configurable global package tree. A missing stamp in a versioned distribution or a mismatch stops compilation before any output opens.
