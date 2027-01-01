# Migrating Gown programs

Start with a clean output path and keep the previous compiler available. Check the [support matrix](compatibility.md) and [installation guide](install.md) before changing sources. The [release log](release-plan.md#verified-milestones) links each change to the tests that established it.

## From Gown 1.0.0 to go1.27.5

Keep the previous installation while testing `go1.27.5`. Use the compiler and library stamp from the same archive. The installation version now follows [the pinned Go tag](go-language-plan.md#version-policy). Local module requirements retain their existing version syntax. The channel transfer example below uses the same source. Read from the received buffer after a send, or reinitialize the sender's binding before using it again.

Run the following commands from an extracted archive with its compiler on PATH.

```sh
gown version
gown run examples/channel-transfer.gown
gown check tests/fail/channel-moved.gown
gown run tests/pass/raw-offset.gown
gown check tests/fail/raw-escape.gown
gown test examples/shop
```

The original release printed `gown version go1.27.5`. Current [CLI builds](cli.md) append the host, such as `linux/amd64`. Replace global version flags with `gown version`. The [sender and receiver](../examples/channel-transfer.gown) still print `65` and `0`. The [invalid sender](../tests/fail/channel-moved.gown) fails with `E204` at line 7, column 10. Move the read before the send or read from the received value. The [offset example](../tests/pass/raw-offset.gown) dereferences a checked address immediately and prints `42`, `2` and `40`. The [stored address](../tests/fail/raw-escape.gown) fails with `E205` at line 6. Keep a typed borrow between accesses and form the raw address only where it is dereferenced. The shop must print `PASS TestQuote` after its package initializers.

When moving a [request handler](../tests/fail/request-escape.gown) to a worker, read the needed path value inside the handler and transfer the owned string. A worker must never retain the request. Handle `io.ErrUnexpectedEOF` when a fixed-length HTTP reply ends early. Rebuild native callers against the generated header for this compiler. See the [C++17 example](../examples/native/caller.cpp) for the lifetime of the callback and mutable record.

## Source changes

- **0.2 through 0.7.** Write `x < -1` with a space. In `x<-1`, the lexer now sees a send. [Channel cases](../compiler/gownc/tests/channels.rs) pin this distinction. Shared borrows still use `r := &x`, and a write needs `&mut x`. Synchronous calls can reborrow. A detached task cannot retain a caller's local loan. Pass an owner, send a value or finish the call synchronously. Sending an owner moves it. Reading it again requires reinitialization or an explicit clone made before transfer. In a select, a named owner moves only on the chosen send. Argument-producing calls run before selection. Waiting for workers does not restore ownership. Use [worker groups](../examples/wait-group.gown) to observe completion.
- **0.8 and 0.9.** Rename variables or functions that collide with reserved numeric type names. Give small integers an explicit type at the boundary. Buffer indexing yields an integer. Conversions that would lose range can fail at compile time for constants or trap on a dynamic input. See [widths](../examples/widths.gown) and [conversions](../examples/conversions.gown).
- **0.10 through 0.13.** Initialize every owned array slot before a whole-array read, including after a move. Borrow collection entries for inspection. Use `slices.Take` or `maps.Take` to remove an owned element. Writing a string key consumes the key. Clone it first if a later operation needs it. A generic declaration must work for every admitted type. Narrow the domain when a method assumes arithmetic or copying. Mark mutating interface methods with `mut` and use an exclusive receiver where required.
- **0.14 and 0.15.** A file argument keeps selecting that file. Pass a package directory to include its sibling sources. An executable package has one main and can have multiple initializers. Put tests in `_test.gown` files with the [supported signature](../examples/checks/check_test.gown). Ordinary directory builds exclude those files.
- **0.16 through 0.19.** Preserve reader signatures, pass a shared slice to writers, and process returned bytes before a simultaneous error. Opt into required JSON fields using `json.UnmarshalRequired`. Use `errors.As` with `json.DecodeError` to retrieve the cause after wrapping. Transfer a listener into `Serve` and use `Shutdown` to stop accepting and wait for open requests. A timeout does not return ownership of a listener.

## Packages, tools and native clients

The original `--package demo/values=examples/local/values.gown` mapping remains valid. For a local module put `module demo/convert` in `gown.mod` and import its child as `demo/convert/config`. Resolve required dependencies locally at exact versions. Keep `--package-root` and `--package-version` together, and never assign a mapping and a version to the same import. A missing dependency fails before linking.

Run `gown check DIR`, `gown fmt DIR --check`, `gown test DIR` and then `gown build DIR -o FRESH_PATH`. Existing outputs are protected. Builds with tasks default to the worker pool. Use `--tasks native` to compare. Choose `--diagnostics json` for stable codes and UTF-8 byte locations. Use `--debug` for entry package line tables with optimization disabled. Use `gown doc DIR` to check public declarations and loan origins.

For C clients regenerate headers using `gown emit-header DIR --lib` and IR using `gown emit-llvm DIR --lib` with matching profile and allocator flags. Use distinct valid C and C++ identifiers. Rebuild the caller against the generated declarations. Supply all three allocator hooks for `--allocator external`. The 1.0 contract covers the documented host boundary and source semantics. Rebuild from source when changing compiler versions.

## Earlier consumers

The [manifest](../tests/contracts/consumers.json) pins the Git revision and SHA-256 of each original source after LF normalization. The [installation check](../tests/installed.py) verifies every file, copies it out of the archive into an independent directory, and uses only the installed CLI and platform tools. Any source change requires a migration note and a regression for the original input.

| Consumer | Original tag | Required source edits | Acceptance |
|---|---|---|---|
| Generic library and application | [v0.1.0](https://github.com/tsmvision/gown/tree/v0.1.0/examples/local) | None | Explicit mapping, inference, named results and unsigned maximum |
| Worker pool | [v0.6.0](https://github.com/tsmvision/gown/blob/v0.6.0/examples/wait-group.gown) | None | Four completions, sum 48, group reuse |
| File converter | [v0.17.0](https://github.com/tsmvision/gown/tree/v0.17.0/examples/convert) | None | Exact JSON output, field error and preservation of earlier output |
| HTTP service | [v0.19.0](https://github.com/tsmvision/gown/blob/v0.19.0/examples/service.gown) | None | Recorder and loopback yield 200, text/plain, 42 and no active requests |
| C bridge | [v0.20.0](https://github.com/tsmvision/gown/tree/v0.20.0/examples/native) | None | Generated header, two callbacks and one balanced allocation |
| Owned channel transfer | [v1.0.0](https://github.com/tsmvision/gown/blob/v1.0.0/examples/channel-transfer.gown) | None | Prints `65` and `0`. The [invalid sender](../tests/fail/channel-moved.gown) fails with E204 at 7:10, referring to the send on line 6. |
