# Gown 1.0 release candidate

Gown adapts Go implementations and syntax to explicit ownership, checked borrowing and native code generation. The compiler rejects conflicting loans, invalid moves and other proven errors before writing an executable. Native applications use deterministic cleanup without a garbage collector.

This release includes channel-based workers, cancellation, select, wait groups, generic functions and records, borrowed interfaces, local modules, file conversion, typed JSON errors, loopback TCP and HTTP, and a synchronous C boundary. The CLI includes formatting, package tests, public documentation, JSON diagnostics, C headers and native builds.

## Supported installations

Use the Windows x86-64, Linux x86-64 or macOS arm64 archive matching the installation guide. Compare its digest with the published value before extraction. Keep the previous installation in a separate directory for rollback. Native builds need Clang and its platform linker. The installed compiler has no Python, Go or Rust prerequisite.

## Known limitations

- The type checker accepts the documented subset. Borrowed views have a single identifiable origin. Generic domains and interface receivers have explicit restrictions. Some failures require runtime checks when values depend on input.
- Networking targets loopback. HTTP implements bounded HTTP/1.1 GET requests. TLS, Internet deployment and database drivers remain outside the release.
- The C boundary requires matching declarations and trusted foreign code. Rebuild an application when upgrading. Debug line tables cover the entry package. Embedded targets, raw pointers, inline assembly and direct C++ ABI calls are excluded.
- Packages come from the bundled set and local sources. The toolchain does not fetch dependencies. Existing Go programs may require changes to ownership, syntax and APIs.
- The archives are unsigned. Verify the published checksums and source revision. These files cover the named desktop configurations only.
