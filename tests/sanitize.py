"""Test actual AddressSanitizer instrumentation on checked Gown buffer programs."""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
PACKAGE_FLAGS = {
    "tests/pass/go-sni.gown": ["--package", "gown/internal/tls=src/crypto/tls/selection.gown"],
    "examples/streams.gown": ["--package-root", "examples/local"],
    "examples/queue.gown": ["--package-root", "examples/local"],
    "tests/pass/go-queue.gown": ["--package-root", "examples/local"],
    "examples/local/records.gown": ["--package", "demo/tickets=examples/local/tickets.gown"],
}
CASES = {
    "examples/interfaces.gown": "8\nGown\n9\n",
    "examples/streams.gown": "cursor\n2\ntail\n1\nlast byte\n198\n",
    "tests/pass/go-copy-buffer.gown": "13\n13\n0\nwriteError\n0\ninvalid write result\n0\nlargeWriterError\n0\nshort write\n0\nmultiple Read calls return no data or error\n0\ninvalid read result\n0\nempty copy buffer\n",
    "examples/queue.gown": "9\n16\n63\n0\n7\n",
    "examples/generic-records.gown": "42\n7\n1\n10\n",
    "tests/pass/go-queue.gown": "32\n32\n21\n",
    "examples/names.gown": "3\n2\n1\n3\n10\n3\n2\n",
    "tests/pass/map-growth.gown": "64\n0\n62\n2052\n0\n64\n",
    "tests/pass/map-numeric.gown": "256\n271\ny\n1\n7\n1\n",
    "tests/pass/map-owned-key.gown": "2\n9\n10\n42\n",
    "tests/pass/go-map-copy.gown": "1\n5\n4\n",
    "tests/pass/map-records.gown": "2\nname\n3\n0\n1\n",
    "examples/owners.gown": "42\n77\n8\n3\n111\n42\n",
    "examples/nested.gown": "one\n1\n2\ntwo\n3\n0\ntwo\n3\n0\n",
    "tests/pass/go-clone.gown": "1\n2\n3\n1\n2\n3\n3\n2\n2\n0\n0\n",
    "tests/pass/owner-relocate.gown": "16\n43\n0\n76\n",
    "tests/pass/owner-growth.gown": "256\n512\n832\n1232\nx\n832\n",
    "tests/pass/owner-replace.gown": "",
    "tests/pass/owner-paths.gown": "17\n17\n42\n43\n",
    "tests/pass/cleanup-order.gown": "3\n42\n2\n11\n1\n<nil>\n42\n2\n11\n1\n3\nearly\n",
    "tests/pass/owner-queue.gown": "10\nbody\n1\n2\n",
    "tests/pass/group-generic.gown": "42\n70\n4294967295\n70\n",
    "tests/pass/defer-loop.gown": "3\n1\n5\n4\n3\n2\n1\n9\n7\n6\n5\n4\n3\n2\n1\n42\n",
    "examples/defer.gown": "1\n3\n2\n42\n11\n13\n7\n1\n4\n2\n42\n11\n14\n7\n",
    "examples/closure.gown": "41\n2\n42\n",
    "tests/pass/joined-capture.gown": "42\n1\n2\n",
    "tests/pass/nested-capture.gown": "42\n",
    "examples/variadic.gown": "0\n6\n42\n123\n3\n456\n65\n",
    "tests/pass/go-asn1.gown": (
        "ASN.1 structure error: superfluous leading zeros in length\n"
        "ASN.1 structure error: length too large\n"
        "ASN.1 syntax error: data truncated\n"
        "ASN.1 syntax error: indefinite length found (not DER)\n"
        "ASN.1 syntax error: truncated tag or length\n"
        "ASN.1 syntax error: truncated base 128 integer\n"
        "ASN.1 structure error: tags don't match\n"
        "ASN.1 structure error: integer too large\nok\n"
    ),
    "tests/pass/go-pem.gown": "output closed\nshort write\nok\n",
    "tests/pass/go-mime.gown": (
        "mime: invalid media parameter\nmime: expected token after slash\n"
        "mime: unexpected content after media subtype\nmime: duplicate parameter name\n"
        "mime: no media type\nmime: expected slash after first token\nok\n"
    ),
    "tests/pass/go-fmt.gown": "ok\n",
    "tests/pass/go-filepath.gown": "92\n59\nok\n" if os.name == "nt" else "47\n58\nok\n",
    "tests/pass/go-base64.gown": (
        "illegal base64 data at input byte 0\ninput: illegal base64 data at input byte 3\nok\n"
    ),
    "tests/pass/go-ascii85.gown": "ok\n",
    "tests/pass/go-escape.gown": "ok\n",
    "examples/wait-group.gown": "4\n48\n1\n",
    "examples/cancel.gown": "7\n",
    "tests/pass/deadlines.gown": "1\n2\n3\n4\n0\n0\n5\n",
    "examples/select.gown": "-1\n21\n42\n0\n",
    "tests/pass/select-workers.gown": "2080\n64\n1\n2\n3\n4\n6\n5\n2\n0\n",
    "tests/pass/select-evaluation.gown": "2\n3\n1\n10\n",
    "tests/pass/select-owners.gown": "1\n65\n2\n66\n",
    "examples/channels.gown": "42\n0\n",
    "examples/channel-transfer.gown": "65\n0\n",
    "tests/pass/channel-buffered.gown": "1\n65\n0\n",
    "tests/pass/channel-payloads.gown": "1\n2\n3\nread\n7\nsent\n",
    "examples/worker.gown": "42\n42\n42\n",
    "tests/pass/channel-workers.gown": "128\n256\n" * 3 + "4294967295\n",
    "tests/pass/channel-queue.gown": "1\n2\n2\n4294967295\n0\n9\n7\n8\n0\n",
    "examples/append-word.gown": "9\n99\n67305985\n4278321924\n",
    "examples/write-word.gown": "67305985\n99\n255\n2\n3\n4\n88\n",
    "examples/byte-order.gown": "67305985\n16909060\n4278321924\n",
    "tests/pass/clone-subranges.gown": "2\n2\n-4294967297\n43\n42\n0\n2\n2\n206\n255\n187\n0\n42\n",
    "tests/pass/clone-bounds.gown": "2\n42\n7\n99\n187\n",
    "examples/string-clone.gown": "0\nλ猫\nλ猫\n5\nnew\n",
    "examples/string-search.gown": "2\n7\n-1\n10\n2\n9\n2\n-1\n0\n1\nupdated\n",
    "tests/pass/float-owner.gown": "x12.5y\n12.5\n12.5\n",
    "tests/pass/go-decimals.gown": "20\n",
    "tests/pass/go-formats.gown": "90\n",
    "examples/decimal.gown": "12.5\n-0\n0.1\n1.6777216e+07\n1.7976931348623157e+308\n5e-324\n1e-45\n0.0001\n1e-05\ninvalid decimal syntax\nfloating-point value out of range\nNaN\n-Inf\n2.62\n",
    "examples/packets.gown": "16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30\n31\n4370\n320083222\n1664107662228069662\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30\n16\n18\n17\n22\n21\n20\n19\n30\n29\n28\n27\n26\n25\n24\n23\n31\n4370\n320083222\n1664107662228069662\n16\n18\n17\n22\n21\n20\n19\n30\n29\n28\n27\n26\n25\n24\n23\n18446744073709551615\n281474976710655\n",
    "examples/widths.gown": "18446744073709551615\n-32768\n-1\n0\n-256\n-128\n0\n65535\n517\n-32768\n0\n9223372036854775807\n255\n1\n0\n0\n1\n18446744073709551615\n",
    "examples/atoi.gown": "42\n+0042\ninvalid decimal syntax\n-9223372036854775808\ndecimal integer out of range\n",
    "examples/if-results.gown": "42\n41\n7\nabsent\n3\n",
    "examples/discard-results.gown": "produce\nlast\nfirst\n1\n42\n",
    "examples/short-circuit.gown": "42\n7\n1\n3\n5\n2\n",
    "tests/pass/short-cleanup.gown": "7\n1\n8\n2\n3\n",
    "examples/compare-func.gown": "7\n8\n29\n7\n3\n0\n-1\n-1\n7\n8\n9\n1\n",
    "examples/predicate-search.gown": "8\n5\n1\n8\n5\n1\n0\n-1\n",
    "tests/pass/map-join.gown": "1\n22\n11\n22\n1\n33\n22\n33\n",
    "tests/pass/map-min.gown": "7\n3\n11\n4\n",
    "tests/pass/map-end.gown": "17\n17\n23\n17\n17\n23\n",
    "tests/pass/map-partial.gown": "2\n6\n2\n3\n6\n2\n",
    "tests/pass/map-bounds.gown": "7\n7\n11\n5\n7\n11\n11\n5\n",
    "examples/map-predicate.gown": "1\n0\n0\n7\n42\n1\n0\n7\n7\n0\n42\n7\n0\n1\n",
    "examples/map-copy.gown": "2\n4\n17\n0\n-3\n42\n-3\n",
    "examples/map-equal.gown": "1\n1\n1\n0\n0\n0\n",
    "examples/map-clone.gown": "0\n0\n-10\n99\n1\n42\n0\n",
    "examples/extrema.gown": "11\n33\n11\n31\n",
    "examples/stable-sort.gown": "11\n13\n12\n21\n23\n22\n",
    "examples/comparator.gown": "7\n1\n3\n-2\n",
    "examples/binary-search.gown": "1\n4\n1\n",
    "examples/deferred-cleanup.gown": "first\n2\nsecond\n0\nfirst\n2\nupdated\n0\n",
    "examples/fallible-cleanup.gown": "first\n<nil>\nsecond\nclose failed\nautomatic\n",
    "tests/pass/close-paths.gown": "1\nold\n2\nnew\nwrite failed\n3\nexit\nearly\n4\ndiscard\n5\nagain\n<nil>\n6\nscope\n",
    "examples/named-results.gown": "0\n42\n42\n7\nnegative code\n0\n",
    "examples/bytes.gown": "1\n2\n0\n3\n-1\n2\n6\n0\n-1\n0\n1\n",
    "examples/local/records.gown": "1\nfirst\n4294967295\n-1\n1\nlast\n7\n",
    "tests/pass/owned-record.gown": "alphabet\n7\nbeta\n4\n10\nparse: input\ninput\n",
    "tests/pass/drop-fields.gown": "updated\n1\nupdated\n1\nsecond\n2\n",
    "examples/file-record.gown": "first\ninput\n2\n",
    "examples/imports.gown": "1\n-1\n-3\n7\n0\n",
    "tests/pass/slices.gown": "-1\n-1\n1\n-1\n2\n1\n1\n-1\n1\n1\n42\n",
    "examples/sql.gown": "Jo\nsql: no rows\n",
    "tests/pass/go-multi.gown": "ok\n",
    "tests/pass/go-section.gown": "ok\n",
    "tests/pass/go-io-readers.gown": "ok\n",
    "tests/pass/go-io.gown": "ok\n",
    "tests/pass/go-readers.gown": "ok\n",
    "tests/pass/go-length-temp.gown": "ok\n",
    "tests/pass/go-buffer-transfer.gown": "ok\n",
    "tests/pass/go-buffer-text.gown": "ok\n",
    "tests/pass/go-buffer-read.gown": "ok\n",
    "tests/pass/go-buffer-write.gown": "ok\n",
    "tests/pass/go-dumper.gown": "ok\n",
    "tests/pass/go-hex-stream.gown": "ok\n",
    "tests/pass/go-ascii85-stream.gown": "ok\n",
    "tests/pass/go-block-stream.gown": "ok\n",
    "tests/pass/go-heap.gown": "ok\n",
    "tests/pass/go-maphash.gown": "ok\n",
    "tests/pass/go-slice-edits.gown": "ok\n",
    "tests/pass/go-map-iterations.gown": "ok\n",
    "tests/pass/go-slice-consumers.gown": "ok\n",
    "tests/pass/go-part-sequences.gown": "97\n44\nok\n",
    "tests/pass/go-cuts.gown": "ok\n",
    "tests/pass/go-builder.gown": "ok\n",
    "tests/pass/go-special-case.gown": "ok\n",
    "tests/pass/go-cmp-or.gown": "ok\n",
    "tests/pass/go-iter-pull.gown": "ok\n",
    "tests/pass/go-iter-entries.gown": "ok\n",
    "tests/pass/go-error-inspection.gown": "ok\n",
    "tests/pass/go-append-numbers.gown": "ok\n",
    "tests/pass/go-quotes.gown": "ok\n",
    "tests/pass/go-fmt-output.gown": "ok\n",
    "tests/pass/go-flag-numbers.gown": "ok\n",
    "tests/pass/go-logger.gown": "ok\n",
    "tests/pass/go-default-log.gown": "ok\n",
    "tests/pass/go-fs.gown": "ok\n",
    "tests/pass/go-local-path.gown": "ok\n",
    "tests/pass/go-io-writers.gown": "ok\n",
    "tests/pass/go-nop-closer.gown": "ok\n",
    "tests/pass/go-offset.gown": "ok\n",
    "tests/pass/go-discard.gown": "ok\n",
    "tests/pass/go-split-funcs.gown": "ok\n",
    "tests/pass/go-scanner-split.gown": "ok\n",
    "tests/pass/go-scanner-buffer.gown": "ok\n",
    "tests/pass/go-buffered-writer.gown": "ok\n",
    "tests/pass/go-stream-errors.gown": "ok\n",
    "tests/pass/go-buffered-reader.gown": "ok\n",
    "tests/pass/go-reader-windows.gown": "ok\n",
    "tests/pass/go-reader-owned.gown": "ok\n",
    "tests/pass/go-environment.gown": "ok\n",
    "tests/pass/go-embedded.gown": "ok\n",
    "tests/pass/go-embed-dir.gown": "ok\n",
    "tests/pass/go-embed-open.gown": "ok\n",
    "tests/pass/go-fs-glob.gown": "ok\n",
    "tests/pass/go-fs-stat.gown": "ok\n",
    "tests/pass/go-fs-walk.gown": "ok\n",
    "tests/pass/go-expand.gown": "ok\n",
    "tests/pass/go-xml-escape.gown": "ok\n",
    "tests/pass/go-xml-tokens.gown": "ok\n",
    "tests/pass/go-record-slice.gown": "ok\n",
    "tests/pass/go-json-valid.gown": "ok\n",
    "tests/pass/go-json-indent.gown": "ok\n",
    "tests/pass/go-csv-writer.gown": "ok\n",
    "tests/pass/go-csv-reader.gown": "ok\n",
    "tests/pass/go-csv-batch.gown": "ok\n",
    "tests/pass/go-regexp.gown": "ok\n",
    "tests/pass/go-regexp-match.gown": "ok\n",
    "tests/pass/go-regexp-find.gown": "ok\n",
    "tests/pass/go-regexp-captures.gown": "ok\n",
    "tests/pass/go-regexp-replace.gown": "ok\n",
    "tests/pass/go-template-escape.gown": "ok\n",
    "tests/pass/go-jsontext-quote.gown": "ok\n",
    "tests/pass/go-jsontext-value.gown": "ok\n",
    "tests/pass/go-jsontext-canonical.gown": "ok\n",
    "tests/pass/go-tabwriter.gown": "ok\n",
    "tests/pass/go-text-scanner.gown": "ok\n",
    "tests/pass/go-template-parse.gown": "ok\n",
    "tests/pass/go-json-v2.gown": "ok\n",
    "tests/pass/go-gob.gown": "ok\n",
    "tests/pass/go-lzw.gown": "ok\n",
    "tests/pass/go-flate.gown": "ok\n",
    "tests/pass/go-deflate.gown": "ok\n",
    "tests/pass/go-list-ring.gown": "11\n22\n0\nok\n",
    "tests/pass/go-varint.gown": "ok\n",
    "tests/pass/go-checksums.gown": "ok\n",
    "tests/pass/go-encoding.gown": "ok\n",
    "tests/pass/go-hex.gown": (
        "encoding/hex: odd length hex string\n"
        "encoding/hex: invalid byte: U+0067 'g'\n"
        "encoding/hex: invalid byte: U+0001\n"
        "encoding/hex: invalid byte: U+0000\n"
        "encoding/hex: invalid byte: U+00FF 'ÿ'\n"
        "ok\n"
    ),
    "tests/pass/go-byte-split.gown": "ok\n",
    "tests/pass/go-byte-search.gown": "ok\n",
    "tests/pass/go-replace.gown": "ok\n",
    "tests/pass/go-fold.gown": "ok\n",
    "tests/pass/go-string-search.gown": "ok\n",
    "tests/pass/go-case.gown": "ok\n",
    "tests/pass/go-utf8.gown": "ok\n",
    "tests/pass/go-unicode.gown": "ok\n",
    "tests/pass/go-path-join.gown": "ok\n",
    "tests/pass/go-path-match.gown": "ok\n",
    "tests/pass/go-sni.gown": "ok\n",
    "tests/pass/go-split.gown": "ok\n",
    "tests/pass/go-flags.gown": "ok\n",
    "tests/pass/go-parse-values.gown": "ok\n",
    "tests/pass/go-file-server.gown": "ok\n",
    "tests/pass/go-content-type.gown": "ok\n",
    "tests/pass/go-http-redirect.gown": "ok\n",
    "tests/pass/go-http-status.gown": "ok\n",
    "tests/pass/go-string-ops.gown": "ok\n",
    "tests/pass/go-reflect.gown": "ok\n",
    "tests/pass/string-results.gown": "ok\n",
    "tests/pass/go-template.gown": "ok\n",
    "tests/pass/go-assign.gown": "ok\n",
    "tests/pass/go-multipart.gown": "ok\n",
    "tests/pass/go-os-errors.gown": "permission denied\nfile already exists\ninvalid argument\n",
    "tests/pass/go-time-format.gown": "ok\n",
    "tests/pass/go-calendar.gown": "ok\n",
    "tests/pass/go-time.gown": "ok\n",
    "tests/pass/go-time-layouts.gown": "02 Jan 06 15:04 MST\n02 Jan 06 15:04 -0700\n3:04PM\n",
    "tests/pass/sql-exec.gown": (
        "sql: converting argument #2's type: uint64 values with high bit set are not supported\n"
        "sql: converting argument #1's type: uint64 values with high bit set are not supported\n"
        "sql: no driver\ncommand failed\nok\n"
    ),
    "tests/pass/sql-rows.gown": "<nil>\ncafé\ncafé\nunexpected query\ncafé\nsql: no driver\ncafé\n",
    "examples/http.gown": "200\ntext/plain\n42\n",
    "tests/pass/http-routes.gown": ("404\n200\ntext/plain\nready\n201\ntext/custom\nkey=café\n"
                                    "201\ntext/custom\nkey=77\n404\n404\n404\n404\n"),
    "examples/first-line.gown": "first\n",
    "tests/pass/scanner.gown": "5\n6\nfirst\n<nil>\nAB\n<nil>\n2\n",
    "examples/load-user.gown": "7\nJo\n",
    "examples/read-file.gown": "42\ntests/data/answer.json\n",
    "tests/pass/strings.gown": "café\n5\n195\ncafé\n5\nok\n2\nend\n3\n0\n",
    "tests/pass/results.gown": "42\n7\n0\n",
    "examples/json-uint32.gown": "42\n7\n7\n",
    "examples/json.gown": "42\n2\n",
    "tests/pass/map-keys.gown": "0\n-10\n2\n999\n0\n10\n0\n",
    "tests/pass/field-view.gown": "3\n2\n42\n1\n",
    "tests/pass/view-origin.gown": "42\n7\n5\n8\n",
    "tests/pass/raw-word.gown": "41\n42\n0\n42\n",
    "tests/pass/raw-offset.gown": "42\n2\n40\n",
    "tests/pass/promoted.gown": "1\n2\n3\n4\n1\n42\n4\n2\n3\n",
    "tests/pass/method-value.gown": "40\n42\n42\n43\n",
    "tests/pass/generic-method.gown": "42\n43\n44\n45\n46\n3\n",
    "tests/pass/go-tokens.gown": "1000\n1001\n26\n9\n",
    "tests/pass/native-layout.gown": "16\n4\n4\n12\n8\n2\n4\n42\n",
    "tests/pass/view-results.gown": "5240000\n42\n5\n3\n",
    "examples/views.gown": "2\n111\n1\n",
    "examples/copy-string.gown": "3\n231\n140\n171\n44\n4\n206\n187\n231\n140\n5\n2\n107\n2\n120\n0\n0\n121\n",
    "examples/range-arrays.gown": "43\n22\n4294967295\n-4294967297\n42\n",
    "examples/index-byte.gown": "1\n3\n-1\n4\n1\n3\n0\n-1\n5\n5\n",
    "tests/pass/zero-byte.gown": "0\n6\n3\n0\n8\n",
    "tests/pass/zero-int.gown": "7\n6\n0\n4\n8\n",
    "tests/pass/byte-values.gown": "41\n255\n42\n206\n187\n1\n",
    "tests/pass/trim-bytes-update.gown": "81\n65\n1\n2\n66\n187\n",
    "examples/trim-bytes.gown": "3\n7\n65\n0\n255\n66\n65\n3\n114\n0\n",
    "examples/trim-space.gown": "λ 猫\n6\n206\nλ 猫\nreplaced\nstatic\n0\nGo\n",
    "examples/text-slices.gown": "λ猫\n5\nλ\n猫\n\ny\nxλ猫y\n1\n猫\ndone\n",
    "tests/pass/text-path.gown": "1\n0\n0\n0\n1\n0\n0\n1\n",
    "examples/text-views.gown": "aλb\n4\n206\n1\naλb\nnew\nlabel\nstatic\n2\n2\n98\n",
    "tests/pass/switch-cleanup.gown": "40\n42\n1\n44\n2\n46\n",
    "tests/pass/returned-bounds.gown": "2\n5\n11\n-22\n2\n3\n33\n44\n55\n3\n44\n2\n3\n33\n44\n2\n5\n-22\n2\n3\n44\n0\n",
    "examples/mutable-slices.gown": "4\n91\n1\n42\n4\n4\n92\n2\n7\n206\n187\n8\n",
    "examples/subranges.gown": "2\n7\n-7\n42\n1\n3\n-7\n0\n2\n128\n128\n77\n0\n",
    "examples/range.gown": "42\n40\n0\n1\n2\n4\n206\n187\n",
    "tests/pass/range-cleanup.gown": "91\n255\n91\n255\n12\n1\n",
    "examples/copy.gown": "2\n-17\n9\n42\n3\n8\n-17\n2\n255\n1\n3\n0\n0\n255\n",
    "examples/buffers.gown": "1\n42\n",
    "examples/packages.gown": "2\n5\n7\n",
    "tests/pass/cleanup.gown": "42\n42\n3\n255\n",
}


def run():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="asan-") as tmp:
        src, exe = Path(tmp) / "program.ll", Path(tmp) / "program"
        for file, expected in CASES.items():
            ir = subprocess.check_output([CLI, "emit-llvm", ROOT / file, *PACKAGE_FLAGS.get(file, ())], text=True, timeout=15)
            ir = re.sub(r"^(define [^\n]*) \{$", r"\1 sanitize_address {", ir, flags=re.M)
            src.write_text(ir)
            flags = [CLANG, "-O0", "-fsanitize=address", "-Wno-override-module", src]
            probe = subprocess.check_output([*flags, "-S", "-emit-llvm", "-o", "-"], timeout=30)
            if b"call void @__asan_report" not in probe:
                raise SystemExit(f"no ASan access checks in {file}")
            subprocess.run([*flags, "-o", exe], check=True, timeout=30)
            output = subprocess.check_output([exe], text=True, timeout=15)
            if output != expected:
                raise SystemExit(f"unexpected output for {file}: {output}")
        print(f"ASan: {len(CASES)} instrumented native cases passed")


if __name__ == "__main__":
    run()
