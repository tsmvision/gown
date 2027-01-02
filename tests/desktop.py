"""Exercise the native CLI on Windows, Linux and macOS with the same sources."""

import json
import os
from pathlib import Path
import platform
import signal
import subprocess
import tempfile

from installed import DEFAULT_LOG, check_callers, check_cli, check_standard_library
from smoke import FAIL, PASS, package_flags
from modules import run as check_modules
from tooling import run as check_tools
from streams import run as check_streams
from structured import run as check_structured
from tcp import run as check_tcp
from service import run as check_service

ROOT = Path(__file__).resolve().parents[1]
EXT = ".exe" if os.name == "nt" else ""
CLI = ROOT / "target" / "debug" / f"gown{EXT}"
FIXTURES = ("owner-relocate", "joined-capture", "select-evaluation", "channel-buffered", "method-value", "generic-method", "promoted", "go-tokens", "native-layout", "raw-offset", "raw-word", "cleanup-order", "view-origin", "field-view", "go-multi", "go-section", "go-io-readers", "go-io", "go-readers", "go-length-temp", "go-buffer-transfer", "go-buffer-text", "go-buffer-read", "go-buffer-write", "go-dumper", "go-hex", "go-hex-stream", "go-ascii85-stream", "go-block-stream", "go-maphash", "go-heap", "go-zip", "go-zip-writer", "go-color", "go-image", "go-draw", "go-ycbcr", "go-png", "go-pngdecode", "go-pngencode", "go-gif", "go-gifall", "go-gifencode", "go-jpeg", "go-jpegdecode", "go-jpegencode", "go-timeunits", "go-duration", "go-timelayout", "go-dates", "go-locparse", "go-timewire", "go-ticks", "go-timers", "go-timecalc", "go-parseerror", "go-daylight", "go-locationdata", "go-zonebounds", "go-zonefile", "go-afterfunc", "go-tzdata", "go-waitcount", "go-locks", "go-once", "go-oncefunc", "go-cond", "go-syncmap", "go-pool", "go-ctxvalue", "go-ctxdeadline", "go-ctxcause", "go-ctxafter", "go-atomic", "go-atomicvalue", "go-atomicptr", "go-testing", "go-testtb", "go-testattr", "go-testhelper", "go-testexit", "go-testformat", "go-testcleanup", "go-testcontext", "go-list-ring", "go-tar", "go-bzip2", "go-gzip", "go-zlib", "go-deflate", "go-flate", "go-lzw", "go-gob", "go-json-v2", "go-template-parse", "go-text-scanner", "go-tabwriter", "go-jsontext-canonical", "go-jsontext-value", "go-jsontext-quote", "go-template-escape", "go-regexp-replace", "go-regexp-captures", "go-regexp-find", "go-regexp-match", "go-regexp", "go-csv-batch", "go-csv-reader", "go-csv-writer", "go-json-indent", "go-json-valid", "go-record-slice", "go-xml-tokens", "go-xml-escape", "go-expand", "go-fs-walk", "go-fs-stat", "go-fs-glob", "go-embed-open", "go-embed-dir", "go-embedded", "go-environment", "go-reader-owned", "go-reader-windows", "go-buffered-reader", "go-stream-errors", "go-buffered-writer", "go-scanner-buffer", "go-scanner-split", "go-split-funcs", "go-discard", "go-offset", "go-nop-closer", "go-io-writers", "go-local-path", "go-fs", "go-default-log", "go-logger", "go-flag-numbers", "go-fmt-output", "go-quotes", "go-append-numbers", "go-error-inspection", "go-iter-entries", "go-iter-pull", "go-cmp-or", "go-special-case", "go-builder", "go-cuts", "go-part-sequences", "go-slice-consumers", "go-map-iterations", "go-slice-edits", "go-byte-split", "go-byte-search", "go-replace", "go-fold", "go-string-search", "go-case", "go-utf8", "go-unicode", "go-path-join", "go-path-match", "go-sni", "go-split", "go-flags", "go-parse-values", "go-file-server", "go-content-type", "go-http-redirect", "go-http-status", "go-string-ops", "go-reflect", "string-results", "go-template", "go-assign", "go-multipart", "go-os-errors", "go-time-format", "go-calendar", "go-time", "go-time-layouts", "sql-exec", "go-asn1", "go-pem", "go-mime", "go-fmt", "go-filepath", "results", "go-bits-div", "go-checksums", "go-encoding", "go-varint", "go-base32", "go-base64", "go-ascii85", "go-escape", "go-copy-buffer", "go-queue", "map-growth", "map-numeric", "map-owned-key", "go-map-copy", "map-records",
            "go-decimals", "go-formats", "go-clone", "owner-growth", "owner-replace", "owner-paths", "owner-queue")
PROGRAMS = ("http", "variadic", "interfaces", "streams", "queue", "generic-records", "names", "owners", "nested", "floats", "decimal", "packets", "bits", "widths", "hello", "counter", "borrowing", "buffers", "append-word", "string-clone",
            "json", "read-file", "channels", "worker", "channel-transfer", "select", "cancel", "defer", "wait-group", "closure")
ERRORS = ("owner-twice", "capture-interface", "capture-method", "channel-borrowed", "method-retained", "method-projection", "method-escape", "method-constraint", "method-inference", "method-interface", "method-borrow", "promoted-duplicate", "promoted-parent", "promoted-moved", "number-separator", "signature-newline", "foreign-buffer", "native-alignment", "native-layout-private", "raw-null", "raw-misaligned", "raw-range", "raw-escape", "raw-outside", "raw-nested", "cleanup-twice", "cleanup-after", "view-ambiguous", "view-receiver", "field-view-conflict", "interface-missing", "interface-mut", "interface-result", "interface-view", "interface-escape", "interface-mode", "interface-overlap", "interface-detached",
          "queue-loan", "queue-args", "queue-moved", "queue-receiver", "record-compare", "record-args", "exchange-loan",
          "map-entry", "map-key-moved", "map-range", "map-take", "map-value", "map-bounds",
          "owner-loan", "owner-hole", "owner-path", "owner-field", "owner-take", "fractional-int", "float-mask", "packet-short", "negative-shift", "byte-width", "signed-width", "moved", "view", "escape", "bounds", "binary-append-loan", "append-length-limit",
          "channel-closed", "channel-direction", "writer-escape", "request-escape", "channel-moved", "channel-loan",
          "select-default", "select-moved", "select-closed", "cancel-move", "cancel-close",
          "defer-owner", "defer-loan", "defer-nested", "group-writer", "group-copy", "capture-owner", "capture-borrow",
          "nested-capture-owner", "nested-capture-borrow", "escape-input-moved", "ascii85-short", "bits-zero", "bits-overflow", "bits-rem-zero", "base32-short", "base32-encode", "base32-alias", "base32-moved", "hash-moved", "hash-shared", "encoding-shared", "varint-short", "varint-moved", "base64-short", "filepath-loan", "variadic-moved", "fmt-moved", "mime-loan", "pem-moved", "asn1-target", "sql-exec-moved", "time-constant", "time-unix", "time-parse", "os-permission", "multipart-moved", "assign-shared", "template-writer", "template-moved", "string-result-move", "reflect-moved", "string-append-loan", "http-status-code", "http-redirect-status", "content-type-owner", "file-handler-borrow", "parse-bool-moved", "flag-args-moved", "join-moved", "sni-moved", "path-match-moved", "path-join-moved", "unicode-string", "utf8-short", "map-case-type", "trim-func-loan", "fold-moved", "repeat-overflow", "byte-trim-loan", "byte-split-moved", "hex-short", "hex-reader-loan", "hex-writer-loan", "ascii85-reader-loan", "ascii85-writer-loan", "base32-reader-loan", "base64-writer-loan", "base64-alphabet", "maphash-seed", "maphash-shared", "maphash-moved", "heap-shared", "heap-overlap", "heap-index", "sort-text-loan", "slice-edit-index", "slice-edit-range", "slice-edit-delete", "slice-edit-result", "slice-edit-negative", "slice-edit-overflow", "slice-edit-growth", "slice-edit-moved", "slice-edit-spread", "slice-edit-loan", "map-iter-alias", "map-iter-arity", "map-iter-loan", "map-iter-moved", "map-iter-predicate", "map-iter-shared", "map-iter-types", "slice-iter-back", "slice-iter-loan", "slice-iter-write", "slice-iter-zero", "seq-bound", "seq-callback", "seq-keys", "seq-moved", "seq-pair", "seq-self", "seq-text-loan", "seq-type", "part-arity", "part-collect", "part-escape", "part-moved", "part-predicate", "part-separator", "part-source", "part-type", "part-write", "cut-bound", "cut-last", "cut-loan", "cut-moved", "cut-overflow", "cut-prefix", "cut-replace", "cut-suffix", "cut-test", "builder-byte", "builder-grow", "builder-limit", "builder-loan", "builder-moved", "builder-private", "builder-size", "builder-utf8", "replacer-arity", "replacer-moved", "replacer-spread", "replacer-writer", "special-callback", "special-fake", "special-moved", "special-rune", "special-shadow", "special-table", "special-type", "or-duplicate", "or-empty", "or-explicit", "or-mixed", "or-moved", "or-slice", "or-spread", "pull-arity", "pull-callback", "pull-conflict", "pull-count", "pull-escape", "pull-move", "pull-moved", "pull-overlap", "pull-result", "pull-source", "pull-stop", "pull-task", "cursor-arity", "cursor-chunk", "cursor-delete", "cursor-field", "cursor-map", "cursor-pair", "cursor-sep", "cursor-text", "unwrap-arity", "unwrap-wrong", "unwrap-type", "unwrap-missing", "unwrap-package", "unwrap-member", "unwrap-arguments", "unwrap-value", "unwrap-defer", "append-number-base", "append-number-float", "append-number-loan", "append-number-moved", "append-number-uint", "append-number-view", "quote-loan", "quote-move", "quote-rune", "quote-target", "quote-unquote", "quote-utf", "quote-view", "fmt-out-address", "fmt-out-async", "fmt-out-dest", "fmt-out-loan", "fmt-out-move", "fmt-out-private", "fmt-out-spread", "fmt-out-type", "fmt-out-writer", "flag-num-float", "flag-num-loan", "flag-num-miss", "flag-num-move", "flag-num-read", "flag-num-signed", "flag-num-unsigned", "logger-arg", "logger-clone", "logger-defer", "logger-double", "logger-flags", "logger-move", "logger-overlap", "logger-prefix", "logger-readonly", "logger-spread", "logger-task", "deflog-flags", "deflog-hidden", "deflog-output", "deflog-prefix", "deflog-store", "deflog-write", "fs-argument", "fs-hidden", "fs-host", "fs-moved", "fs-type", "fs-word", "fs-zero", "localize-hidden", "localize-invalid", "localize-moved", "localize-rhs", "localize-word", "stream-write-close", "stream-write-foreign", "stream-write-low", "stream-write-mode", "stream-write-moved", "stream-write-range", "stream-write-shared", "nop-defer", "nop-method", "nop-missing", "nop-move", "nop-private", "nop-raw", "nop-read", "nop-share", "offset-empty", "offset-invalid", "offset-move", "offset-nested", "offset-return", "offset-shared", "offset-sink", "offset-source", "discard-address", "discard-assign", "discard-hidden", "discard-loan", "discard-method", "discard-move", "discard-reader", "discard-text", "split-fn-move", "split-fn-mut", "split-fn-private", "split-fn-state", "split-fn-text", "split-fn-token", "scanner-split-borrow", "scanner-split-custom", "scanner-split-int", "scanner-split-late", "scanner-split-loop", "scanner-split-private", "scanner-split-source", "scanner-split-wrong", "scanner-buffer-borrow", "scanner-buffer-branch", "scanner-buffer-double", "scanner-buffer-held", "scanner-buffer-input", "scanner-buffer-late", "scanner-buffer-moved", "scanner-buffer-text", "scanner-buffer-wrong", "bufw-borrow", "bufw-byte", "bufw-close", "bufw-defer", "bufw-late", "bufw-method", "bufw-move", "bufw-private", "bufw-shared", "bufw-size", "bufw-source", "bufw-string", "bufw-target", "bufw-zero", "stream-err-unknown", "stream-err-wrong", "stream-err-fs", "stream-err-call", "stream-err-write", "stream-err-assign", "stream-err-text", "stream-err-private", "bufr-alias", "bufr-borrow", "bufr-defer", "bufr-move", "bufr-nested", "bufr-private", "bufr-shared", "bufr-size", "bufr-source", "bufr-text", "bufr-zero", "bview-advance", "bview-alias", "bview-arity", "bview-byte", "bview-delim", "bview-line", "bview-move", "bview-mutate", "bview-repeat", "bview-shared", "bview-slice", "bview-type", "bowned-advance", "bowned-alias", "bowned-byte", "bowned-copy", "bowned-delim", "bowned-moved", "bowned-negative", "bowned-private", "bowned-read", "bowned-shared", "bowned-view", "bowned-writer", "env-access", "env-arity", "env-byte", "env-lookup", "env-missing", "env-moved", "env-negative", "env-private", "env-type", "env-view", "emb-assigned", "emb-bounds", "emb-empty", "emb-import", "emb-loan", "emb-local", "emb-missing", "emb-multi", "emb-private", "emb-root", "emb-traversal", "emb-type", "edir-arg", "edir-arity", "edir-borrow", "edir-field", "edir-kind", "edir-moved", "edir-opaque", "edir-return", "edir-shared", "edir-size", "eopen-alias", "eopen-arity", "eopen-buffer", "eopen-bytes", "eopen-dir", "eopen-file", "eopen-move", "eopen-name", "eopen-private", "eopen-read-at", "eopen-read", "eopen-shared", "glob-alias", "glob-amount", "glob-arity", "glob-handle", "glob-item", "glob-kind", "glob-moved", "glob-pattern", "glob-private", "glob-result", "fstat-arity", "fstat-borrow", "fstat-count", "fstat-file", "fstat-info", "fstat-link", "fstat-moved", "fstat-pattern", "fstat-private", "fstat-target", "fstat-type", "fstat-unique", "walk-alias", "walk-arity", "walk-cleanup", "walk-entry", "walk-escape", "walk-foreign", "walk-loan", "walk-moved", "walk-path", "walk-provider", "walk-receiver", "walk-result", "walk-retain", "walk-sentinel", "walk-task", "expand-arity", "expand-borrow", "expand-escape", "expand-foreign", "expand-input", "expand-mode", "expand-move", "expand-mut", "expand-receiver", "expand-result-move", "expand-result", "expand-task", "expand-view", "xml-alias", "xml-arity", "xml-exclusive", "xml-moved", "xml-private", "xml-receiver", "xml-retained", "xml-source", "xml-type", "xml-void", "xml-write", "xtok-alias", "xtok-copy", "xtok-field", "xtok-move", "xtok-parent", "xtok-private", "xtok-target", "xtok-type", "rslice-cleanup", "rslice-dangling", "rslice-decl", "rslice-file", "rslice-layout", "rslice-scalar", "rslice-self", "jvalid-args", "jvalid-borrow", "jvalid-moved", "jvalid-private", "jvalid-result", "jvalid-string", "jvalid-type", "jvalid-write", "jfmt-alias", "jfmt-arity", "jfmt-borrow", "jfmt-indent", "jfmt-input", "jfmt-moved", "jfmt-prefix", "jfmt-private", "jfmt-resource", "jfmt-shared", "jfmt-slice", "jfmt-type", "csvw-alias", "csvw-arg", "csvw-borrow", "csvw-close", "csvw-comma", "csvw-crlf", "csvw-defer", "csvw-error", "csvw-field", "csvw-late", "csvw-move", "csvw-private", "csvw-return", "csvw-shared", "csvw-source", "csvw-target", "csvw-type", "csvw-write", "csvw-origin", "csvw-use", "csvw-defer-ref", "csvw-interface", "csvw-shadow", "csvw-zero", "csvr-alias", "csvr-columns", "csvr-drop", "csvr-escape", "csvr-huge", "csvr-lazy", "csvr-moved", "csvr-offset", "csvr-origin", "csvr-position", "csvr-private", "csvr-read", "csvr-reborrow", "csvr-sentinel", "csvr-shared", "csvr-source", "csvr-target", "csvr-trim", "csvr-type", "csvr-unknown", "csvr-value", "csvr-zero", "csvb-arity", "csvb-assignment", "csvb-batch", "csvb-borrow", "csvb-clone", "csvb-deeper", "csvb-err", "csvb-field", "csvb-hole", "csvb-mode", "csvb-move", "csvb-owned", "csvb-private", "csvb-reader", "csvb-readonly", "csvb-reuse", "csvb-sink", "csvb-type", "csvb-write-loan", "csvb-write", "re-arity", "re-borrow", "re-bytes", "re-context", "re-duplicate", "re-exclusive", "re-field", "re-flags", "re-hidden", "re-literal", "re-loan", "re-match", "re-mode", "re-move", "re-moved", "re-rune", "re-special", "re-unknown", "rem-access", "rem-arg", "rem-arity", "rem-assign", "rem-badret", "rem-borrow", "rem-buffer", "rem-count", "rem-field", "rem-hidden", "rem-input", "rem-method", "rem-mode", "rem-moved", "rem-owner", "rem-private", "rem-readonly", "rem-source", "rem-state", "rem-string", "refind-arity", "refind-borrow", "refind-count", "refind-data", "refind-duplicate", "refind-index", "refind-input", "refind-internals", "refind-limit", "refind-longest", "refind-method", "refind-mode", "refind-moved", "refind-private", "refind-readonly", "refind-results", "refind-shared", "refind-state", "recap-arity", "recap-assign", "recap-borrow", "recap-clone", "recap-count", "recap-deeper", "recap-duplicate", "recap-exclusive", "recap-hole", "recap-input", "recap-int", "recap-method", "recap-moved", "recap-owner", "recap-private", "recap-readonly", "recap-row", "recap-take", "recap-type", "recap-wrong", "rerep-arity", "rerep-borrow", "rerep-call", "rerep-dst", "rerep-escape", "rerep-exclusive", "rerep-expand", "rerep-foreign", "rerep-function", "rerep-hidden", "rerep-invalid", "rerep-limit", "rerep-literal", "rerep-mapper", "rerep-moved", "rerep-mutable", "rerep-receiver", "rerep-repl", "rerep-ret", "rerep-share", "rerep-store", "rerep-view", "rerep-write", "rerep-wrong", "tesc-arity", "tesc-borrow", "tesc-bytes", "tesc-dest", "tesc-ht-args", "tesc-html", "tesc-immutable", "tesc-input", "tesc-js-args", "tesc-mixed", "tesc-moved", "tesc-overlap", "tesc-private-html", "tesc-private", "tesc-source", "tesc-spread", "tesc-url-args", "tesc-void", "tesc-writer", "jtext-alias", "jtext-arity", "jtext-bytes", "jtext-dst", "jtext-escape", "jtext-extra", "jtext-input", "jtext-int", "jtext-moved", "jtext-private", "jtext-results", "jtext-retained", "jtext-reverse", "jtext-share", "jtext-source", "jtext-text", "jtext-unit", "jtext-view", "jvalue-alias", "jvalue-assign", "jvalue-clone", "jvalue-compact", "jvalue-dst", "jvalue-format", "jvalue-held", "jvalue-helper", "jvalue-indent", "jvalue-key", "jvalue-mut", "jvalue-private", "jvalue-read", "jvalue-return", "jvalue-source", "jvalue-text", "jvalue-type", "jvalue-uses", "jcanon-arity", "jcanon-bits", "jcanon-borrow", "jcanon-canon", "jcanon-move", "jcanon-negative", "jcanon-order", "jcanon-owned", "jcanon-private", "jcanon-read", "jcanon-sum", "jcanon-type", "jcanon-zero", "tabw-access", "tabw-alias", "tabw-arity", "tabw-badarg", "tabw-declare", "tabw-defer", "tabw-double", "tabw-escape", "tabw-exclusive", "tabw-field", "tabw-flags", "tabw-flush", "tabw-hidden", "tabw-limit", "tabw-move", "tabw-negative", "tabw-padbyte", "tabw-padding", "tabw-share", "tabw-source", "tabw-store", "tabw-tab", "tabw-writer", "tscan-alias", "tscan-argument", "tscan-arity", "tscan-borrow", "tscan-bytes", "tscan-callback", "tscan-field", "tscan-helper", "tscan-loan", "tscan-mode", "tscan-move", "tscan-mutate", "tscan-nonreader", "tscan-overwrite", "tscan-pos", "tscan-private", "tscan-ptr", "tscan-reader", "tscan-receiver", "tscan-text", "tparse-alias", "tparse-args", "tparse-child", "tparse-context", "tparse-copied", "tparse-delims", "tparse-hidden", "tparse-mode", "tparse-move", "tparse-mutable", "tparse-nodes", "tparse-overwrite", "tparse-private", "tparse-readonly", "tparse-shared", "tparse-type", "tparse-value", "tparse-wrong", "jv2-alias", "jv2-argument", "jv2-arity", "jv2-badtype", "jv2-bytes", "jv2-channel", "jv2-fields", "jv2-helper", "jv2-indent", "jv2-lease", "jv2-move", "jv2-mutable", "jv2-old", "jv2-option", "jv2-owner", "jv2-private", "jv2-read", "jv2-reader", "jv2-readinput", "jv2-shared", "jv2-storage", "jv2-string", "jv2-tmp", "jv2-writeinput", "jv2-writer", "gob-address", "gob-alias", "gob-args", "gob-arity", "gob-bypass", "gob-bytes", "gob-channel", "gob-dest", "gob-endpoint", "gob-forged", "gob-immutable", "gob-live", "gob-map", "gob-method", "gob-move", "gob-owner", "gob-parameter", "gob-private", "gob-reader", "gob-readonly", "gob-reborrow", "gob-replace", "gob-return", "gob-shared", "gob-slice", "gob-stream", "gob-struct", "gob-task", "gob-temp", "gob-unbound", "gob-value", "gob-writer", "lzw-alias", "lzw-args", "lzw-arity", "lzw-call", "lzw-ch", "lzw-close", "lzw-deferred", "lzw-forged", "lzw-kind", "lzw-move", "lzw-mut", "lzw-not-reader", "lzw-not-writer", "lzw-order", "lzw-private", "lzw-readonly", "lzw-reborrow", "lzw-return", "lzw-shared-stream", "lzw-shared", "lzw-sink", "lzw-source", "lzw-stale", "lzw-task", "lzw-transfer", "lzw-value", "lzw-width", "lzw-wrong", "flate-alias", "flate-argument", "flate-arity", "flate-call", "flate-conflict", "flate-deferred", "flate-dict-alias", "flate-dict-loan", "flate-dict-source", "flate-endpoint", "flate-method", "flate-move", "flate-preset", "flate-private", "flate-readonly", "flate-reborrow", "flate-status", "flate-task", "flate-write", "flate-wrong", "deflate-alias", "deflate-argument", "deflate-arity", "deflate-call", "deflate-conflict", "deflate-deferred", "deflate-dict-alias", "deflate-dict-loan", "deflate-dict-sink", "deflate-endpoint", "deflate-flush", "deflate-level", "deflate-method", "deflate-move", "deflate-preset", "deflate-private", "deflate-read", "deflate-readonly", "deflate-reborrow", "deflate-status", "deflate-task", "deflate-wrong", "zlib-access", "zlib-default", "zlib-digest", "zlib-header", "zlib-read-alias", "zlib-read-deferred", "zlib-read-dict-alias", "zlib-read-dict-loan", "zlib-read-dict-source", "zlib-read-endpoint", "zlib-read-move", "zlib-read-preset", "zlib-read-private", "zlib-read-reborrow", "zlib-read-status", "zlib-read-task", "zlib-read-write", "zlib-read-wrong", "zlib-write-arity", "zlib-write-deferred", "zlib-write-dict-alias", "zlib-write-dict-loan", "zlib-write-dict-sink", "zlib-write-endpoint", "zlib-write-flush", "zlib-write-level", "zlib-write-move", "zlib-write-parameter", "zlib-write-private", "zlib-write-read", "zlib-write-status", "zlib-write-task", "gzip-access", "gzip-arity", "gzip-default", "gzip-deferred", "gzip-multi-count", "gzip-multi-readonly", "gzip-multi-sink", "gzip-multi-type", "gzip-multi-writer", "gzip-private", "gzip-read-alias", "gzip-read-deferred", "gzip-read-endpoint", "gzip-read-move", "gzip-read-private", "gzip-read-reborrow", "gzip-read-status", "gzip-read-task", "gzip-read-write", "gzip-read-wrong", "gzip-sink-change", "gzip-unbound-writer", "gzip-unbound", "gzip-write-deferred", "gzip-write-endpoint", "gzip-write-flush", "gzip-write-level", "gzip-write-move", "gzip-write-parameter", "gzip-write-private", "gzip-write-read", "gzip-write-status", "gzip-write-task", "bz2-alias", "bz2-argument", "bz2-arity", "bz2-assign", "bz2-bad-method", "bz2-call", "bz2-close", "bz2-conflict", "bz2-constructor", "bz2-endpoint", "bz2-move", "bz2-private", "bz2-readonly", "bz2-reborrow", "bz2-receiver", "bz2-status-code", "bz2-status", "bz2-task", "bz2-unbound", "bz2-view", "bz2-write", "bz2-wrong", "tar-alias", "tar-argument", "tar-arity", "tar-call", "tar-close", "tar-conflict", "tar-endpoint", "tar-header-field", "tar-header-type", "tar-header-view", "tar-late", "tar-move", "tar-numeric-time", "tar-overlap", "tar-private", "tar-reader-alias", "tar-reader-next", "tar-readonly", "tar-reborrow", "tar-receiver", "tar-task", "tar-unbound-writer", "tar-unbound", "tar-view", "tar-write", "tar-writer-alias", "tar-writer-argument", "tar-writer-deferred", "tar-writer-header", "tar-writer-move", "tar-writer-private", "tar-writer-read", "tar-writer-task", "tar-writer-view", "tar-wrong", "zip-arity", "zip-source", "zip-size", "zip-bad-constructor", "zip-hidden", "zip-raw-state", "zip-raw-inflate", "zip-fields", "zip-data", "zip-valid", "zip-position", "zip-write", "zip-mut", "zip-readonly", "zip-conflict", "zip-output-view", "zip-move", "zip-reader-move", "zip-archive-borrow", "zip-lookup", "zip-task", "zip-bad-header", "zip-offset", "zip-read-arg", "zip-method", "zipw-alias", "zipw-reuse", "zipw-close", "zipw-flush", "zipw-conflict", "zipw-defer", "zipw-defer-entry", "zipw-copy", "zipw-copy-entry", "zipw-entry-arity", "zipw-entry-close", "zipw-entry-payload", "zipw-header-move", "zipw-private", "zipw-raw-flate", "zipw-hidden", "zipw-wrong-name", "zipw-bad-offset", "zipw-bad-comment", "zipw-bad-header", "zipw-bad-writer", "zipw-worker", "zipw-entry-worker", "zipw-entry-escape", "zipw-entry-underlying", "zipw-entry-conflict", "zipw-zero", "zipw-return", "zipw-write", "zipw-readonly", "color-copy", "color-conflict", "color-readonly", "color-payload", "color-red", "color-alpha", "color-alpha16", "color-method", "color-models", "color-signature", "color-receiver", "color-access", "color-private", "color-arity", "color-ycbcr", "color-size", "color-escape", "color-worker", "color-typed", "color-palette", "image-moved", "image-frozen", "image-alias", "image-exclusive", "image-partial", "image-worker", "image-wrong-value", "image-arg", "image-point-type", "image-nested-type", "image-nested-key", "image-nested-duplicate", "image-private", "image-at", "image-interface", "image-set", "image-invalid-coordinate", "image-wrong-storage", "image-bad-color", "image-wrong-receiver", "image-field-loan", "image-field-private", "image-promote", "image-recursion", "image-nested-loan", "image-nested-mutate", "image-nested-escape", "draw-moved", "draw-frozen", "draw-pixels", "draw-table", "draw-index", "draw-index-dst", "draw-overlap", "draw-mask", "draw-alias", "draw-src", "draw-mode", "draw-op", "draw-dst", "draw-worker", "draw-within", "draw-position", "draw-signature", "draw-uniform", "draw-opaque", "draw-private", "draw-hidden", "draw-qualifier", "draw-interface", "draw-child-move", "draw-color-field", "ycbcr-luma", "ycbcr-chroma", "ycbcr-alpha", "ycbcr-base", "ycbcr-moving", "ycbcr-moved", "ycbcr-frozen", "ycbcr-worker", "ycbcr-ratio", "ycbcr-kind", "ycbcr-pixel", "ycbcr-position", "ycbcr-bounds", "ycbcr-private", "ycbcr-draw", "ycbcr-leaf", "ycbcr-clip", "png-mode", "png-frozen", "png-alias", "png-input", "png-call", "png-return", "png-opaque", "png-private", "png-kind", "png-moved", "png-palette", "png-loan", "png-reader", "png-worker", "pngdecode-shared", "pngdecode-view", "pngdecode-wire", "pngdecode-arg", "pngdecode-calls", "pngdecode-hidden", "pngdecode-state", "pngdecode-pixel", "pngdecode-moved", "pngdecode-move", "pngdecode-target", "pngdecode-worker", "pngdecode-borrow", "pngencode-mode", "pngencode-dst", "pngencode-view", "pngencode-source", "pngencode-moved", "pngencode-palette", "pngencode-raw", "pngencode-alias", "pngencode-level", "pngencode-calls", "pngencode-hidden", "pngencode-worker", "gif-shared", "gif-config", "gif-wire", "gif-guard", "gif-alias", "gif-hidden", "gif-internal", "gif-result", "gif-arg", "gif-moved", "gif-pixels", "gif-table", "gif-worker", "gif-image", "gifall-shared", "gifall-alias", "gifall-call", "gifall-moved", "gifall-frames", "gifall-delay", "gifall-table", "gifall-offset", "gifall-config", "gifall-arg", "gifall-escape", "gifall-collection", "gifencode-mode", "gifencode-input", "gifencode-opts", "gifencode-kind", "gifencode-view", "gifencode-palette", "gifencode-frames", "gifencode-loan", "gifencode-move", "gifencode-alias", "gifencode-hidden", "gifencode-arg", "gifencode-worker", "jpeg-shared", "jpeg-alias", "jpeg-arg", "jpeg-input", "jpeg-call", "jpeg-moved", "jpeg-view", "jpeg-field", "jpeg-model", "jpeg-worker", "jpeg-internal", "jpeg-hidden", "jpegdecode-shared", "jpegdecode-view", "jpegdecode-wire", "jpegdecode-arg", "jpegdecode-calls", "jpegdecode-hidden", "jpegdecode-state", "jpegdecode-pixel", "jpegdecode-moved", "jpegdecode-move", "jpegdecode-target", "jpegdecode-worker", "jpegdecode-borrow", "jpegencode-mode", "jpegencode-input", "jpegencode-opts", "jpegencode-kind", "jpegencode-planes", "jpegencode-view", "jpegencode-pix", "jpegencode-move", "jpegencode-alias", "jpegencode-hidden", "jpegencode-arg", "jpegencode-worker", "jpegencode-field", "timeunits-compare", "timeunits-args", "timeunits-precision", "timeunits-tuple", "timeunits-constant", "timeunits-clock", "timeunits-shift", "timeunits-view", "timeunits-until", "timeunits-borrow", "timeunits-layout", "duration-arg", "duration-missing", "duration-tuple", "duration-format", "duration-unit", "duration-digits", "duration-mut", "duration-move", "duration-borrow", "duration-worker", "timelayout-args", "timelayout-format", "timelayout-target", "timelayout-moved", "timelayout-view", "timelayout-time", "timelayout-type", "timelayout-clock", "timelayout-token", "timelayout-worker", "dates-implicit", "dates-type", "dates-time", "dates-arity", "dates-args", "dates-assign", "dates-mutable", "dates-addition", "dates-constant", "dates-compare", "dates-packed", "dates-fields", "dates-name", "dates-borrow", "dates-worker", "locparse-integer", "locparse-value", "locparse-arity", "locparse-timestamp", "locparse-result", "locparse-private", "locparse-mutable", "locparse-borrow", "locparse-worker", "timewire-marshal", "timewire-result", "timewire-type", "timewire-append", "timewire-binary", "timewire-arity", "timewire-private", "timewire-internal", "timewire-moved", "timewire-prefix", "timewire-borrow", "timewire-shared", "timewire-worker", "ticks-send", "ticks-close", "ticks-type", "ticks-sleep", "ticks-arity", "ticks-result", "ticks-timer", "ticks-cast", "ticks-borrow", "ticks-worker", "timers-send", "timers-close", "timers-assign", "timers-mutable", "timers-duration", "timers-arity", "timers-type", "timers-timer", "timers-moved", "timers-copied", "timers-borrow", "timers-shared", "timers-worker", "timers-zero", "timers-negative", "timers-computed", "timers-result", "timecalc-arity", "timecalc-scale", "timecalc-numeric", "timecalc-name", "timecalc-weekday", "timecalc-debug", "timecalc-private", "timecalc-borrow", "parseerror-type", "parseerror-field", "parseerror-receiver", "parseerror-arity", "parseerror-location", "parseerror-result", "parseerror-private", "parseerror-moved", "parseerror-borrow", "parseerror-partial", "daylight-arity", "daylight-type", "daylight-receiver", "daylight-private", "daylight-borrow", "locationdata-arity", "locationdata-input", "locationdata-result", "locationdata-type", "locationdata-private", "locationdata-size", "locationdata-zone", "locationdata-borrow", "zonebounds-arity", "zonebounds-receiver", "zonebounds-count", "zonebounds-type", "zonebounds-private", "zonebounds-env", "zonebounds-borrow", "zonefile-arity", "zonefile-name", "zonefile-payload", "zonefile-count", "zonefile-private", "zonefile-borrow", "zonefile-moved", "afterfunc-arity", "afterfunc-duration", "afterfunc-parameter", "afterfunc-result", "afterfunc-borrow", "afterfunc-owner", "afterfunc-timer", "afterfunc-moved", "afterfunc-defer", "afterfunc-go", "afterfunc-shadow", "tzdata-duplicate", "tzdata-private", "tzdata-name", "tzdata-alias", "waitcount-zero", "waitcount-negative", "waitcount-underflow", "waitcount-overflow", "waitcount-delta", "waitcount-arity", "waitcount-argument", "waitcount-done", "waitcount-copy", "waitcount-borrow", "waitcount-read", "locks-unlocked", "locks-double", "locks-reenter", "locks-read", "locks-upgrade", "locks-writer", "locks-wrong", "locks-copy", "locks-reader", "locks-arity", "locks-downgrade", "locks-deferred", "locks-private", "locks-borrow", "once-arity", "once-arg", "once-result", "once-extra", "once-shadow", "once-copy", "once-reenter", "once-shared", "once-owner", "once-moved", "once-borrow", "once-reader", "once-escape", "once-go", "once-defer", "once-dereference", "once-alias", "once-returning", "once-worker", "oncefunc-arity", "oncefunc-parameter", "oncefunc-result", "oncefunc-missing", "oncefunc-pair", "oncefunc-call", "oncefunc-extra", "oncefunc-typed", "oncefunc-assign", "oncefunc-owner", "oncefunc-pair-owner", "oncefunc-borrow", "oncefunc-moved", "oncefunc-alias", "oncefunc-shadow", "oncefunc-defer", "oncefunc-go", "oncefunc-pair-bind", "oncefunc-group", "oncefunc-once", "cond-arity", "cond-wrong", "cond-reader", "cond-zero", "cond-no-lock", "cond-wrong-lock", "cond-release", "cond-double", "cond-copy", "cond-borrow", "cond-shared", "cond-member", "cond-field", "cond-args", "cond-call", "cond-escape", "cond-address", "cond-go", "syncmap-arity", "syncmap-value", "syncmap-key", "syncmap-cas", "syncmap-cmp", "syncmap-result", "syncmap-single", "syncmap-copy", "syncmap-borrow", "syncmap-shared", "syncmap-alias", "syncmap-callback", "syncmap-void", "syncmap-type", "syncmap-missing", "syncmap-defer", "syncmap-moved", "syncmap-escape", "syncmap-go", "syncmap-reader", "pool-copy", "pool-alias", "pool-borrow", "pool-shared", "pool-read", "pool-esc", "pool-twice", "pool-moved", "pool-loan", "pool-input", "pool-kind", "pool-view", "pool-count", "pool-missing", "pool-factory", "pool-empty", "pool-clear", "pool-after", "pool-arg", "pool-capture", "pool-type", "pool-use", "pool-method", "pool-task", "pool-rename", "pool-fields", "pool-field", "pool-literal", "pool-nil", "pool-blank", "ctxvalue-todo", "ctxvalue-count", "ctxvalue-parent", "ctxvalue-key", "ctxvalue-value", "ctxvalue-nil", "ctxvalue-lookup", "ctxvalue-missing", "ctxvalue-single", "ctxvalue-result", "ctxvalue-without", "ctxvalue-detach", "ctxvalue-close", "ctxvalue-borrow", "ctxvalue-send", "ctxvalue-escape", "ctxvalue-moved", "ctxdeadline-count", "ctxdeadline-type", "ctxdeadline-parent", "ctxdeadline-duration", "ctxdeadline-extra", "ctxdeadline-pair", "ctxdeadline-flag", "ctxdeadline-mix", "ctxdeadline-borrow", "ctxdeadline-escape", "ctxdeadline-one", "ctxdeadline-cancel", "ctxdeadline-close", "ctxdeadline-unpack", "ctxcause-empty", "ctxcause-count", "ctxcause-wrong", "ctxcause-text", "ctxcause-parent", "ctxcause-timeout", "ctxcause-missing", "ctxcause-deadline", "ctxcause-cause", "ctxcause-extra", "ctxcause-cancel", "ctxcause-assign", "ctxcause-defer", "ctxcause-borrow", "ctxcause-escaped", "ctxcause-ref", "ctxcause-go", "ctxcause-zero", "ctxcause-regular", "ctxcause-deferzero", "ctxcause-alias", "ctxafter-missing", "ctxafter-type", "ctxafter-arg", "ctxafter-result", "ctxafter-value", "ctxafter-unknown", "ctxafter-defer", "ctxafter-go", "ctxafter-stop", "ctxafter-flag", "ctxafter-double", "ctxafter-lost", "ctxafter-borrow", "ctxafter-loan", "ctxafter-moved", "ctxafter-alias", "ctxafter-send", "ctxafter-cancel", "atomic-arity", "atomic-copy", "atomic-assign", "atomic-width", "atomic-boolean", "atomic-method", "atomic-borrow", "atomic-shared", "atomic-raw", "atomic-conflict", "atomic-wrong", "atomic-literal", "atomic-worker", "atomicvalue-arity", "atomicvalue-copy", "atomicvalue-type", "atomicvalue-nil", "atomicvalue-swap", "atomicvalue-new", "atomicvalue-init", "atomicvalue-shared", "atomicvalue-loan", "atomicvalue-internal", "atomicvalue-worker", "atomicptr-arity", "atomicptr-copy", "atomicptr-type", "atomicptr-bool", "atomicptr-cycle", "atomicptr-new", "atomicptr-shared", "atomicptr-loan", "atomicptr-raw", "atomicptr-worker", "atomicptr-wrong", "atomicptr-conflict", "atomicptr-integer", "atomicptr-result", "testing-arity", "testing-short", "testing-init", "testing-width", "testing-kind", "testing-private", "testing-loan", "testing-worker", "testing-position", "testing-arg", "testing-coverage", "testtb-log", "testtb-name", "testtb-copy", "testtb-access", "testtb-raw", "testtb-readonly", "testtb-fake", "testtb-arity", "testtb-position", "testtb-worker", "testtb-result", "testattr-arity", "testattr-position", "testattr-key", "testattr-value", "testattr-shared", "testattr-escape", "testhelper-args", "testhelper-private", "testhelper-leave", "testhelper-depth", "testhelper-mark", "testhelper-shared", "testhelper-escape", "testhelper-borrow", "testhelper-arity", "testexit-arity", "testexit-failnow", "testexit-fatal", "testexit-message", "testexit-skipped", "testexit-alias", "testexit-private", "testexit-result", "testexit-forward", "testformat-format", "testformat-skip", "testformat-fatal", "testformat-type", "testformat-boolean", "testformat-alias", "testformat-move", "testformat-mix", "testformat-spread", "testcleanup-arity", "testcleanup-value", "testcleanup-result", "testcleanup-alias", "testcleanup-direct", "testcleanup-field", "testcleanup-invoke", "testcleanup-borrow", "testcleanup-payload", "testcleanup-defer", "testcleanup-worker", "testcleanup-self", "testcleanup-retain", "testcontext-arity", "testcontext-alias", "testcontext-secret", "testcontext-create", "testcontext-cancel", "testcontext-send", "testcontext-close", "testcontext-result", "testcontext-worker", "list-alias", "list-moved", "list-shared", "ring-moved", "ring-shared", "dumper-loan", "buffer-truncate", "buffer-next-loan", "buffer-text", "buffer-self-copy", "length-temp-cap", "reader-source", "io-read-all", "io-read-dst", "tee-writer", "section-source", "multi-source")


def invoke(*args, cwd=ROOT, reject=False, **settings):
    result = subprocess.run(args, cwd=cwd, env=dict(os.environ, **settings), text=True,
                            encoding="utf-8", capture_output=True, timeout=90)
    if result.returncode != int(reject):
        raise SystemExit(f"{args}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result


def expect(label, got, expected):
    if got != expected:
        raise SystemExit(f"{label}: expected {expected!r}, got {got!r}")


def check_embedded_files(work):
    pkg = work / "embedded example"
    pkg.mkdir()
    binary = work / ("assets" + EXT)
    source = pkg / "main.gown"
    asset = pkg / "message.txt"
    asset.write_bytes("hello ☃".encode())
    source.write_text('package main\nimport _ "embed"\n//go:embed message.txt\n'
                      'var greeting string\nfunc main() { println(greeting) }\n', encoding="utf-8")
    invoke(CLI, "build", pkg, "-o", binary)
    asset.rename(pkg / "before.txt")
    expect("standalone embedded text", invoke(binary, cwd=work).stdout, "hello ☃\n")

    artifact = work / ("unexpected" + EXT)

    def reject(code):
        for command in ("check", "emit-llvm", "build", "run"):
            options = ("-o", artifact) if command == "build" else ()
            result = invoke(CLI, command, source, *options, reject=True)
            expect("embedded failure", (result.stdout, code in result.stderr, artifact.exists()), ("", True, False))

    reject("E101")
    asset.write_bytes(b"bad\xff\x00")
    reject("E102")
    nest = pkg / "inner"
    nest.mkdir()
    (nest / "gown.mod").write_text("module inner\n")
    (nest / "payload").write_bytes(b"content")
    original = source.read_text(encoding="utf-8")
    source.write_text(original.replace("message.txt", "inner/payload"), encoding="utf-8")
    reject("E101")
    if os.name != "nt":
        (pkg / "link").symlink_to(asset)
        source.write_text(original.replace("message.txt", "link"), encoding="utf-8")
        reject("E101")

    data = pkg / "data"
    (data / "nested").mkdir(parents=True)
    for name in ("a.txt", "b.txt", "nested/π.txt", ".private", "_meta", "nested/.private"):
        (data / name).write_bytes(b"yes")
    empty = pkg / "empty"
    empty.mkdir()
    (empty / "_ignored").write_bytes(b"hidden")
    for pattern, code in (
        ("data/*.txt", "E102"), ("data", "E102"), ("empty", "E101"),
        ("data/*.bin", "E101"), ("data/[a-]", "E101"), ("all:../*.txt", "E101"),
        ("inner/*", "E101"), ("all:", "E101"), ("c:/abs", "E101"), ("NUL.txt", "E101"),
    ):
        source.write_text(original.replace("message.txt", pattern), encoding="utf-8")
        reject(code)
    source.write_text(original.replace("message.txt", "data/n*/[α-ω].txt"), encoding="utf-8")
    expect("single glob match", invoke(CLI, "run", "main.gown", cwd=pkg).stdout, "yes\n")
    source.write_text('''package main
import "embed"
//go:embed data
var plain embed.FS
//go:embed data/*
var direct embed.FS
//go:embed all:data
var allFiles embed.FS
func has(f &embed.FS, path &string) int {
    _, err := f.ReadFile(path)
    if err == nil { return 1 }
    return 0
}
func main() {
    println(has(plain, "data/nested/π.txt"))
    println(has(plain, "data/.private"))
    println(has(plain, "data/_meta"))
    println(has(direct, "data/.private"))
    println(has(direct, "data/nested/.private"))
    println(has(allFiles, "data/nested/.private"))
    println(has(allFiles, "data/_meta"))
    println(has(allFiles, "data/inner/payload"))
    println(has(allFiles, "data/link"))
}
''', encoding="utf-8")
    expected = "1\n0\n0\n1\n0\n1\n1\n0\n0\n"
    expect("embedded selection", invoke(CLI, "run", source).stdout, expected)
    nest.rename(data / "inner")
    if os.name != "nt":
        (data / "link").symlink_to(asset)
    # A recursive walk skips the nested module and symlink. An explicit
    # selection of either would reject the whole declaration.
    text = source.read_text(encoding="utf-8")
    source.write_text(text.replace("data/*", "data/.*"), encoding="utf-8")
    expect("embedded boundaries", invoke(CLI, "run", source).stdout, expected)
    source.write_text(text, encoding="utf-8")
    reject("E101")

    dep = work / "deps" / "bundle"
    dep.mkdir(parents=True)
    (dep / "message.txt").write_bytes(b"imported")
    helper = dep / "bundle.gown"
    helper.write_text('package bundle\nimport _ "embed"\n//go:embed m*.txt\n'
                      'var msg string\nfunc Print() { println(msg) }\n')
    source.write_text('package main\nimport "bundle"\nfunc main() { bundle.Print() }\n')
    for options in (("--package-root", work / "deps"), ("--package", f"bundle={helper}")):
        expect("package-relative embedded data", invoke(CLI, "run", pkg, *options).stdout, "imported\n")


def check_environment(work):
    binary = work / ("environment" + EXT)
    invoke(CLI, "build", "tests/stdlib/environment.gown", "-o", binary)
    settings = dict(os.environ)
    for key in ("GOWN_ABSENT", "HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME",
                "APPDATA", "LOCALAPPDATA", "USERPROFILE"):
        settings.pop(key, None)
    settings["GOWN_이름"] = "값"
    settings.update(GOWN_KEY="world", GOWN_EMPTY="",
                    TMPDIR=str(work), TMP=str(work), TEMP=str(work))
    home, cache, config = (str(work / name) for name in ("home", "cache", "config"))
    platform_name = platform.system()

    def run(label, directories, **extra):
        result = subprocess.run([binary], cwd=work, env=dict(settings, **extra),
                                capture_output=True, text=True, encoding="utf-8", timeout=30)
        expected = ["true world true", "true  true", "false  true", "true 값 true",
                    "αworld.값/β", "ab$+c$^d$", "world.world", "xmissing"]
        expected.extend("false " if path is None else "true " + path for path in directories)
        expected.append(str(work))
        expect(label, (result.returncode, result.stdout.splitlines(), result.stderr), (0, expected, ""))

    run("missing user paths", (None, None, None))
    paths = (home, cache, config)
    if platform_name == "Darwin":
        paths = (home, home + "/Library/Caches", home + "/Library/Application Support")
    run("explicit user paths", paths, HOME=home, USERPROFILE=home,
        XDG_CACHE_HOME=cache, XDG_CONFIG_HOME=config, LOCALAPPDATA=cache, APPDATA=config)
    if platform_name == "Linux":
        run("relative XDG paths", (home, None, None), HOME=home,
            XDG_CACHE_HOME="cache", XDG_CONFIG_HOME="config")
        run("default XDG paths", (home, home + "/.cache", home + "/.config"), HOME=home)


def check_buffered_file(work):
    directory = work / "deferred-flush"
    directory.mkdir()
    binary = directory / ("buffered" + EXT)
    invoke(CLI, "build", "tests/stdlib/buffered-file.gown", "-o", binary)
    result = invoke(binary, cwd=directory)
    expect("buffered output", (result.stdout, result.stderr), ("", ""))
    for name, content in [("early.txt", b"one"), ("normal.txt", b"onetwo")]:
        expect(name, (directory / name).read_bytes(), content)


def check_programs(work):
    for name in (*PROGRAMS, *FIXTURES):
        source = f"tests/pass/{name}.gown" if name in FIXTURES else f"examples/{name}.gown"
        flags = package_flags(source)
        expect(source, invoke(CLI, "check", source, *flags).stdout, "")
        ir = invoke(CLI, "emit-llvm", source, *flags).stdout
        if "define i32 @main()" not in ir:
            raise SystemExit(f"{source}: missing LLVM entry point")
        run = invoke(CLI, "run", source, *flags)
        expect(name, run.stdout, PASS[source])
        if name == "go-default-log":
            expect("run standard error", run.stderr, DEFAULT_LOG)
        output = work / f"native {name}{EXT}"
        built = invoke(CLI, "build", source, *flags, "-o", output)
        expect("explicit build output", (built.stdout, built.stderr), ("", ""))
        expect("explicit executable", output.is_file(), True)
        launched = invoke(output)
        expect(output, launched.stdout, PASS[source])
        if name == "go-default-log":
            expect("native standard error", launched.stderr, DEFAULT_LOG)
    entry = "examples/local/main.gown"
    args = ["--package", "demo/counter=examples/local/counter.gown",
            "--package", "demo/math=examples/local/math.gown"]
    expect(entry, invoke(CLI, "run", entry, *args).stdout, "42\n")

    # Exercise default naming in an isolated working directory, including
    # dotted stems and paths with spaces. A second build must preserve it.
    source = work / "hello world.v1.gown"
    hello = (ROOT / "examples/hello.gown").read_text(encoding="utf-8")
    source.write_bytes(hello.replace("\n", "\r\n").encode("utf-8"))
    output = Path("build") / f"hello world.v1{EXT}"
    built = invoke(CLI, "build", source, cwd=work)
    expect("default build output", (built.stdout, built.stderr), ("", ""))
    exe = work / output
    expect("default executable", exe.is_file(), True)
    first = exe.read_bytes()
    invoke(CLI, "build", ROOT / "examples/counter.gown", "-o", output, cwd=work, reject=True)
    if exe.read_bytes() != first:
        raise SystemExit("a rejected build overwrote an existing executable")
    expect(output, invoke(exe, cwd=work).stdout, PASS["examples/hello.gown"])


def check_header(work):
    root = ROOT / "examples/native"
    flags = ("--lib", "--allocator", "external")
    generated = invoke(CLI, "emit-header", root, *flags).stdout
    expect("stable header", invoke(CLI, "emit-header", root / "native.gown", *flags).stdout, generated)
    (work / "native.h").write_text(generated, encoding="utf-8")
    module = work / "native.ll"
    module.write_text(invoke(CLI, "emit-llvm", root, *flags).stdout, encoding="utf-8")
    check_callers(invoke, os.getenv("GOWN_CLANG", "clang"), root, work)

    for name in ("abi-private", "abi-width", "callback-escape", "abi-field-loan", "raw-escape"):
        path = f"tests/fail/{name}.gown"
        expected = invoke(CLI, "check", path, reject=True)
        for action in ("emit-header", "emit-llvm", "run", "build"):
            args = ("-o", work / "rejected") if action == "build" else ()
            result = invoke(CLI, action, path, *args, reject=True, GOWN_CLANG=str(work / "missing"))
            expect(action, (result.stderr, result.stdout), (expected.stderr, ""))
            assert not (work / "rejected").exists()
    print("Headers: C11, C++17, 5 rejections, offsets 0/8/16, 2 callbacks, 1 allocation and 1 release at O0/O2")


def check_native_probe(work, name, expected):
    source = ROOT / "tests/platform" / f"{name}.gown"
    clang = os.getenv("GOWN_CLANG", "clang")
    (work / f"{name}.h").write_text(invoke(CLI, "emit-header", source, "--lib").stdout,
                                      encoding="utf-8")
    module = work / f"{name}.ll"
    module.write_text(invoke(CLI, "emit-llvm", source, "--lib").stdout, encoding="utf-8")
    for opt in ("-O0", "-O2"):
        exe = work / (name + opt + EXT)
        invoke(clang, "-std=c11", opt, "-Wno-override-module", "-I", work,
               source.with_suffix(".c"), module, "-o", exe, cwd=work)
        expect(opt, invoke(exe, cwd=work).stdout, expected)
    print(f"{name}: C and Gown agreed at O0/O2")


def check_allocator_boundary(work):
    source = ROOT / "tests/platform/allocator_boundary.gown"
    clang = os.getenv("GOWN_CLANG", "clang")
    flags = ("--lib", "--allocator", "external")
    header = invoke(CLI, "emit-header", source, *flags).stdout
    (work / "allocator_boundary.h").write_text(header, encoding="utf-8")
    code = invoke(CLI, "emit-llvm", source, *flags).stdout
    if any(f"@{symbol}(" in code for symbol in ("calloc", "realloc", "free")):
        raise SystemExit("buffer escaped the selected allocator family")
    module = work / "allocator_boundary.ll"
    # Only the test module redirects the terminal trap to inspect the counters.
    module.write_text(code.replace("@llvm.trap()", "@allocator_trap()"), encoding="utf-8")
    for opt in ("-O0", "-O2"):
        exe = work / ("allocator-boundary" + opt + EXT)
        invoke(clang, "-std=c11", opt, "-Wno-override-module", "-I", work,
               source.with_suffix(".c"), module, "-o", exe, cwd=work)
        for fail, counts in enumerate(((1, 2, 1), (0, 0, 0), (1, 0, 1), (1, 1, 1))):
            run = subprocess.run([exe, str(fail)], cwd=work, text=True, capture_output=True, timeout=10)
            acquired, resized, released = counts
            expected = f"acquired={acquired} resized={resized} released={released}\n"
            expect(f"allocator {opt} failure {fail}", (run.returncode, run.stdout, run.stderr),
                   (77 if fail else 0, expected, ""))
    print("Buffer allocator: 1 transfer, 2 resizes and 3 failures at O0/O2")


def check_developer_tools(work):
    package = work / "source files"
    package.mkdir()
    api = package / "api.gown"
    caller = package / "caller.gown"
    api.write_bytes("package main\n\n// Slice returns a borrowed suffix.\nfunc Slice(data &[]byte) &[]byte {\n    return data[1:]\n}\n\nfunc hidden() int { return 1 }\n\ntype Record struct { Public, private int; Name string }\ntype privateRecord struct { Secret int }\n\n// AddOne increments its argument.\nfunc AddOne(n int) int { return n+hidden() }\n".replace("\n", "\r\n").encode())
    caller.write_bytes("package main\nfunc main() {\n    println(AddOne(41))\n}\n".replace("\n", "\r\n").encode())
    doc = invoke(CLI, "doc", package).stdout
    assert "result borrows from data" in doc and "Public int" in doc
    assert "private" not in doc and "hidden" not in doc
    expect("debug run", invoke(CLI, "run", package, "--debug").stdout, "42\n")
    module = work / "lines.ll"
    module.write_text(invoke(CLI, "emit-llvm", package, "--debug").stdout)
    asm = work / "lines.s"
    invoke(os.getenv("GOWN_CLANG", "clang"), "-O0", "-S", "-Wno-override-module",
           "-Werror", module, "-o", asm)
    files = {}
    location = None
    for line in asm.read_text(encoding="utf-8").splitlines():
        items = line.strip().split()
        if not items:
            continue
        if items[0] in (".file", ".cv_file") and items[1].isdigit():
            files[items[1]] = line
        if items[0] in (".loc", ".cv_loc"):
            offset = 2 if items[0] == ".cv_loc" else 1
            location = items[offset:offset+2]
        if items[0] in ("call", "callq", "bl") and "gown.AddOne" in line:
            assert location and location[1] == "3" and "caller.gown" in files[location[0]], line
            break
    else:
        raise AssertionError("missing native AddOne call")

    caller.write_bytes("package main\nfunc main() {\n    a := []byte{1}\n    b := a\n    println(\"한글\"); println(len(a) + len(b))\n}\n".replace("\n", "\r\n").encode())
    first = invoke(CLI, "check", package, reject=True).stderr
    assert f"{caller}:5:32: E204" in first and f"{caller}:4:10:" in first
    baseline = None
    for action in ("check", "doc", "emit-llvm", "emit-header", "build", "run"):
        flags = ("-o", work / "broken") if action == "build" else ()
        result = invoke(CLI, action, package, "--diagnostics", "json", *flags,
                        reject=True, GOWN_CLANG=str(work / "missing"))
        assert not result.stdout and not (work / "broken").exists()
        issue = json.loads(result.stderr)
        assert issue["code"] == "E204" and issue["message"] in first and issue["help"] in first
        assert issue["span"] == {"file": str(caller), "line": 5, "column": 32}
        assert issue["related"][0]["span"] == {"file": str(caller), "line": 4, "column": 10}
        if baseline is not None:
            expect(action, issue, baseline)
        baseline = issue
    print("Developer tools: 6 JSON diagnostics, UTF-8 and CRLF, public API, native call at caller.gown line 3")


def compare_workloads(work):
    baseline = os.environ.get("GOWN_BASELINE")
    if not baseline:
        return
    import hashlib
    import sys

    sys.path.insert(0, str(ROOT / "scripts"))
    from package import TARGETS
    from workload import FIELDS, PHASES, summarize

    source = ROOT / "tests/stress/load.gown"
    clang = os.getenv("GOWN_CLANG", "clang")
    flags = (["-Xlinker", "legacy_stdio_definitions.lib", "-Xlinker", "psapi.lib", "-Xlinker", "ws2_32.lib"]
             if EXT else ["-pthread"])
    base = ROOT / "target/baseline"
    dest = ROOT / "target/baseline-build"
    subprocess.run(["cargo", "build", "--offline", "--locked", "--manifest-path", base / "Cargo.toml",
                    "--target-dir", dest], cwd=base, check=True, timeout=600)
    old = dest / "debug" / f"gown{EXT}"
    expect("baseline", invoke(old, "--version").stdout.strip(), "gown " + baseline)
    print("Stress versions", baseline, invoke(CLI, "version").stdout.strip(),
          invoke(clang, "--version").stdout.splitlines()[0])
    payload = json.dumps(list(range(200000)), separators=(",", ":")).encode()
    (work / "input.json").write_bytes(payload)
    events = []
    state = 713
    for i in range(4096):
        state = (state * 251 + 19) % 65521
        events.append(f"{i} {state%2} {state}\n")
    trace = "".join(events).encode()
    probe = ROOT / "tests/stress/probe.c"
    binaries = {}
    target = TARGETS[platform.system(), platform.machine().lower()]
    revision = invoke("git", "rev-parse", "HEAD").stdout.strip()
    reference = invoke("git", "rev-parse", "HEAD", cwd=base).stdout.strip()
    measurements = dict(target=target, candidate=revision, baseline=reference, trials=[],
                        failure_stages=[], outputs={})
    for label, cli, root in (("baseline", old, base), ("candidate", CLI, ROOT)):
        runtime = root / "compiler/gownc/src/llvm"
        ir = invoke(cli, "emit-llvm", source, "--tasks", "pool", "--allocator", "external").stdout
        module = work / f"{label}.ll"
        module.write_text(ir.replace("@main()", "@gown_test()").replace("@llvm.trap()", "@expected_trap()"))
        exe = work / (label + EXT)
        invoke(clang, "-O2", "-DGOWN_TASK_PROBE", "-Wno-override-module", module, probe,
               runtime / "scheduler/runtime.c", runtime / "net.c", "-o", exe, *flags)
        binaries[label] = exe

    for trial in range(4):
        order = ["baseline", "candidate"]
        if trial % 2:
            order.reverse()
        for label in order:
            exe = binaries[label]
            (work / "output.json").write_bytes(b"")
            lines = invoke(exe, cwd=work, GOWN_WORKERS="1", GOWN_FAIL_STAGE="0").stdout.splitlines()
            assert lines[:3] == ["4096", "200000", "64"] and len(lines) == 6, lines
            threads, peak = map(int, lines[3].split())
            cpu, acquired, released, attempts = map(int, lines[4].split())
            assert acquired == released and 0 < acquired <= attempts and threads > 0 and peak > 0
            for name, expected in (("events.txt", trace), ("output.json", payload)):
                actual = (work / name).read_bytes()
                expect(name, actual == expected, True)
                measurements["outputs"][name] = hashlib.sha256(actual).hexdigest()
            counts = list(map(int, lines[5].split()))
            assert len(counts) == len(PHASES), lines
            row = dict(build=label, trial=trial, phase_allocations=dict(zip(PHASES, counts)),
                       cpu_us=cpu, peak_bytes=peak, allocations=acquired, releases=released,
                       attempts=attempts, exe_bytes=exe.stat().st_size, threads=threads)
            measurements["trials"].append(row)
            print(f"Stress {label} trial={trial}", *(f"{k}={row[k]}" for k in FIELDS),
                  row["phase_allocations"])

    for stage in (1, 2, 3):
        result = subprocess.run([binaries["candidate"]], cwd=work, timeout=90, capture_output=True,
                                text=True, env=dict(os.environ, GOWN_WORKERS="1", GOWN_FAIL_STAGE=str(stage)))
        assert result.returncode == 77 and result.stderr == f"allocation failure stage {stage}\n", result
        measurements["failure_stages"].append(stage)
    for label, summary in summarize(measurements, revision, target).items():
        print("Stress median", label, *(summary[k] for k in ("cpu_us", "peak_bytes", "allocations", "exe_bytes")))
    (ROOT / "target/workload.json").write_text(json.dumps(measurements, indent=2) + "\n", encoding="utf-8")
    print("Stress: 4096 events, 200000 integers, 64 requests, 64 cancellations, 3 failure stages")


def check_relocation(work):
    from memory import instrument

    flags = ["-Xlinker", "legacy_stdio_definitions.lib"] if EXT else []
    for name, count, moves in (("owner-relocate", 13, 4), ("owner-growth", 834, 11),
                               ("map-growth", 68, 4)):
        path = f"tests/pass/{name}.gown"
        ir = invoke(CLI, "emit-llvm", path, "--allocator", "external").stdout
        module = work / f"relocate-{name}.ll"
        module.write_text(instrument(ir), encoding="utf-8")
        for opt in ("-O0", "-O2"):
            exe = module.with_suffix(EXT or ".bin")
            invoke(os.getenv("GOWN_CLANG", "clang"), opt, "-DGOWN_TEST_RELOCATE",
                   "-Wno-override-module", module, ROOT / "tests/memory.c", "-o", exe, *flags)
            expect(f"{name} forced relocation {opt}", invoke(exe, cwd=work).stdout,
                   PASS[path] + f"acquired={count} released={count} resized={moves}\n")


def check_channel_owners(work):
    # From go1.27.5 runtime/chan.go. Force both the waiting receiver
    # path and the ring buffer path, then wait for task epilogues.
    flags = (["-Xlinker", "legacy_stdio_definitions.lib", "-Xlinker", "psapi.lib"]
             if EXT else ["-pthread"])
    for path, releases in (
        ("examples/channel-transfer.gown", "owners 4/4 65"),
        ("tests/pass/channel-buffered.gown", "owners 4/4 65"),
        ("tests/pass/joined-capture.gown", "owners 5/5 42"),
        ("tests/pass/select-evaluation.gown", "owners 12/12 1 1 2 2 4 4 1 1 2 2"),
    ):
        ir = invoke(CLI, "emit-llvm", path, "--tasks", "pool", "--allocator", "external").stdout
        module = work / (Path(path).stem + "-owners.ll")
        module.write_text(ir.replace("@main()", "@gown_test()"), encoding="utf-8")
        for opt in ("-O0", "-O2"):
            exe = module.with_suffix(EXT or ".bin")
            invoke(os.getenv("GOWN_CLANG", "clang"), opt, "-DGOWN_TASK_PROBE", "-Wno-override-module",
                   module, ROOT / "tests/scheduler/ownership.c",
                   ROOT / "compiler/gownc/src/llvm/scheduler/runtime.c", "-o", exe, *flags)
            for workers in ("1", "3"):
                out = invoke(exe, cwd=work, GOWN_WORKERS=workers).stdout
                expect(f"{path} {opt} workers={workers}", out, PASS[path] + releases + "\n")
    print("Channel owners passed at O0/O2 with 1 and 3 workers", flush=True)


def check_workers(work):
    for name in ("select-workers", "select-owners", "deadlines"):
        source = f"tests/pass/{name}.gown"
        exe = work / f"{name}{EXT}"
        invoke(CLI, "build", source, "-o", exe)
        for trial in range(4):
            expect(f"{name} {trial}", invoke(exe, cwd=work).stdout, PASS[source])
    generic = "tests/pass/group-generic.gown"
    expect(generic, invoke(CLI, "run", generic).stdout, PASS[generic])
    loops = "tests/pass/defer-loop.gown"
    expect(loops, invoke(CLI, "run", loops).stdout, PASS[loops])
    payloads = "tests/pass/channel-payloads.gown"
    expect(payloads, invoke(CLI, "run", payloads).stdout, PASS[payloads])
    source = "tests/pass/channel-workers.gown"
    exe = work / f"producers{EXT}"
    invoke(CLI, "build", source, "-o", exe)
    for trial in range(8):
        expect(f"concurrent producers {trial}", invoke(exe, cwd=work).stdout, PASS[source])

    # The first receive observes closure by a different task. The compiler
    # cannot know that this receive always returns the synthetic zero.
    traps = {0xC000001D, 0x80000003} if EXT else {-signal.SIGILL, -signal.SIGTRAP}
    for name, action in (("send", "ch <- 1"), ("close", "close(ch)"),
                         ("select", "select { case ch <- 1: default: }")):
        source = work / f"closed-{name}.gown"
        source.write_text("package main\nfunc stop(out chan<- int) { close(out) }\n"
                          "func main() { ch := make(chan int, 1); go stop(ch); <-ch; "
                          + action + " }\n", encoding="utf-8")
        exe = work / f"closed-{name}{EXT}"
        invoke(CLI, "build", source, "-o", exe)
        failed = subprocess.run([exe], cwd=work, capture_output=True, timeout=10)
        code = failed.returncode & 0xFFFFFFFF if EXT else failed.returncode
        if code not in traps:
            raise SystemExit(f"{name} after concurrent close: expected a trap, got {code}")

    for name, action in (("send", "ch <- 1"), ("receive", "<-ch"),
                         ("select", "select { case <-ch: case ch <- 1: }"),
                         ("empty", "select {}")):
        source = work / f"nil-{name}.gown"
        source.write_text("package main\nfunc main() { var ch chan int; " + action + " }\n",
                          encoding="utf-8")
        exe = work / f"nil-{name}{EXT}"
        invoke(CLI, "build", source, "-o", exe)
        try:
            result = subprocess.run([exe], cwd=work, capture_output=True, timeout=0.5)
        except subprocess.TimeoutExpired:
            continue
        raise SystemExit(f"nil channel {name} returned early: {result}")


def channel_chain(work, count):
    """Use Go's pinned relay verbatim. Only adapt the CLI and final observation."""
    upstream = ROOT / "tests/scheduler/upstream/test/chan/goroutines.go"
    src = upstream.read_text(encoding="utf-8")
    imports = src[src.index("import ("):src.index("func f(")]
    parse = src[src.index("var n ="):src.index("leftmost :=")]
    src = src.replace(imports, "").replace(parse, f"n := {count}\n\t")
    expect("upstream observation", src.count("\t<-leftmost\n"), 1)
    program = work / f"chain-{count}.gown"
    program.write_text(src.replace("\t<-leftmost\n", "\tprintln(<-leftmost)\n"), encoding="utf-8")
    return program


def instrument_tasks(work, program, mode, opt="-O2", *, sockets=False):
    ir = invoke(CLI, "emit-llvm", program, "--tasks", mode).stdout
    module = work / f"{program.stem}-{mode}.ll"
    module.write_text(ir, encoding="utf-8")
    exe = module.with_suffix(EXT or ".bin")
    flags = ["-Xlinker", "legacy_stdio_definitions.lib", "-Xlinker", "psapi.lib"] if EXT else ["-pthread"]
    sources = ["tests/scheduler/probe.c"]
    if mode == "pool":
        sources.extend(["-DGOWN_TASK_PROBE", "compiler/gownc/src/llvm/scheduler/runtime.c"])
    if sockets:
        sources.extend(["-DGOWN_STACK_PROBE", "compiler/gownc/src/llvm/net.c"])
        if EXT:
            flags.extend(["-Xlinker", "ws2_32.lib"])
    invoke(os.getenv("GOWN_CLANG", "clang"), opt, "-Wno-override-module", module,
           *sources, "-o", exe, *flags)
    return exe


def measure_tasks(work):
    load = ROOT / "tests/scheduler/load.gown"
    stress = work / "stress.gown"
    stress.write_text(load.read_text(encoding="utf-8").replace("Count = 64", "Count = 10000"),
                      encoding="utf-8")
    for program, mode, tasks, trials in ((load, "native", 64, 3), (load, "pool", 64, 3),
                                          (stress, "pool", 10000, 1)):
        exe = instrument_tasks(work, program, mode)
        for trial in range(trials):
            sample = invoke(exe, cwd=work, GOWN_WORKERS="2").stdout.split()
            if len(sample) != 5:
                raise SystemExit(f"unexpected {mode} sample: {sample}")
            threads, peak, count, first, total = map(int, sample)
            if count != tasks or not (0 <= first <= total and total > 0 and peak > 0):
                raise SystemExit(f"bad {mode} counters: {sample}")
            if mode == "pool" and threads != 3 or mode == "native" and threads < tasks:
                raise SystemExit(f"unexpected {mode} thread count: {threads}")
            print(f"{mode} tasks={count} trial={trial} threads={threads} peak_bytes={peak} "
                  f"first_batch_ns={first} elapsed_ns={total} per_second={count * 1e9 / total:.1f}",
                  flush=True)


def check_pool(work):
    expect("nested wait and timer", invoke(CLI, "run", "tests/scheduler/nested.gown",
                                            GOWN_WORKERS="1").stdout, "42\n")
    for name in ("channels", "worker", "channel-transfer", "select", "cancel", "defer",
                 "wait-group", "closure"):
        source = f"examples/{name}.gown"
        exe = work / f"native {name}{EXT}"
        for workers in ("1", "3"):
            expect(f"{name} pool {workers}", invoke(exe, GOWN_WORKERS=workers).stdout, PASS[source])
    for name in ("channel-workers", "select-workers", "select-owners", "deadlines",
                 "group-generic", "defer-loop", "channel-payloads", "nested-capture"):
        source = f"tests/pass/{name}.gown"
        exe = work / f"pool-{name}{EXT}"
        invoke(CLI, "build", source, "--tasks", "pool", "-o", exe)
        for workers in ("1", "3"):
            expect(f"{name} pool {workers}", invoke(exe, GOWN_WORKERS=workers).stdout, PASS[source])
    for opt in ("-O0", "-O2"):
        socket = instrument_tasks(work, ROOT / "tests/scheduler/socket.gown", "pool", opt, sockets=True)
        for workers in ("1", "3"):
            expect(f"socket progress and stack cleanup {opt} workers={workers}",
                   invoke(socket, cwd=work, GOWN_WORKERS=workers).stdout, "42\n0\n-1\n")
        cancel = instrument_tasks(work, ROOT / "tests/scheduler/select-cancel.gown", "pool", opt)
        for workers in ("1", "3"):
            expect(f"select cancellation {opt} workers={workers}",
                   invoke(cancel, cwd=work, GOWN_WORKERS=workers).stdout, "256\n")
        exe = instrument_tasks(work, ROOT / "tests/scheduler/blocking.gown", "pool", opt)
        expect(f"foreign wait {opt}", invoke(exe, GOWN_WORKERS="1").stdout, "42\n")
    expect("Go channel chain", invoke(CLI, "run", channel_chain(work, 10000),
                                      GOWN_WORKERS="2").stdout, "1\n")
    print("Scheduler passed: 15 replays at 1 and 3 workers, blocked foreign calls at O0/O2, "
          "10,000 Go relays on 2 workers", flush=True)


def check_integer_traps(work):
    traps = {0xC000001D, 0x80000003} if EXT else {-signal.SIGILL, -signal.SIGTRAP}
    cases = [("float-high", "func f(n float64) int { return int(n) }", "f(1e30)"),
             ("float-low", "func f(n float32) uint8 { return uint8(n) }", "f(-1.0)"),
             ("float-nan", "func f(n float64) int { return int(n/n) }", "f(0.0)"),
             ("float-inf", "func f(n float64) int { return int(1.0/n) }", "f(0.0)"),
             ("group-negative", 'import "sync"\nfunc f(n int) int { var g sync.WaitGroup; g.Add(n); return 0 }', "f(-1)"),
             ("group-overflow", 'import "sync"\nfunc f(n int) int { var g sync.WaitGroup; g.Add(1); g.Add(n); return 0 }', "f(2147483647)"),
             ("group-done", 'import "sync"\nfunc f(n int) int { var g sync.WaitGroup; g.Add(n); g.Done(); return 0 }', "f(0)"),
             ("mutex-unlocked", 'import "sync"\nfunc f(flag bool) int { var m sync.Mutex; if flag { m.Lock() }; m.Unlock(); return 1 }', "f(false)"),
             ("rwmutex-exclusive", 'import "sync"\nfunc f(flag bool) int { var rw sync.RWMutex; if flag { rw.RLock() } else { rw.Lock() }; rw.Unlock(); return 1 }', "f(true)"),
             ("rwmutex-read", 'import "sync"\nfunc f(flag bool) int { var rw sync.RWMutex; if flag { rw.RLock() } else { rw.Lock() }; rw.RUnlock(); return 1 }', "f(false)"),
             ("cond-unlocked", 'import "sync"\nfunc f(flag bool) int { var m sync.Mutex; c := sync.NewCond(&mut m); if flag { c.L.Lock() }; c.Wait(); return 1 }', "f(false)"),
             ("ticker-zero", 'import "time"\nfunc f(n int) int { t := time.NewTicker(n); return len(t.C) }', "f(0)"),
             ("ticker-reset", 'import "time"\nfunc f(n int) int { t := time.NewTicker(1); t.Reset(n); return cap(t.C) }', "f(-1)"),
             ("negative-shift", "func f(n int) int { return 1 << n }", "f(-1)"),
             ("bits-overflow", 'import "math/bits"\nfunc f(n uint64) uint64 { q, _ := bits.Div64(1, 0, n); return q }', "f(1)"),
             ("bits-zero", 'import "math/bits"\nfunc f(n uint32) uint32 { q, _ := bits.Div32(0, 1, n); return q }', "f(0)"),
             ("narrow-byte", "func f(n int) byte { return byte(n) }", "f(256)"),
             ("narrow-signed", "func f(n int) int8 { return int8(n) }", "f(-129)"),
             ("negative-unsigned", "func f(n int) uint64 { return uint64(n) }", "f(-1)"),
             ("read-bytes-delim", 'import "bytes"\nfunc f(n int) int { var b bytes.Buffer; p, err := b.ReadBytes(n); return len(p) }', "f(-1)"),
             ("read-string-delim", 'import "bytes"\nfunc f(n int) int { var b bytes.Buffer; s, err := b.ReadString(n); return len(s) }', "f(256)"),
             ("invalid-buffer-text", 'import "bytes"\nfunc f(n int) int { var b bytes.Buffer; b.WriteByte(n); text := b.String(); return len(text) }', "f(255)"),
             ("invalid-scanner-text", 'import ("bytes"; "bufio")\nfunc f(n int) int { data := []byte{n}; r := bytes.NewReader(data); s := bufio.NewScanner(&mut r); s.Split(bufio.ScanBytes); s.Scan(); text := s.Text(); return len(text) }', "f(255)"),
             ("nul-scanner-text", 'import ("bytes"; "bufio")\nfunc f(n int) int { data := []byte{n}; r := bytes.NewReader(data); s := bufio.NewScanner(&mut r); s.Split(bufio.ScanRunes); s.Scan(); text := s.Text(); return len(text) }', "f(0)"),
             ("next-negative", 'import "bytes"\nfunc f(n int) int { var b bytes.Buffer; return len(b.Next(n)) }', "f(-1)"),
             ("truncate-past-end", 'import "bytes"\nfunc f(n int) int { var b bytes.Buffer; b.WriteString("ok"); b.Truncate(n); return b.Len() }', "f(3)"),
             ("truncate-negative", 'import "bytes"\nfunc f(n int) int { var b bytes.Buffer; b.Truncate(n); return b.Len() }', "f(-1)"),
             ("write-byte-high", 'import "bytes"\nfunc f(n int) int { var b bytes.Buffer; b.WriteByte(n); return b.Len() }', "f(256)"),
             ("csv-field-low", 'import ("encoding/csv"; "bytes")\nfunc f(n int) int { b := bytes.NewBufferString("a,b"); r := csv.NewReader(&mut b); r.Read(); line, _ := r.FieldPos(n); return line }', "f(-1)"),
             ("csv-field-high", 'import ("encoding/csv"; "bytes")\nfunc f(n int) int { b := bytes.NewBufferString("a,b"); r := csv.NewReader(&mut b); r.Read(); line, _ := r.FieldPos(n); return line }', "f(2)"),
             ("csv-field-wrap", 'import ("encoding/csv"; "bytes")\nfunc f(n int) int { b := bytes.NewBufferString("a,b"); r := csv.NewReader(&mut b); r.Read(); line, _ := r.FieldPos(n); return line }', "f(4611686018427387904)"),
             ("repeat-negative", 'import "strings"\nfunc f(n int) int { s := strings.Repeat("A", n); return len(s) }', "f(-1)"),
             ("repeat-wrap", 'import "bytes"\nfunc f(n int) int { b := []byte{0,1,2,3}; d := bytes.Repeat(b, n); return len(d) }', "f(4611686018427387904)"),
             ("unsigned-signed", "func f(n uint64) int { return int(n) }", "f(18446744073709551615)")]
    for name, function, call in cases:
        source = work / f"dynamic-{name}.gown"
        source.write_text(f"package main\n{function}\nfunc main() {{ println({call}) }}\n",
                          encoding="utf-8")
        exe = work / f"dynamic-{name}{EXT}"
        invoke(CLI, "build", source, "-o", exe)
        result = subprocess.run([exe], cwd=work, capture_output=True, timeout=10)
        code = result.returncode & 0xFFFFFFFF if EXT else result.returncode
        if code not in traps or result.stdout:
            raise SystemExit(f"{name}: expected a trap before printing, got {result}")


def check_clock_driver(work, name, expected):
    case = ROOT / f"tests/stdlib/{name}.gown"
    ir = invoke(CLI, "emit-llvm", case, "--tasks", "native").stdout
    assert "call i64 @clock.now()" in ir
    ir = ir.replace("call i64 @clock.now()", "call i64 @gown_test_now()")
    module = work / f"controlled-{name}.ll"
    module.write_text(ir + "\ndeclare i64 @gown_test_now()\n", encoding="utf-8")
    flags = ["-Xlinker", "legacy_stdio_definitions.lib"] if EXT else ["-pthread"]
    for opt in ("-O0", "-O2"):
        exe = work / (f"controlled-{name}" + opt + EXT)
        invoke(os.getenv("GOWN_CLANG", "clang"), opt, "-Wno-override-module", module,
               ROOT / "tests/data/time/ticks.c", "-o", exe, *flags)
        expect(f"{name} schedule {opt}", invoke(exe, cwd=work).stdout.splitlines(), expected)
    check_task_handoff(work, name)


def check_task_handoff(work, name):
    for opt in ("-O0", "-O2"):
        for mode in ("native", "pool"):
            shared = instrument_tasks(work, ROOT / f"tests/scheduler/{name}.gown", mode, opt)
            for workers in (("1", "3") if mode == "pool" else ("1",)):
                expect(f"{name} handoff {mode} {opt} {workers}",
                       invoke(shared, cwd=work, GOWN_WORKERS=workers).stdout, "ok\n")


def check_ticks(work):
    # Use an independent clock model. The pinned Go oracle uses testing/synctest.
    due = [7, 19, 133]
    expected = []
    now = 0
    for i in range(2048):
        now += i * 47 % 113
        for index, period in enumerate((7, 19, 0)):
            when = due[index]
            if now < when:
                expected.append("-1")
            else:
                expected.append(str(when))
                due[index] = ((now // period + 1) * period) if period else 2**63 - 1
        expected.extend(["-1", "-1"])
    check_clock_driver(work, "ticks", expected)

    # A due but unread value is still revocable. Reset keeps the same
    # receiver, replaces any pending delivery and starts a new phase.
    expected = []
    now, alarm, period, tick = 0, 7, 13, 13
    for i in range(4096):
        now += i * 29 % 73
        op = i % 9
        if op not in (5, 8):
            expected.append("0" if alarm is None else "1")
            if op in (0, 4):
                alarm = now + max(i * 19 % 61 - 7, 0)
            elif op in (1, 2):
                alarm = None
            elif op in (3, 6):
                alarm = now
            elif op == 7:
                alarm = now + 51
        if op in (1, 5):
            tick = None
        elif op in (2, 3, 6):
            period = i * 17 % 11 + 1 if op == 2 else 17
            tick = now + period
        if alarm is not None and now >= alarm:
            expected.append(str(alarm))
            alarm = None
        else:
            expected.append("-1")
        if tick is not None and now >= tick:
            expected.append(str(tick))
            tick += ((now - tick) // period + 1) * period
        else:
            expected.append("-1")
    check_clock_driver(work, "timers", expected)


def check_context_causes(work):
    # Every cancellation shares one clock reading. Keep call order observable.
    expected = []
    for i in range(256):
        parent = (3, 3, 1, 3)[i % 4]
        child = (3, 4, 1, 1)[i % 4]
        pairs = [(0, 0), (1, child), (1, child), (1, parent), (0, 0),
                 (1, 1), (2, 4), (1, child), (2, 2)]
        expected.extend(str(value) for pair in pairs for value in pair)
    check_clock_driver(work, "ctxcause", expected)


def check_context_deadlines(work):
    expected = []
    for i in range(512):
        first, second = i * 17 % 43 + 1, i * 7 % 61 + 1
        limit = str(min(first, second))
        # 0 active, 1 explicit cancellation, 2 deadline exceeded.
        parent = "2" if first <= second else "0"
        child = "1" if i % 5 == 0 else "2"
        expected.extend((limit, "0", parent, child, child, limit))
    check_clock_driver(work, "ctxdeadline", expected)


def check_zones(work):
    case = ROOT / "tests/data/time/zones.gown"
    ir = invoke(CLI, "emit-llvm", case, "--tasks", "native").stdout
    dependencies = ["-pthread"]
    if EXT:
        # Change only the host call. Exercise the native structure layout,
        # abbreviation extraction and transition calculation on Windows.
        assert ir.count("@GetTimeZoneInformation(") == 2
        ir = ir.replace("@GetTimeZoneInformation(", "@gown_test_zone(")
        dependencies = [case.with_suffix(".c"), "-Xlinker", "legacy_stdio_definitions.lib"]
    module = work / "zones.ll"
    module.write_text(ir, encoding="utf-8")
    for opt in ("-O0", "-O2"):
        exe = work / ("zones" + opt + EXT)
        invoke(os.getenv("GOWN_CLANG", "clang"), "-Wno-override-module", opt, module,
               *dependencies, "-o", exe, cwd=work)
        fixed = invoke(exe, cwd=work, TZ="Asia/Seoul").stdout
        ordinary = "12\n24\n12\n" * 2 + "PST\n0\n0\n"
        expect("calendar days in Seoul", fixed.splitlines()[21:], ordinary.splitlines())
        if EXT:
            expect("no transitions", fixed, "KST\n32400\n0\n" * 7 + ordinary)
        else:
            # Historical zone data can differ. Check the contemporary cases.
            expect("fixed zone", fixed.splitlines()[6:21], ["KST", "32400", "0"] * 5)
        pacific = invoke(exe, cwd=work, TZ="America/Los_Angeles", GOWN_TEST_PACIFIC="1").stdout
        winter, summer = "PST\n-28800\n0\n", "PDT\n-25200\n1\n"
        # April 1931 predates the historical US wartime rules. The tagged
        # Windows code applies the supplied recurring rule to every year.
        april_1931 = summer if EXT else winter
        expect("Pacific transitions", pacific,
               april_1931 + winter + summer + winter + summer * 2 + winter +
               "12\n23\n13\n12\n25\n11\nPDT\n-25200\n1\n")


def check_errors(work):
    for name in ERRORS:
        path = f"tests/fail/{name}.gown"
        line, code = FAIL[name]
        output = work / f"invalid-{name}{EXT}"
        first = None
        for action in ("check", "emit-llvm", "build", "run"):
            args = ["-o", output] if action == "build" else []
            result = invoke(CLI, action, path, *package_flags(path), *args, reject=True,
                            GOWN_CLANG=str(work / f"missing-clang{EXT}"))
            if (result.stdout or output.exists() or not result.stderr.startswith(f"{path}:{line}:")
                    or f": {code}:" not in result.stderr or "^" not in result.stderr):
                raise SystemExit(f"{action} {name}: expected {code} at line {line}, got {result}")
            if first is None:
                first = result.stderr
            expect(f"{action} {name}", result.stderr, first)


def main():
    target = ROOT / "target"
    tmp = target / "tmp"
    tmp.mkdir(parents=True, exist_ok=True)
    os.environ.update(TMPDIR=str(tmp), TMP=str(tmp), TEMP=str(tmp),
                      CARGO_HOME=str(target / "cargo-home"), CARGO_TARGET_DIR=str(target),
                      CLANG_MODULE_CACHE_PATH=str(target / "clang-cache"))
    print(f"Desktop: {platform.system()} {platform.machine()}", flush=True)
    for tool in ("rustc", "cargo", os.getenv("GOWN_CLANG", "clang")):
        subprocess.run([tool, "--version"], cwd=ROOT, check=True, timeout=30)
    for action in ("build", "test"):
        subprocess.run(["cargo", action, "--workspace", "--locked", "--offline"],
                       cwd=ROOT, check=True, timeout=900)
    version = (ROOT / "VERSION").read_bytes().decode("ascii")
    check_cli(CLI, version, tmp)
    check_standard_library(CLI, ROOT, tmp)
    for probe in sorted((ROOT / "tests/stdlib/api").rglob("*.gown")):
        invoke(CLI, "check", probe)
    with tempfile.TemporaryDirectory(prefix="gown desktop ", dir=tmp) as folder:
        work = Path(folder)
        check_programs(work)
        check_embedded_files(work)
        check_environment(work)
        check_buffered_file(work)
        check_zones(work)
        check_ticks(work)
        check_task_handoff(work, "zonefile")
        check_task_handoff(work, "afterfunc")
        check_task_handoff(work, "waitcount")
        check_task_handoff(work, "locks")
        check_task_handoff(work, "once")
        check_task_handoff(work, "oncefunc")
        check_task_handoff(work, "cond")
        check_task_handoff(work, "syncmap")
        check_context_deadlines(work)
        check_context_causes(work)
        check_task_handoff(work, "ctxafter")
        check_task_handoff(work, "atomicptr")
        check_task_handoff(work, "atomicvalue")
        check_task_handoff(work, "atomic")
        check_task_handoff(work, "ctxvalue")
        check_task_handoff(work, "pool")
        check_modules(CLI, work)
        check_tools(CLI, work)
        check_streams(CLI, work)
        check_structured(CLI, work)
        check_tcp(CLI, work)
        check_service(CLI, work)
        check_header(work)
        check_allocator_boundary(work)
        check_native_probe(work, "raw_words", "checked offsets 0 4 8\n")
        check_native_probe(work, "nested_layout", "nested native layout verified\n")
        check_developer_tools(work)
        compare_workloads(work)
        check_workers(work)
        check_relocation(work)
        check_channel_owners(work)
        check_errors(work)
        check_integer_traps(work)
        chain = channel_chain(work, 64)
        expect("native channel chain", invoke(CLI, "run", chain, "--tasks", "native").stdout, "1\n")
        expect("pooled channel chain", invoke(CLI, "run", chain, GOWN_WORKERS="1").stdout, "1\n")
        for opts in (["--tasks", "unknown"], ["--tasks", "pool", "--tasks", "native"]):
            bad = invoke(CLI, "run", chain, *opts, reject=True)
            if "--tasks" not in bad.stderr:
                raise SystemExit(f"unhelpful task option diagnostic: {bad.stderr}")
        check_pool(work)
        measure_tasks(work)
    print(f"Desktop passed: {len(PROGRAMS)+len(FIXTURES)} run/build pairs, local imports, default output, "
          f"overwrite protection, {len(ERRORS)} rejections across all four commands, "
          "8 producer trials, 8 select trials, 4 timer trials, 3 concurrent close traps, 4 blocked operations")


if __name__ == "__main__":
    main()
