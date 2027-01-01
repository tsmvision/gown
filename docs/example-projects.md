# Runnable example projects

**Queued after the current standard library and CLI work.** The owner requested about twenty runnable projects, including REST API endpoints. Keep the existing [examples directory](../examples/) and all earlier examples intact. Begin project implementation only after the [library port](standard-library.md), [command work](cli.md) and installation checks finish. This document records the queue. It does not claim that these directories exist.

## Proposed projects

The [official Go examples](https://github.com/golang/go/tree/go1.27.5/src) below exist in the pinned source tree. Review the relevant example functions and their tests before adapting each one. The project names and topics are provisional. Keep the total near twenty and start with the REST service.

| Order | Directory under `examples/` | Starting point in Go | Demonstration |
|---|---|---|---|
| 1 | `rest-tasks` | [net/http](https://github.com/golang/go/blob/go1.27.5/src/net/http/example_handle_test.go) | Create, list, fetch, update and remove a task. Exercise malformed requests, missing IDs and unsupported methods. |
| 2 | `rest-client` | [net/http](https://github.com/golang/go/blob/go1.27.5/src/net/http/example_test.go) | Send JSON to a local server and check successful and error responses. |
| 3 | `handler-tests` | [net/http/httptest](https://github.com/golang/go/blob/go1.27.5/src/net/http/httptest/example_test.go) | Test a handler in memory and assert status, headers and body. |
| 4 | `static-files` | [net/http](https://github.com/golang/go/blob/go1.27.5/src/net/http/example_filesystem_test.go) | Serve a fixture directory over loopback with a missing-file case. |
| 5 | `url-builder` | [net/url](https://github.com/golang/go/blob/go1.27.5/src/net/url/example_test.go) | Encode and parse paths and repeated query parameters. |
| 6 | `json-config` | [encoding/json](https://github.com/golang/go/blob/go1.27.5/src/encoding/json/example_test.go) | Read configuration, validate required fields and round-trip JSON. |
| 7 | `csv-report` | [encoding/csv](https://github.com/golang/go/blob/go1.27.5/src/encoding/csv/example_test.go) | Parse quoted rows and write a summary with stable column order. |
| 8 | `xml-catalog` | [encoding/xml](https://github.com/golang/go/blob/go1.27.5/src/encoding/xml/example_test.go) | Decode and emit a small inventory with attributes. |
| 9 | `line-counter` | [bufio](https://github.com/golang/go/blob/go1.27.5/src/bufio/example_test.go) | Scan a local log and report matching lines, including a final line without a newline. |
| 10 | `word-count` | [strings](https://github.com/golang/go/blob/go1.27.5/src/strings/example_test.go) | Split text and count words with deterministic output. |
| 11 | `file-copy` | [io](https://github.com/golang/go/blob/go1.27.5/src/io/example_test.go) | Copy bytes between streams and handle partial writes. |
| 12 | `directory-walk` | [path/filepath](https://github.com/golang/go/blob/go1.27.5/src/path/filepath/example_test.go) | Walk a fixture tree and print normalized relative paths. |
| 13 | `zip-roundtrip` | [archive/zip](https://github.com/golang/go/blob/go1.27.5/src/archive/zip/example_test.go) | Create an archive in memory and verify its contents. |
| 14 | `checksums` | [hash/crc32](https://github.com/golang/go/blob/go1.27.5/src/hash/crc32/example_test.go) | Compare a checksum for a complete buffer and for chunks. |
| 15 | `binary-text` | [encoding/base32](https://github.com/golang/go/blob/go1.27.5/src/encoding/base32/example_test.go) | Round-trip bytes through the two Base32 alphabets and inspect malformed input. |
| 16 | `search-index` | [sort](https://github.com/golang/go/blob/go1.27.5/src/sort/example_search_test.go) | Order a list and locate an existing and an absent key. |
| 17 | `worker-pool` | [sync](https://github.com/golang/go/blob/go1.27.5/src/sync/example_test.go) | Pass owned jobs over channels, join workers and check the results. |
| 18 | `cancel-work` | [context](https://github.com/golang/go/blob/go1.27.5/src/context/example_test.go) | Cancel a pipeline and wait until each worker exits. |
| 19 | `timestamps` | [time](https://github.com/golang/go/blob/go1.27.5/src/time/example_test.go) | Parse a timestamp with a zone and format a deterministic result. |
| 20 | `cli-flags` | [flag](https://github.com/golang/go/blob/go1.27.5/src/flag/example_flagset_test.go) | Parse a small command line with defaults and an invalid flag. |

## Acceptance for each project

- Provide a self-contained package with `main.gown`, native `_test.gown` cases and an English README. Include a local `gown.mod` and fixtures where needed. Document source attribution, ownership changes and the tested Gown revision. Include applicable notices.
- Give copyable commands from the repository root, expected output and a failure case. Use `gown run examples/<name>` and `gown test examples/<name>`. Include the equivalent commands from inside the project. No Go installation, remote service, credentials or manual dependency setup should be necessary.
- For HTTP projects, bind only to loopback, print the address, show request and response examples, explain shutdown and provide a bounded automated check. The REST example should cover collection and single-resource endpoints. Automated tests should use isolated data and ports and release them on exit.
- Add a directory index with run and test commands. Exercise the projects on Windows, Ubuntu and macOS with GitHub Actions, then repeat the smoke checks from the distributed examples. Keep a per-project result and the exact tested revision. Count projects only after demonstration and tests pass.

On pause, record the last verified project, the current project, its remaining checks and the next step in the [progress log](go-release-progress.md). Preserve the separate library progress count.
