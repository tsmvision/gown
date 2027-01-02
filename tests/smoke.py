"""Test the actual CLI and native binaries without external packages or network."""
from pathlib import Path
import argparse
import os
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
ENCODING_PROGRAMS = {
    "tests/pass/go-checksums.gown": "ok\n",
    "tests/pass/go-encoding.gown": "ok\n",
    "tests/pass/go-varint.gown": "ok\n",
}
INTERFACE_PROGRAMS = {
    **ENCODING_PROGRAMS,
    "tests/pass/go-hex-stream.gown": "ok\n",
    "tests/pass/go-ascii85-stream.gown": "ok\n",
    "tests/pass/go-block-stream.gown": "ok\n",
    "tests/pass/go-heap.gown": "ok\n",
    "tests/pass/method-value.gown": "40\n42\n42\n43\n",
    "examples/interfaces.gown": "8\nGown\n9\n",
    "examples/streams.gown": "cursor\n2\ntail\n1\nlast byte\n198\n",
    "tests/pass/go-copy-buffer.gown": "13\n13\n0\nwriteError\n0\ninvalid write result\n0\nlargeWriterError\n0\nshort write\n0\nmultiple Read calls return no data or error\n0\ninvalid read result\n0\nempty copy buffer\n",
}

RECORD_PROGRAMS = {
    "tests/pass/go-maphash.gown": "ok\n",
    "tests/pass/go-list-ring.gown": "11\n22\n0\nok\n",
    "examples/queue.gown": "9\n16\n63\n0\n7\n",
    "examples/generic-records.gown": "42\n7\n1\n10\n",
    "tests/pass/go-queue.gown": "32\n32\n21\n",
}


def package_flags(source):
    if source in ("tests/pass/go-sni.gown", "tests/fail/sni-moved.gown"):
        return ["--package", "gown/internal/tls=src/crypto/tls/selection.gown"]
    if source in ("examples/streams.gown", "examples/queue.gown", "tests/pass/go-queue.gown") or source.startswith("tests/fail/queue-"):
        return ["--package-root", "examples/local"]
    return []


MAP_PROGRAMS = {
    "examples/names.gown": "3\n2\n1\n3\n10\n3\n2\n",
    "tests/pass/map-growth.gown": "64\n0\n62\n2052\n0\n64\n",
    "tests/pass/map-numeric.gown": "256\n271\ny\n1\n7\n1\n",
    "tests/pass/map-owned-key.gown": "2\n9\n10\n42\n",
    "tests/pass/go-map-iterations.gown": "ok\n",
    "tests/pass/go-slice-consumers.gown": "ok\n",
    "tests/pass/go-map-copy.gown": "1\n5\n4\n",
    "tests/pass/map-records.gown": "2\nname\n3\n0\n1\n",
}
OWNER_PROGRAMS = {
    "tests/pass/promoted.gown": "1\n2\n3\n4\n1\n42\n4\n2\n3\n",
    "examples/owners.gown": "42\n77\n8\n3\n111\n42\n",
    "examples/nested.gown": "one\n1\n2\ntwo\n3\n0\ntwo\n3\n0\n",
    "tests/pass/go-slice-edits.gown": "ok\n",
    "tests/pass/go-part-sequences.gown": "97\n44\nok\n",
    "tests/pass/go-clone.gown": "1\n2\n3\n1\n2\n3\n3\n2\n2\n0\n0\n",
    "tests/pass/owner-relocate.gown": "16\n43\n0\n76\n",
    "tests/pass/owner-growth.gown": "256\n512\n832\n1232\nx\n832\n",
    "tests/pass/owner-replace.gown": "",
    "tests/pass/owner-paths.gown": "17\n17\n42\n43\n",
    "tests/pass/cleanup-order.gown": "3\n42\n2\n11\n1\n<nil>\n42\n2\n11\n1\n3\nearly\n",
    "tests/pass/owner-queue.gown": "10\nbody\n1\n2\n",
}
PASS = {
    **INTERFACE_PROGRAMS,
    **RECORD_PROGRAMS,
    **MAP_PROGRAMS,
    **OWNER_PROGRAMS,
    "examples/floats.gown": "1.75\n16777216\n16777217\n-2.5\n2.5\n5.25\n-5\n-1.25\n7\n1\n+Inf\n-Inf\nNaN\n1\n2\n-0\n",
    "examples/decimal.gown": "12.5\n-0\n0.1\n1.6777216e+07\n1.7976931348623157e+308\n5e-324\n1e-45\n0.0001\n1e-05\ninvalid decimal syntax\nfloating-point value out of range\nNaN\n-Inf\n2.62\n",
    "tests/pass/go-decimals.gown": "20\n",
    "tests/pass/go-formats.gown": "90\n",
    "tests/pass/float-owner.gown": "x12.5y\n12.5\n12.5\n",
    "examples/packets.gown": "16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30\n31\n4370\n320083222\n1664107662228069662\n16\n17\n18\n19\n20\n21\n22\n23\n24\n25\n26\n27\n28\n29\n30\n16\n18\n17\n22\n21\n20\n19\n30\n29\n28\n27\n26\n25\n24\n23\n31\n4370\n320083222\n1664107662228069662\n16\n18\n17\n22\n21\n20\n19\n30\n29\n28\n27\n26\n25\n24\n23\n18446744073709551615\n281474976710655\n",
    "examples/widths.gown": "18446744073709551615\n-32768\n-1\n0\n-256\n-128\n0\n65535\n517\n-32768\n0\n9223372036854775807\n255\n1\n0\n0\n1\n18446744073709551615\n",
    "examples/bits.gown": "255\n240\n4294967295\n-1\n3\n6\n-1\n0\n-4294967296\n0\n-1\n0\n0\n0\n239\n3\n6\n",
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
    "tests/pass/go-base32.gown": "illegal base32 data at input byte 8\nok\n",
    "tests/pass/go-bits-div.gown": "ok\n",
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
    "examples/callback-inference.gown": "-4294967297\n4294967295\n1\n2\n0\n0\n4294967295\n12\n",
    "examples/predicates.gown": "-7\n0\n42\n1\n",
    "tests/pass/clone-subranges.gown": "2\n2\n-4294967297\n43\n42\n0\n2\n2\n206\n255\n187\n0\n42\n",
    "tests/pass/clone-bounds.gown": "2\n42\n7\n99\n187\n",
    "examples/string-clone.gown": "0\nλ猫\nλ猫\n5\nnew\n",
    "examples/string-search.gown": "2\n7\n-1\n10\n2\n9\n2\n-1\n0\n1\nupdated\n",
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
    "examples/division.gown": "42\n-3\n-2\n-3\n2\n-9223372036854775808\n0\n2147483647\n1\n",
    "examples/explicit-callbacks.gown": "42\n1\n",
    "examples/generic-predicate.gown": "3\n123\n4294967295\n1\n",
    "examples/boolean-callbacks.gown": "1\n0\n1\n-4294967297\n4294967295\n-7\n42\n",
    "examples/generic-transform.gown": "-14\n42\n42\n1\n",
    "examples/generic-callbacks.gown": "42\n0\n",
    "examples/callback-events.gown": "4294967295\ndone\n",
    "examples/deferred-cleanup.gown": "first\n2\nsecond\n0\nfirst\n2\nupdated\n0\n",
    "examples/fallible-cleanup.gown": "first\n<nil>\nsecond\nclose failed\nautomatic\n",
    "tests/pass/close-paths.gown": "1\nold\n2\nnew\nwrite failed\n3\nexit\nearly\n4\ndiscard\n5\nagain\n<nil>\n6\nscope\n",
    "examples/conversions.gown": "2147483648\n4294967295\n0\n",
    "examples/named-results.gown": "0\n42\n42\n7\nnegative code\n0\n",
    "examples/constant-groups.gown": "10\n20\n40\n40\n42\n44\n0\n",
    "examples/constants.gown": "42\n12\n4294967295\n",
    "examples/bytes.gown": "1\n2\n0\n3\n-1\n2\n6\n0\n-1\n0\n1\n",
    "examples/type-sets.gown": "42\n4294967295\n1\n",
    "examples/multi-callbacks.gown": "1234\n4\n42\n12345678\n8\n",
    "examples/binary-callbacks.gown": "42\n42\n",
    "tests/pass/callback-order.gown": "12\n2\n4294967295\n",
    "examples/mixed-fields.gown": "-7\n0\n1\n0\n",
    "examples/cleanup.gown": "7\n",
    "tests/pass/drop-paths.gown": "90\n91\n1\n2\n3\n4\n5\n6\n7\n8\n9\n11\n10\n12\n0\n",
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
    "tests/pass/go-hex.gown": (
        "encoding/hex: odd length hex string\n"
        "encoding/hex: invalid byte: U+0067 'g'\n"
        "encoding/hex: invalid byte: U+0001\n"
        "encoding/hex: invalid byte: U+0000\n"
        "encoding/hex: invalid byte: U+00FF 'ÿ'\n"
        "ok\n"
    ),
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
    "tests/pass/go-zlib.gown": "ok\n",
    "tests/pass/go-gzip.gown": "ok\n",
    "tests/pass/go-bzip2.gown": "ok\n",
    "tests/pass/go-tar.gown": "ok\n",
    "tests/pass/go-zip.gown": "ok\n",
    "tests/pass/go-zip-writer.gown": "ok\n",
    "tests/pass/go-color.gown": "ok\n",
    "tests/pass/go-image.gown": "ok\n",
    "tests/pass/go-draw.gown": "ok\n",
    "tests/pass/go-ycbcr.gown": "ok\n",
    "tests/pass/go-png.gown": "ok\n",
    "tests/pass/go-pngdecode.gown": "ok\n",
    "tests/pass/go-pngencode.gown": "ok\n",
    "tests/pass/go-gif.gown": "ok\n",
    "tests/pass/go-gifall.gown": "ok\n",
    "tests/pass/go-gifencode.gown": "ok\n",
    "tests/pass/go-jpeg.gown": "ok\n",
    "tests/pass/go-jpegdecode.gown": "ok\n",
    "tests/pass/go-jpegencode.gown": "ok\n",
    "tests/pass/go-timeunits.gown": "ok\n",
    "tests/pass/go-duration.gown": "ok\n",
    "tests/pass/go-timelayout.gown": "ok\n",
    "tests/pass/go-dates.gown": "ok\n",
    "tests/pass/go-locparse.gown": "ok\n",
    "tests/pass/go-timewire.gown": "ok\n",
    "tests/pass/go-ticks.gown": "ok\n",
    "tests/pass/go-timers.gown": "ok\n",
    "tests/pass/go-timecalc.gown": "ok\n",
    "tests/pass/go-parseerror.gown": "ok\n",
    "tests/pass/go-daylight.gown": "ok\n",
    "tests/pass/go-locationdata.gown": "ok\n",
    "tests/pass/go-zonebounds.gown": "ok\n",
    "tests/pass/go-zonefile.gown": "ok\n",
    "tests/pass/go-afterfunc.gown": "ok\n",
    "tests/pass/go-tzdata.gown": "ok\n",
    "tests/pass/go-waitcount.gown": "ok\n",
    "tests/pass/go-locks.gown": "ok\n",
    "tests/pass/go-once.gown": "ok\n",
    "tests/pass/go-oncefunc.gown": "ok\n",
    "tests/pass/go-cond.gown": "ok\n",
    "tests/pass/go-syncmap.gown": "ok\n",
    "tests/pass/go-pool.gown": "ok\n",
    "tests/pass/go-ctxvalue.gown": "ok\n",
    "tests/pass/go-ctxdeadline.gown": "ok\n",
    "tests/pass/go-ctxcause.gown": "ok\n",
    "tests/pass/go-ctxafter.gown": "ok\n",
    "tests/pass/go-atomic.gown": "ok\n",
    "tests/pass/go-atomicvalue.gown": "ok\n",
    "tests/pass/go-atomicptr.gown": "ok\n",
    "tests/pass/go-testing.gown": "ok\n",
    "tests/pass/go-testtb.gown": "ok\n",
    "tests/pass/go-testattr.gown": "ok\n",
    "tests/pass/go-testhelper.gown": "ok\n",
    "tests/pass/go-testexit.gown": "ok\n",
    "tests/pass/go-testformat.gown": "ok\n",
    "tests/pass/go-testcleanup.gown": "ok\n",
    "tests/pass/go-testcontext.gown": "ok\n",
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
    "examples/maps.gown": "3\n1\n0\n42\n",
    "tests/pass/map-keys.gown": "0\n-10\n2\n999\n0\n10\n0\n",
    "tests/pass/uint32.gown": "4294967295\n0\n42\n4294967295\n",
    "tests/pass/field-view.gown": "3\n2\n42\n1\n",
    "tests/pass/view-origin.gown": "42\n7\n5\n8\n",
    "tests/pass/raw-word.gown": "41\n42\n0\n42\n",
    "tests/pass/raw-offset.gown": "42\n2\n40\n",
    "tests/pass/generic-method.gown": "42\n43\n44\n45\n46\n3\n",
    "tests/pass/go-tokens.gown": "1000\n1001\n26\n9\n",
    "tests/pass/native-layout.gown": "16\n4\n4\n12\n8\n2\n4\n42\n",
    "tests/pass/view-results.gown": "5240000\n42\n5\n3\n",
    "examples/views.gown": "2\n111\n1\n",
    "examples/packages.gown": "2\n5\n7\n",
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
    "examples/switch.gown": "2\n0\n2\n10\n4\n0\n2\n3\n4\n30\n5\n0\n2\n3\n4\n20\n-1\n0\n1\n42\n41\n4294967295\n6\n",
    "examples/mutable-slices.gown": "4\n91\n1\n42\n4\n4\n92\n2\n7\n206\n187\n8\n",
    "examples/subranges.gown": "2\n7\n-7\n42\n1\n3\n-7\n0\n2\n128\n128\n77\n0\n",
    "examples/range.gown": "42\n40\n0\n1\n2\n4\n206\n187\n",
    "tests/pass/range-cleanup.gown": "91\n255\n91\n255\n12\n1\n",
    "examples/copy.gown": "2\n-17\n9\n42\n3\n8\n-17\n2\n255\n1\n3\n0\n0\n255\n",
    "examples/buffers.gown": "1\n42\n",
    "tests/pass/cleanup.gown": "42\n42\n3\n255\n",
    "examples/fields.gown": "40\n42\n",
    "examples/arrays.gown": "42\n",
    "tests/pass/branches.gown": "0\n2\n3\n",
    "examples/compare.gown": "-1\n1\n0\n1\n1\n",
    "examples/generic-forward.gown": "-7\n4294967295\n0\n1\n1\n",
    "examples/generic-inputs.gown": "-7\n1\n4294967295\n0\n123\n1\n",
    "examples/generic-results.gown": "-7\n42\n4294967295\n4294967295\n7\n1\n0\n",
    "examples/generic-locals.gown": "-7\n0\n4294967295\n0\n1\n",
    "examples/generic-borrows.gown": "42\n42\n4294967295\n1\n",
    "tests/pass/generic-indices.gown": "4294967295\n41\n2\n2\n1\n",
    "examples/callbacks.gown": "42\n81\n",
    "examples/hello.gown": "Hello, Gown!\n",
    "examples/counter.gown": "40\n42\n",
    "examples/borrowing.gown": "10\n20\n20\n",
    "examples/arithmetic.gown": "42\n14\n",
    "tests/pass/utf8.gown": '안녕, Gown! "100%"\n5\n',
    "tests/pass/alias-end.gown": "40\n42\n",
}
SEQUENCE_NOTES = {
    "byte-pattern-suffix": "9:8: bytes.LastIndex returns 3. The expression at the error evaluates to 0",
    "byte-prefix-order": "9:11: bytes.Compare returns 1. The expression at the error evaluates to 0",
    "byte-known-suffix": "8:8: bytes.LastIndexByte returns 2. The expression at the error evaluates to 0",
    "binary-value": "8:10: binary.LittleEndian.Uint32 returns 2147483648. The expression at the error evaluates to 0",
    "byte-pattern-count": "10:7: bytes.Count returns 1",
    "byte-sparse-search": "9:7: bytes.IndexByte returns -1 because the search found no match",
    "binary-end": "7:12: slices.BinarySearch returns 4",
    "int-compare": "8:10: slices.Compare returns 0 because the inputs compare equal",
    "int-search": "7:9: slices.Index returns -1 because the search found no match",
    "zero-search": "7:9: bytes.IndexByte returns -1 because the search found no match",
    "search-self": "7:9: bytes.Index returns 0. The expression at the error evaluates to -1",
    "search-full": "7:9: strings.LastIndex returns 0. The expression at the error evaluates to -1",
    "search-split": "7:9: strings.LastIndexByte returns 4",
    "search-miss": "7:9: bytes.IndexByte returns -1 because the search found no match",
    "pattern-count": "8:7: bytes.Count returns 3",
    "pattern-end": "7:9: strings.LastIndex returns 5",
    "pattern-order": "7:10: strings.Compare returns 0 because the inputs compare equal",
    "compare-self": "8:10: strings.Compare returns 0 because the inputs compare equal",
}
FAIL = {"channel-direction": (4, "E102"), "channel-closed": (7, "E208"),
        "select-default": (6, "E002"), "select-moved": (11, "E204"),
        "select-closed": (10, "E208"),
        "defer-nested": (8, "E206"),
        "interface-missing": (8, "E102"),
        "interface-mut": (5, "E203"),
        "interface-result": (6, "E205"),
        "interface-view": (10, "E201"),
        "interface-escape": (9, "E205"),
        "interface-mode": (10, "E102"),
        "interface-overlap": (9, "E201"),
        "interface-detached": (9, "E207"),
        "queue-loan": (10, "E201"),
        "queue-args": (6, "E102"),
        "queue-moved": (9, "E204"),
        "queue-receiver": (8, "E203"),
        "record-compare": (9, "E102"),
        "record-args": (8, "E102"),
        "exchange-loan": (8, "E201"),
        "map-entry": (7, "E201"),
        "map-key-moved": (7, "E204"),
        "map-range": (7, "E201"),
        "map-take": (10, "E201"),
        "map-value": (7, "E202"),
        "map-bounds": (7, "E104"),
        "field-view-conflict": (17, "E201"),
        "view-ambiguous": (10, "E205"),
        "view-receiver": (18, "E205"),
        "cleanup-twice": (14, "E204"),
        "cleanup-after": (14, "E206"),
        "raw-outside": (8, "E304"),
        "raw-nested": (7, "E304"),
        "raw-null": (6, "E304"),
        "raw-misaligned": (6, "E304"),
        "raw-range": (6, "E304"),
        "raw-escape": (6, "E205"),
        "native-alignment": (3, "E301"),
        "native-layout-private": (7, "E301"),
        "foreign-buffer": (4, "E301"),
        "method-retained": (9, "E201"),
        "method-projection": (11, "E102"),
        "method-escape": (9, "E205"),
        "method-constraint": (8, "E102"),
        "method-inference": (8, "E102"),
        "method-interface": (4, "E102"),
        "method-borrow": (9, "E203"),
        "promoted-duplicate": (7, "E101"),
        "promoted-parent": (7, "E101"),
        "promoted-moved": (9, "E204"),
        "number-separator": (4, "E001"),
        "signature-newline": (3, "E002"),
        "owner-twice": (8, "E209"), "owner-loan": (6, "E201"), "owner-hole": (8, "E209"), "owner-path": (12, "E209"),
        "owner-field": (7, "E205"), "owner-take": (9, "E104"),
        "fractional-int": (4, "E102"), "float-mask": (5, "E102"),
        "packet-short": (7, "E104"),
        "byte-width": (4, "E102"), "signed-width": (5, "E105"),
        "negative-shift": (7, "E108"),
        "defer-owner": (8, "E204"), "defer-loan": (8, "E201"),
        "capture-interface": (9, "E207"), "capture-method": (7, "E207"),
        "capture-owner": (8, "E204"), "capture-borrow": (6, "E207"),
        "nested-capture-owner": (10, "E204"), "nested-capture-borrow": (6, "E207"),
        "filepath-loan": (8, "E201"),
        "fmt-moved": (8, "E204"),
        "mime-loan": (8, "E201"),
        "pem-moved": (8, "E204"),
        "asn1-target": (8, "E203"),
        "sql-exec-moved": (9, "E204"),
        "time-constant": (6, "E202"),
        "time-unix": (6, "E102"),
        "time-parse": (6, "E102"),
        "os-permission": (6, "E102"),
        "multi-source": (9, "E201"),
        "section-source": (9, "E201"),
        "tee-writer": (9, "E201"),
        "io-read-all": (8, "E201"), "io-read-dst": (7, "E203"),
        "reader-source": (8, "E201"),
        "length-temp-cap": (7, "E102"),
        "buffer-self-copy": (7, "E201"),
        "buffer-text": (8, "E105"),
        "buffer-next-loan": (8, "E201"),
        "buffer-truncate": (9, "E104"),
        "dumper-loan": (11, "E201"),
        "hex-reader-loan": (12, "E201"),
        "ascii85-reader-loan": (12, "E201"),
        "base32-reader-loan": (12, "E201"),
        "base64-writer-loan": (12, "E201"),
        "base64-alphabet": (11, "E102"),
        "maphash-shared": (6, "E203"),
        "maphash-moved": (10, "E204"),
        "maphash-seed": (7, "E105"),
        "heap-shared": (6, "E203"),
        "heap-overlap": (15, "E201"),
        "heap-index": (6, "E104"),
        "sort-text-loan": (7, "E201"),
        "slice-edit-index": (6, "E104"),
        "slice-edit-range": (6, "E104"),
        "slice-edit-delete": (6, "E104"),
        "slice-edit-result": (6, "E104"),
        "slice-edit-negative": (6, "E105"),
        "slice-edit-overflow": (6, "E105"),
        "slice-edit-growth": (6, "E105"),
        "slice-edit-moved": (6, "E204"),
        "slice-edit-spread": (7, "E204"),
        "slice-edit-loan": (7, "E201"),
        "map-iter-alias": (6, "E201"),
        "map-iter-arity": (6, "E102"),
        "map-iter-loan": (7, "E201"),
        "map-iter-moved": (7, "E204"),
        "map-iter-predicate": (6, "E102"),
        "map-iter-shared": (6, "E203"),
        "map-iter-types": (7, "E102"),
        "slice-iter-back": (7, "E201"),
        "slice-iter-loan": (7, "E201"),
        "slice-iter-write": (7, "E202"),
        "slice-iter-zero": (6, "E105"),
        "seq-bound": (7, "E104"),
        "seq-callback": (6, "E102"),
        "seq-keys": (7, "E204"),
        "seq-moved": (8, "E204"),
        "seq-pair": (6, "E102"),
        "seq-self": (6, "E204"),
        "seq-text-loan": (7, "E201"),
        "seq-type": (7, "E102"),
        "part-arity": (6, "E102"),
        "part-collect": (6, "E102"),
        "part-escape": (6, "E205"),
        "part-moved": (7, "E204"),
        "part-predicate": (6, "E102"),
        "part-separator": (8, "E201"),
        "part-source": (7, "E201"),
        "part-type": (6, "E102"),
        "part-write": (7, "E202"),
        "cut-bound": (6, "E104"),
        "cut-last": (8, "E104"),
        "cut-loan": (7, "E201"),
        "cut-moved": (7, "E204"),
        "cut-overflow": (8, "E105"),
        "cut-prefix": (6, "E104"),
        "cut-replace": (6, "E104"),
        "cut-suffix": (8, "E104"),
        "cut-test": (5, "E102"),
        "builder-byte": (6, "E105"),
        "builder-grow": (6, "E105"),
        "builder-limit": (7, "E105"),
        "builder-loan": (7, "E201"),
        "builder-moved": (8, "E204"),
        "builder-private": (6, "E101"),
        "builder-size": (8, "E104"),
        "builder-utf8": (7, "E105"),
        "replacer-arity": (5, "E102"),
        "replacer-moved": (7, "E204"),
        "replacer-spread": (6, "E102"),
        "replacer-writer": (7, "E203"),
        "special-callback": (5, "E102"),
        "special-fake": (5, "E101"),
        "special-moved": (7, "E204"),
        "special-rune": (5, "E102"),
        "special-shadow": (5, "E101"),
        "special-table": (5, "E102"),
        "special-type": (6, "E102"),
        "or-duplicate": (6, "E204"),
        "or-empty": (5, "E102"),
        "or-explicit": (6, "E102"),
        "or-mixed": (5, "E102"),
        "or-moved": (7, "E204"),
        "or-slice": (6, "E102"),
        "or-spread": (6, "E102"),
        "pull-arity": (6, "E102"),
        "pull-callback": (7, "E102"),
        "pull-conflict": (7, "E201"),
        "pull-count": (7, "E102"),
        "pull-escape": (7, "E205"),
        "pull-move": (7, "E201"),
        "pull-moved": (7, "E204"),
        "pull-overlap": (7, "E201"),
        "pull-result": (6, "E205"),
        "pull-source": (6, "E102"),
        "pull-stop": (7, "E102"),
        "pull-task": (7, "E205"),
        "cursor-arity": (6, "E102"),
        "cursor-chunk": (6, "E105"),
        "cursor-delete": (7, "E201"),
        "cursor-field": (5, "E102"),
        "cursor-map": (7, "E201"),
        "cursor-pair": (5, "E102"),
        "cursor-sep": (8, "E201"),
        "cursor-text": (7, "E201"),
        "unwrap-arity": (5, "E102"),
        "unwrap-wrong": (5, "E102"),
        "unwrap-type": (5, "E102"),
        "unwrap-missing": (5, "E102"),
        "unwrap-package": (5, "E101"),
        "unwrap-member": (5, "E102"),
        "unwrap-arguments": (5, "E102"),
        "unwrap-value": (5, "E102"),
        "unwrap-defer": (5, "E205"),
        "append-number-base": (6, "E102"),
        "append-number-float": (6, "E102"),
        "append-number-loan": (7, "E201"),
        "append-number-moved": (7, "E204"),
        "append-number-uint": (7, "E102"),
        "append-number-view": (6, "E205"),
        "quote-loan": (7, "E201"),
        "quote-move": (7, "E204"),
        "quote-rune": (5, "E102"),
        "quote-target": (5, "E102"),
        "quote-unquote": (5, "E102"),
        "quote-utf": (7, "E204"),
        "quote-view": (6, "E205"),
        "fmt-out-address": (6, "E203"),
        "fmt-out-async": (5, "E205"),
        "fmt-out-dest": (6, "E205"),
        "fmt-out-loan": (7, "E201"),
        "fmt-out-move": (7, "E204"),
        "fmt-out-private": (6, "E101"),
        "fmt-out-spread": (7, "E204"),
        "fmt-out-type": (5, "E102"),
        "fmt-out-writer": (6, "E102"),
        "flag-num-float": (6, "E102"),
        "flag-num-loan": (7, "E201"),
        "flag-num-miss": (7, "E102"),
        "flag-num-move": (8, "E204"),
        "flag-num-read": (7, "E203"),
        "flag-num-signed": (7, "E102"),
        "flag-num-unsigned": (6, "E102"),
        "logger-arg": (10, "E102"),
        "logger-clone": (11, "E201"),
        "logger-defer": (10, "E206"),
        "logger-double": (10, "E201"),
        "logger-flags": (10, "E102"),
        "logger-move": (10, "E205"),
        "logger-overlap": (10, "E201"),
        "logger-prefix": (10, "E204"),
        "logger-readonly": (11, "E203"),
        "logger-spread": (12, "E204"),
        "logger-task": (10, "E205"),
        "deflog-flags": (5, "E102"),
        "deflog-hidden": (6, "E101"),
        "deflog-output": (5, "E102"),
        "deflog-prefix": (6, "E102"),
        "deflog-store": (7, "E204"),
        "deflog-write": (4, "E301"),
        "fs-argument": (6, "E102"),
        "fs-hidden": (5, "E101"),
        "fs-host": (5, "E102"),
        "fs-moved": (7, "E204"),
        "fs-type": (6, "E102"),
        "fs-word": (5, "E102"),
        "fs-zero": (10, "E105"),
        "localize-hidden": (5, "E101"),
        "localize-invalid": (6, "E102"),
        "localize-moved": (7, "E204"),
        "localize-rhs": (5, "E102"),
        "localize-word": (6, "E102"),
        "stream-write-close": (10, "E102"),
        "stream-write-foreign": (8, "E102"),
        "stream-write-low": (3, "E105"),
        "stream-write-mode": (9, "E102"),
        "stream-write-moved": (11, "E204"),
        "stream-write-range": (3, "E105"),
        "stream-write-shared": (3, "E102"),
        "nop-defer": (10, "E206"),
        "nop-method": (12, "E101"),
        "nop-missing": (8, "E102"),
        "nop-move": (10, "E205"),
        "nop-private": (9, "E101"),
        "nop-raw": (3, "E101"),
        "nop-read": (10, "E201"),
        "nop-share": (9, "E203"),
        "offset-empty": (5, "E205"),
        "offset-invalid": (8, "E102"),
        "offset-move": (9, "E205"),
        "offset-nested": (10, "E201"),
        "offset-return": (3, "E205"),
        "offset-shared": (3, "E205"),
        "offset-sink": (9, "E102"),
        "offset-source": (9, "E201"),
        "discard-address": (5, "E202"),
        "discard-assign": (5, "E202"),
        "discard-hidden": (5, "E101"),
        "discard-loan": (6, "E201"),
        "discard-method": (5, "E101"),
        "discard-move": (7, "E204"),
        "discard-reader": (5, "E102"),
        "discard-text": (6, "E102"),
        "split-fn-move": (7, "E204"),
        "split-fn-mut": (6, "E102"),
        "split-fn-private": (6, "E101"),
        "split-fn-state": (6, "E102"),
        "split-fn-text": (6, "E102"),
        "split-fn-token": (8, "E204"),
        "scanner-split-borrow": (10, "E201"),
        "scanner-split-custom": (7, "E102"),
        "scanner-split-int": (7, "E102"),
        "scanner-split-late": (8, "E205"),
        "scanner-split-loop": (8, "E205"),
        "scanner-split-private": (7, "E101"),
        "scanner-split-source": (8, "E201"),
        "scanner-split-wrong": (7, "E102"),
        "scanner-buffer-borrow": (8, "E205"),
        "scanner-buffer-branch": (9, "E205"),
        "scanner-buffer-double": (9, "E204"),
        "scanner-buffer-held": (9, "E201"),
        "scanner-buffer-input": (10, "E201"),
        "scanner-buffer-late": (9, "E205"),
        "scanner-buffer-moved": (9, "E204"),
        "scanner-buffer-text": (8, "E102"),
        "scanner-buffer-wrong": (8, "E102"),
        "bufw-borrow": (7, "E102"),
        "bufw-byte": (7, "E105"),
        "bufw-close": (9, "E206"),
        "bufw-defer": (7, "E206"),
        "bufw-late": (9, "E201"),
        "bufw-method": (7, "E102"),
        "bufw-move": (7, "E205"),
        "bufw-private": (7, "E101"),
        "bufw-shared": (8, "E203"),
        "bufw-size": (7, "E102"),
        "bufw-source": (7, "E201"),
        "bufw-string": (7, "E102"),
        "bufw-target": (7, "E201"),
        "bufw-zero": (7, "E205"),
        "stream-err-unknown": (5, "E101"),
        "stream-err-wrong": (5, "E101"),
        "stream-err-fs": (5, "E101"),
        "stream-err-call": (5, "E101"),
        "stream-err-write": (5, "E202"),
        "stream-err-assign": (5, "E202"),
        "stream-err-text": (5, "E102"),
        "stream-err-private": (5, "E101"),
        "bufr-alias": (8, "E201"),
        "bufr-borrow": (8, "E203"),
        "bufr-defer": (7, "E206"),
        "bufr-move": (7, "E205"),
        "bufr-nested": (8, "E201"),
        "bufr-private": (7, "E101"),
        "bufr-shared": (8, "E203"),
        "bufr-size": (7, "E102"),
        "bufr-source": (7, "E201"),
        "bufr-text": (7, "E102"),
        "bufr-zero": (7, "E205"),
        "bview-advance": (8, "E201"),
        "bview-alias": (8, "E201"),
        "bview-arity": (7, "E102"),
        "bview-byte": (7, "E105"),
        "bview-delim": (7, "E105"),
        "bview-line": (8, "E201"),
        "bview-move": (8, "E102"),
        "bview-mutate": (8, "E202"),
        "bview-repeat": (8, "E201"),
        "bview-shared": (8, "E203"),
        "bview-slice": (8, "E201"),
        "bview-type": (7, "E102"),
        "bowned-advance": (9, "E201"),
        "bowned-alias": (7, "E201"),
        "bowned-byte": (7, "E105"),
        "bowned-copy": (7, "E201"),
        "bowned-delim": (7, "E102"),
        "bowned-moved": (9, "E204"),
        "bowned-negative": (7, "E105"),
        "bowned-private": (7, "E101"),
        "bowned-read": (8, "E201"),
        "bowned-shared": (8, "E203"),
        "bowned-view": (8, "E201"),
        "bowned-writer": (8, "E102"),
        "env-access": (5, "E202"),
        "env-arity": (5, "E102"),
        "env-byte": (5, "E105"),
        "env-lookup": (5, "E102"),
        "env-missing": (6, "E102"),
        "env-moved": (7, "E204"),
        "env-negative": (5, "E105"),
        "env-private": (5, "E101"),
        "env-type": (5, "E102"),
        "env-view": (7, "E201"),
        "emb-assigned": (6, "E202"),
        "emb-bounds": (6, "E104"),
        "emb-empty": (3, "E002"),
        "emb-import": (3, "E101"),
        "emb-loan": (6, "E102"),
        "emb-local": (7, "E002"),
        "emb-missing": (3, "E101"),
        "emb-multi": (3, "E102"),
        "emb-private": (6, "E101"),
        "emb-root": (3, "E101"),
        "emb-traversal": (3, "E101"),
        "emb-type": (4, "E102"),
        "edir-arg": (5, "E102"),
        "edir-arity": (5, "E102"),
        "edir-borrow": (10, "E201"),
        "edir-field": (7, "E201"),
        "edir-kind": (5, "E102"),
        "edir-moved": (6, "E204"),
        "edir-opaque": (5, "E101"),
        "edir-return": (11, "E204"),
        "edir-shared": (10, "E203"),
        "edir-size": (5, "E102"),
        "eopen-alias": (6, "E201"),
        "eopen-arity": (5, "E102"),
        "eopen-buffer": (7, "E201"),
        "eopen-bytes": (8, "E102"),
        "eopen-dir": (8, "E102"),
        "eopen-file": (8, "E102"),
        "eopen-move": (6, "E204"),
        "eopen-name": (5, "E102"),
        "eopen-private": (5, "E101"),
        "eopen-read-at": (6, "E102"),
        "eopen-read": (6, "E203"),
        "eopen-shared": (6, "E203"),
        "glob-alias": (10, "E201"),
        "glob-amount": (8, "E102"),
        "glob-arity": (8, "E102"),
        "glob-handle": (8, "E102"),
        "glob-item": (9, "E102"),
        "glob-kind": (9, "E102"),
        "glob-moved": (9, "E204"),
        "glob-pattern": (10, "E204"),
        "glob-private": (9, "E101"),
        "glob-result": (10, "E204"),
        "fstat-arity": (8, "E102"),
        "fstat-borrow": (10, "E201"),
        "fstat-count": (8, "E102"),
        "fstat-file": (8, "E102"),
        "fstat-info": (10, "E204"),
        "fstat-link": (8, "E102"),
        "fstat-moved": (9, "E204"),
        "fstat-pattern": (10, "E204"),
        "fstat-private": (8, "E101"),
        "fstat-target": (10, "E204"),
        "fstat-type": (9, "E102"),
        "fstat-unique": (9, "E201"),
        "walk-alias": (11, "E201"),
        "walk-arity": (9, "E102"),
        "walk-cleanup": (9, "E206"),
        "walk-entry": (9, "E102"),
        "walk-escape": (8, "E205"),
        "walk-foreign": (7, "E301"),
        "walk-loan": (10, "E201"),
        "walk-moved": (10, "E204"),
        "walk-path": (9, "E102"),
        "walk-provider": (9, "E102"),
        "walk-receiver": (12, "E201"),
        "walk-result": (9, "E102"),
        "walk-retain": (7, "E205"),
        "walk-sentinel": (7, "E202"),
        "walk-task": (9, "E207"),
        "expand-arity": (5, "E102"),
        "expand-borrow": (7, "E201"),
        "expand-escape": (4, "E205"),
        "expand-foreign": (4, "E301"),
        "expand-input": (3, "E102"),
        "expand-mode": (4, "E102"),
        "expand-move": (7, "E204"),
        "expand-mut": (4, "E102"),
        "expand-receiver": (8, "E201"),
        "expand-result-move": (7, "E204"),
        "expand-result": (4, "E102"),
        "expand-task": (5, "E207"),
        "expand-view": (4, "E102"),
        "xml-alias": (10, "E201"),
        "xml-arity": (9, "E102"),
        "xml-exclusive": (10, "E201"),
        "xml-moved": (10, "E204"),
        "xml-private": (9, "E101"),
        "xml-receiver": (9, "E102"),
        "xml-retained": (11, "E201"),
        "xml-source": (9, "E102"),
        "xml-type": (9, "E102"),
        "xml-void": (9, "E102"),
        "xml-write": (9, "E203"),
        "xtok-alias": (9, "E201"),
        "xtok-copy": (8, "E102"),
        "xtok-field": (8, "E205"),
        "xtok-move": (9, "E204"),
        "xtok-parent": (9, "E201"),
        "xtok-private": (8, "E101"),
        "xtok-target": (9, "E201"),
        "xtok-type": (9, "E102"),
        "rslice-cleanup": (9, "E102"),
        "rslice-dangling": (11, "E201"),
        "rslice-decl": (6, "E101"),
        "rslice-file": (7, "E102"),
        "rslice-layout": (8, "E301"),
        "rslice-scalar": (7, "E102"),
        "rslice-self": (6, "E101"),
        "jvalid-args": (4, "E102"),
        "jvalid-borrow": (6, "E201"),
        "jvalid-moved": (6, "E204"),
        "jvalid-private": (5, "E101"),
        "jvalid-result": (6, "E102"),
        "jvalid-string": (4, "E102"),
        "jvalid-type": (5, "E102"),
        "jvalid-write": (5, "E102"),
        "jfmt-alias": (9, "E201"),
        "jfmt-arity": (8, "E102"),
        "jfmt-borrow": (10, "E201"),
        "jfmt-indent": (8, "E102"),
        "jfmt-input": (9, "E201"),
        "jfmt-moved": (10, "E204"),
        "jfmt-prefix": (9, "E102"),
        "jfmt-private": (8, "E101"),
        "jfmt-resource": (8, "E102"),
        "jfmt-shared": (9, "E203"),
        "jfmt-slice": (8, "E102"),
        "jfmt-type": (9, "E102"),
        "csvw-alias": (12, "E201"),
        "csvw-arg": (7, "E205"),
        "csvw-borrow": (11, "E201"),
        "csvw-close": (12, "E206"),
        "csvw-comma": (10, "E102"),
        "csvw-crlf": (10, "E102"),
        "csvw-defer": (10, "E206"),
        "csvw-error": (10, "E102"),
        "csvw-field": (10, "E101"),
        "csvw-late": (11, "E201"),
        "csvw-move": (10, "E205"),
        "csvw-private": (10, "E101"),
        "csvw-return": (7, "E205"),
        "csvw-shared": (11, "E202"),
        "csvw-source": (9, "E203"),
        "csvw-target": (10, "E201"),
        "csvw-type": (11, "E102"),
        "csvw-write": (11, "E203"),
        "csvw-origin": (11, "E201"),
        "csvw-use": (11, "E201"),
        "csvw-defer-ref": (11, "E201"),
        "csvw-interface": (10, "E102"),
        "csvw-shadow": (11, "E201"),
        "csvw-zero": (8, "E205"),
        "csvr-alias": (9, "E201"),
        "csvr-columns": (9, "E102"),
        "csvr-drop": (11, "E201"),
        "csvr-escape": (6, "E205"),
        "csvr-huge": (10, "E104"),
        "csvr-lazy": (9, "E102"),
        "csvr-moved": (9, "E205"),
        "csvr-offset": (9, "E102"),
        "csvr-origin": (10, "E201"),
        "csvr-position": (9, "E104"),
        "csvr-private": (9, "E101"),
        "csvr-read": (9, "E102"),
        "csvr-reborrow": (10, "E201"),
        "csvr-sentinel": (7, "E202"),
        "csvr-shared": (10, "E203"),
        "csvr-source": (8, "E203"),
        "csvr-target": (9, "E201"),
        "csvr-trim": (9, "E102"),
        "csvr-type": (8, "E102"),
        "csvr-unknown": (9, "E101"),
        "csvr-value": (6, "E205"),
        "csvr-zero": (7, "E205"),
        "csvb-arity": (11, "E102"),
        "csvb-assignment": (10, "E102"),
        "csvb-batch": (11, "E201"),
        "csvb-borrow": (11, "E201"),
        "csvb-clone": (10, "E201"),
        "csvb-deeper": (8, "E002"),
        "csvb-err": (11, "E102"),
        "csvb-field": (11, "E204"),
        "csvb-hole": (10, "E205"),
        "csvb-mode": (11, "E102"),
        "csvb-move": (11, "E204"),
        "csvb-owned": (12, "E203"),
        "csvb-private": (11, "E101"),
        "csvb-reader": (12, "E203"),
        "csvb-readonly": (11, "E203"),
        "csvb-reuse": (11, "E201"),
        "csvb-sink": (11, "E201"),
        "csvb-type": (10, "E102"),
        "csvb-write-loan": (12, "E201"),
        "csvb-write": (12, "E102"),
        "re-arity": (7, "E102"),
        "re-borrow": (9, "E201"),
        "re-bytes": (8, "E102"),
        "re-context": (7, "E102"),
        "re-duplicate": (9, "E204"),
        "re-exclusive": (8, "E102"),
        "re-field": (9, "E201"),
        "re-flags": (7, "E202"),
        "re-hidden": (7, "E101"),
        "re-literal": (8, "E102"),
        "re-loan": (9, "E201"),
        "re-match": (8, "E102"),
        "re-mode": (7, "E102"),
        "re-move": (9, "E204"),
        "re-moved": (9, "E204"),
        "re-rune": (8, "E102"),
        "re-special": (7, "E101"),
        "re-unknown": (8, "E101"),
        "rem-access": (5, "E101"),
        "rem-arg": (5, "E102"),
        "rem-arity": (4, "E102"),
        "rem-assign": (6, "E102"),
        "rem-badret": (4, "E102"),
        "rem-borrow": (6, "E201"),
        "rem-buffer": (6, "E201"),
        "rem-count": (5, "E102"),
        "rem-field": (5, "E101"),
        "rem-hidden": (4, "E101"),
        "rem-input": (5, "E102"),
        "rem-method": (5, "E102"),
        "rem-mode": (5, "E102"),
        "rem-moved": (6, "E204"),
        "rem-owner": (6, "E204"),
        "rem-private": (4, "E101"),
        "rem-readonly": (6, "E201"),
        "rem-source": (7, "E204"),
        "rem-state": (5, "E101"),
        "rem-string": (4, "E102"),
        "refind-arity": (5, "E102"),
        "refind-borrow": (6, "E201"),
        "refind-count": (6, "E102"),
        "refind-data": (6, "E102"),
        "refind-duplicate": (6, "E205"),
        "refind-index": (7, "E204"),
        "refind-input": (7, "E201"),
        "refind-internals": (5, "E101"),
        "refind-limit": (5, "E102"),
        "refind-longest": (5, "E102"),
        "refind-method": (5, "E101"),
        "refind-mode": (6, "E102"),
        "refind-moved": (6, "E204"),
        "refind-private": (5, "E101"),
        "refind-readonly": (6, "E203"),
        "refind-results": (7, "E201"),
        "refind-shared": (6, "E201"),
        "refind-state": (5, "E101"),
        "recap-arity": (6, "E102"),
        "recap-assign": (8, "E102"),
        "recap-borrow": (7, "E201"),
        "recap-clone": (8, "E201"),
        "recap-count": (6, "E102"),
        "recap-deeper": (6, "E002"),
        "recap-duplicate": (8, "E204"),
        "recap-exclusive": (6, "E102"),
        "recap-hole": (7, "E205"),
        "recap-input": (6, "E102"),
        "recap-int": (6, "E002"),
        "recap-method": (6, "E102"),
        "recap-moved": (7, "E204"),
        "recap-owner": (7, "E204"),
        "recap-private": (6, "E101"),
        "recap-readonly": (8, "E203"),
        "recap-row": (9, "E204"),
        "recap-take": (8, "E201"),
        "recap-type": (7, "E102"),
        "recap-wrong": (7, "E102"),
        "rerep-arity": (6, "E102"),
        "rerep-borrow": (7, "E201"),
        "rerep-call": (6, "E102"),
        "rerep-dst": (7, "E204"),
        "rerep-escape": (5, "E205"),
        "rerep-exclusive": (6, "E102"),
        "rerep-expand": (7, "E204"),
        "rerep-foreign": (4, "E301"),
        "rerep-function": (6, "E102"),
        "rerep-hidden": (6, "E101"),
        "rerep-invalid": (7, "E203"),
        "rerep-limit": (6, "E102"),
        "rerep-literal": (6, "E102"),
        "rerep-mapper": (7, "E201"),
        "rerep-moved": (7, "E204"),
        "rerep-mutable": (6, "E102"),
        "rerep-receiver": (7, "E201"),
        "rerep-repl": (6, "E102"),
        "rerep-ret": (4, "E002"),
        "rerep-share": (6, "E102"),
        "rerep-store": (5, "E205"),
        "rerep-view": (6, "E102"),
        "rerep-write": (5, "E202"),
        "rerep-wrong": (7, "E102"),
        "tesc-arity": (6, "E102"),
        "tesc-borrow": (7, "E201"),
        "tesc-bytes": (6, "E102"),
        "tesc-dest": (6, "E203"),
        "tesc-ht-args": (6, "E102"),
        "tesc-html": (6, "E102"),
        "tesc-immutable": (6, "E102"),
        "tesc-input": (6, "E102"),
        "tesc-js-args": (6, "E102"),
        "tesc-mixed": (7, "E204"),
        "tesc-moved": (7, "E204"),
        "tesc-overlap": (6, "E201"),
        "tesc-private-html": (6, "E101"),
        "tesc-private": (6, "E101"),
        "tesc-source": (7, "E201"),
        "tesc-spread": (8, "E204"),
        "tesc-url-args": (6, "E102"),
        "tesc-void": (6, "E102"),
        "tesc-writer": (6, "E102"),
        "jtext-alias": (6, "E204"),
        "jtext-arity": (6, "E102"),
        "jtext-bytes": (6, "E102"),
        "jtext-dst": (7, "E201"),
        "jtext-escape": (8, "E201"),
        "jtext-extra": (6, "E102"),
        "jtext-input": (7, "E204"),
        "jtext-int": (6, "E102"),
        "jtext-moved": (7, "E204"),
        "jtext-private": (6, "E101"),
        "jtext-results": (6, "E102"),
        "jtext-retained": (7, "E204"),
        "jtext-reverse": (6, "E204"),
        "jtext-share": (6, "E205"),
        "jtext-source": (7, "E201"),
        "jtext-text": (6, "E102"),
        "jtext-unit": (6, "E101"),
        "jtext-view": (6, "E204"),
        "jvalue-alias": (6, "E204"),
        "jvalue-assign": (6, "E102"),
        "jvalue-clone": (8, "E204"),
        "jvalue-compact": (7, "E201"),
        "jvalue-dst": (7, "E204"),
        "jvalue-format": (6, "E102"),
        "jvalue-held": (7, "E201"),
        "jvalue-helper": (6, "E101"),
        "jvalue-indent": (6, "E102"),
        "jvalue-key": (6, "E102"),
        "jvalue-mut": (7, "E201"),
        "jvalue-private": (6, "E101"),
        "jvalue-read": (7, "E201"),
        "jvalue-return": (7, "E204"),
        "jvalue-source": (7, "E201"),
        "jvalue-text": (6, "E102"),
        "jvalue-type": (6, "E102"),
        "jvalue-uses": (6, "E102"),
        "jcanon-arity": (6, "E102"),
        "jcanon-bits": (6, "E105"),
        "jcanon-borrow": (7, "E201"),
        "jcanon-canon": (6, "E102"),
        "jcanon-move": (7, "E204"),
        "jcanon-negative": (6, "E105"),
        "jcanon-order": (6, "E101"),
        "jcanon-owned": (7, "E204"),
        "jcanon-private": (6, "E101"),
        "jcanon-read": (7, "E201"),
        "jcanon-sum": (7, "E105"),
        "jcanon-type": (6, "E102"),
        "jcanon-zero": (6, "E105"),
        "tabw-access": (10, "E203"),
        "tabw-alias": (7, "E201"),
        "tabw-arity": (6, "E102"),
        "tabw-badarg": (7, "E102"),
        "tabw-declare": (6, "E205"),
        "tabw-defer": (8, "E201"),
        "tabw-double": (7, "E201"),
        "tabw-escape": (7, "E205"),
        "tabw-exclusive": (6, "E102"),
        "tabw-field": (7, "E102"),
        "tabw-flags": (6, "E105"),
        "tabw-flush": (7, "E102"),
        "tabw-hidden": (6, "E101"),
        "tabw-limit": (6, "E105"),
        "tabw-move": (7, "E205"),
        "tabw-negative": (6, "E105"),
        "tabw-padbyte": (6, "E105"),
        "tabw-padding": (6, "E105"),
        "tabw-share": (8, "E201"),
        "tabw-source": (7, "E201"),
        "tabw-store": (7, "E205"),
        "tabw-tab": (6, "E105"),
        "tabw-writer": (6, "E102"),
        "tscan-alias": (8, "E201"),
        "tscan-argument": (7, "E102"),
        "tscan-arity": (7, "E102"),
        "tscan-borrow": (8, "E201"),
        "tscan-bytes": (9, "E204"),
        "tscan-callback": (7, "E102"),
        "tscan-field": (8, "E201"),
        "tscan-helper": (7, "E101"),
        "tscan-loan": (8, "E201"),
        "tscan-mode": (7, "E102"),
        "tscan-move": (8, "E204"),
        "tscan-mutate": (8, "E202"),
        "tscan-nonreader": (8, "E102"),
        "tscan-overwrite": (7, "E101"),
        "tscan-pos": (7, "E205"),
        "tscan-private": (7, "E101"),
        "tscan-ptr": (7, "E203"),
        "tscan-reader": (7, "E102"),
        "tscan-receiver": (8, "E203"),
        "tscan-text": (9, "E204"),
        "tparse-alias": (7, "E201"),
        "tparse-args": (6, "E102"),
        "tparse-child": (6, "E205"),
        "tparse-context": (6, "E102"),
        "tparse-copied": (8, "E204"),
        "tparse-delims": (7, "E102"),
        "tparse-hidden": (6, "E101"),
        "tparse-mode": (6, "E102"),
        "tparse-move": (7, "E204"),
        "tparse-mutable": (7, "E201"),
        "tparse-nodes": (8, "E201"),
        "tparse-overwrite": (6, "E101"),
        "tparse-private": (6, "E101"),
        "tparse-readonly": (7, "E203"),
        "tparse-shared": (7, "E201"),
        "tparse-type": (6, "E102"),
        "tparse-value": (6, "E101"),
        "tparse-wrong": (7, "E102"),
        "jv2-alias": (8, "E102"),
        "jv2-argument": (8, "E203"),
        "jv2-arity": (8, "E102"),
        "jv2-badtype": (9, "E102"),
        "jv2-bytes": (10, "E204"),
        "jv2-channel": (9, "E102"),
        "jv2-fields": (9, "E201"),
        "jv2-helper": (8, "E101"),
        "jv2-indent": (8, "E101"),
        "jv2-lease": (9, "E201"),
        "jv2-move": (9, "E204"),
        "jv2-mutable": (9, "E201"),
        "jv2-old": (8, "E101"),
        "jv2-option": (8, "E102"),
        "jv2-owner": (8, "E201"),
        "jv2-private": (8, "E101"),
        "jv2-read": (8, "E102"),
        "jv2-reader": (8, "E102"),
        "jv2-readinput": (8, "E102"),
        "jv2-shared": (9, "E201"),
        "jv2-storage": (8, "E102"),
        "jv2-string": (8, "E102"),
        "jv2-tmp": (8, "E102"),
        "jv2-writeinput": (8, "E102"),
        "jv2-writer": (8, "E102"),
        "gob-address": (13, "E203"),
        "gob-alias": (12, "E201"),
        "gob-args": (12, "E102"),
        "gob-arity": (12, "E102"),
        "gob-bypass": (15, "E102"),
        "gob-bytes": (14, "E201"),
        "gob-channel": (11, "E205"),
        "gob-dest": (12, "E203"),
        "gob-endpoint": (12, "E201"),
        "gob-forged": (12, "E101"),
        "gob-immutable": (12, "E102"),
        "gob-live": (13, "E201"),
        "gob-map": (13, "E102"),
        "gob-method": (12, "E101"),
        "gob-move": (12, "E205"),
        "gob-owner": (12, "E201"),
        "gob-parameter": (14, "E205"),
        "gob-private": (11, "E101"),
        "gob-reader": (11, "E102"),
        "gob-readonly": (17, "E203"),
        "gob-reborrow": (12, "E201"),
        "gob-replace": (14, "E102"),
        "gob-return": (14, "E205"),
        "gob-shared": (11, "E102"),
        "gob-slice": (13, "E102"),
        "gob-stream": (12, "E102"),
        "gob-struct": (13, "E102"),
        "gob-task": (12, "E207"),
        "gob-temp": (12, "E102"),
        "gob-unbound": (11, "E102"),
        "gob-value": (11, "E205"),
        "gob-writer": (11, "E102"),
        "lzw-alias": (12, "E201"),
        "lzw-args": (14, "E205"),
        "lzw-arity": (11, "E102"),
        "lzw-call": (12, "E206"),
        "lzw-ch": (11, "E205"),
        "lzw-close": (12, "E102"),
        "lzw-deferred": (13, "E201"),
        "lzw-forged": (11, "E101"),
        "lzw-kind": (11, "E102"),
        "lzw-move": (12, "E205"),
        "lzw-mut": (13, "E201"),
        "lzw-not-reader": (12, "E101"),
        "lzw-not-writer": (12, "E101"),
        "lzw-order": (11, "E102"),
        "lzw-private": (11, "E101"),
        "lzw-readonly": (13, "E201"),
        "lzw-reborrow": (12, "E201"),
        "lzw-return": (14, "E205"),
        "lzw-shared-stream": (13, "E203"),
        "lzw-shared": (11, "E102"),
        "lzw-sink": (12, "E201"),
        "lzw-source": (12, "E201"),
        "lzw-stale": (13, "E201"),
        "lzw-task": (12, "E207"),
        "lzw-transfer": (12, "E205"),
        "lzw-value": (11, "E205"),
        "lzw-width": (11, "E102"),
        "lzw-wrong": (12, "E203"),
        "flate-alias": (13, "E203"),
        "flate-argument": (11, "E102"),
        "flate-arity": (11, "E102"),
        "flate-call": (12, "E206"),
        "flate-conflict": (13, "E201"),
        "flate-deferred": (13, "E201"),
        "flate-dict-alias": (12, "E201"),
        "flate-dict-loan": (12, "E201"),
        "flate-dict-source": (12, "E201"),
        "flate-endpoint": (12, "E201"),
        "flate-method": (12, "E102"),
        "flate-move": (12, "E205"),
        "flate-preset": (11, "E102"),
        "flate-private": (11, "E101"),
        "flate-readonly": (11, "E102"),
        "flate-reborrow": (12, "E201"),
        "flate-status": (11, "E101"),
        "flate-task": (12, "E207"),
        "flate-write": (12, "E101"),
        "flate-wrong": (12, "E203"),
        "deflate-alias": (13, "E203"),
        "deflate-argument": (11, "E102"),
        "deflate-arity": (11, "E102"),
        "deflate-call": (12, "E206"),
        "deflate-conflict": (13, "E201"),
        "deflate-deferred": (13, "E201"),
        "deflate-dict-alias": (12, "E201"),
        "deflate-dict-loan": (12, "E201"),
        "deflate-dict-sink": (12, "E201"),
        "deflate-endpoint": (12, "E201"),
        "deflate-flush": (13, "E201"),
        "deflate-level": (11, "E102"),
        "deflate-method": (12, "E102"),
        "deflate-move": (12, "E205"),
        "deflate-preset": (11, "E102"),
        "deflate-private": (11, "E101"),
        "deflate-read": (12, "E101"),
        "deflate-readonly": (11, "E102"),
        "deflate-reborrow": (12, "E201"),
        "deflate-status": (11, "E102"),
        "deflate-task": (12, "E207"),
        "deflate-wrong": (12, "E102"),
        "zlib-access": (11, "E101"),
        "zlib-default": (12, "E201"),
        "zlib-digest": (11, "E101"),
        "zlib-header": (11, "E101"),
        "zlib-read-alias": (13, "E203"),
        "zlib-read-deferred": (13, "E201"),
        "zlib-read-dict-alias": (12, "E201"),
        "zlib-read-dict-loan": (12, "E201"),
        "zlib-read-dict-source": (12, "E201"),
        "zlib-read-endpoint": (12, "E201"),
        "zlib-read-move": (12, "E205"),
        "zlib-read-preset": (11, "E102"),
        "zlib-read-private": (11, "E101"),
        "zlib-read-reborrow": (12, "E201"),
        "zlib-read-status": (11, "E102"),
        "zlib-read-task": (12, "E207"),
        "zlib-read-write": (12, "E101"),
        "zlib-read-wrong": (12, "E203"),
        "zlib-write-arity": (11, "E102"),
        "zlib-write-deferred": (13, "E201"),
        "zlib-write-dict-alias": (12, "E201"),
        "zlib-write-dict-loan": (12, "E201"),
        "zlib-write-dict-sink": (12, "E201"),
        "zlib-write-endpoint": (12, "E201"),
        "zlib-write-flush": (13, "E201"),
        "zlib-write-level": (11, "E102"),
        "zlib-write-move": (12, "E205"),
        "zlib-write-parameter": (11, "E102"),
        "zlib-write-private": (11, "E101"),
        "zlib-write-read": (12, "E101"),
        "zlib-write-status": (11, "E102"),
        "zlib-write-task": (12, "E207"),
        "gzip-access": (11, "E101"),
        "gzip-arity": (11, "E102"),
        "gzip-default": (12, "E201"),
        "gzip-deferred": (12, "E206"),
        "gzip-multi-count": (12, "E102"),
        "gzip-multi-readonly": (13, "E203"),
        "gzip-multi-sink": (12, "E201"),
        "gzip-multi-type": (12, "E102"),
        "gzip-multi-writer": (12, "E101"),
        "gzip-private": (11, "E101"),
        "gzip-read-alias": (13, "E203"),
        "gzip-read-deferred": (13, "E201"),
        "gzip-read-endpoint": (12, "E201"),
        "gzip-read-move": (12, "E205"),
        "gzip-read-private": (11, "E101"),
        "gzip-read-reborrow": (12, "E201"),
        "gzip-read-status": (11, "E102"),
        "gzip-read-task": (12, "E207"),
        "gzip-read-write": (12, "E101"),
        "gzip-read-wrong": (12, "E203"),
        "gzip-sink-change": (12, "E201"),
        "gzip-unbound-writer": (11, "E205"),
        "gzip-unbound": (11, "E205"),
        "gzip-write-deferred": (13, "E201"),
        "gzip-write-endpoint": (12, "E201"),
        "gzip-write-flush": (13, "E201"),
        "gzip-write-level": (11, "E102"),
        "gzip-write-move": (12, "E205"),
        "gzip-write-parameter": (11, "E102"),
        "gzip-write-private": (11, "E101"),
        "gzip-write-read": (12, "E101"),
        "gzip-write-status": (11, "E102"),
        "gzip-write-task": (12, "E207"),
        "bz2-alias": (13, "E203"),
        "bz2-argument": (11, "E102"),
        "bz2-arity": (11, "E102"),
        "bz2-assign": (12, "E102"),
        "bz2-bad-method": (12, "E102"),
        "bz2-call": (12, "E206"),
        "bz2-close": (12, "E101"),
        "bz2-conflict": (13, "E201"),
        "bz2-constructor": (11, "E101"),
        "bz2-endpoint": (12, "E201"),
        "bz2-move": (12, "E205"),
        "bz2-private": (11, "E101"),
        "bz2-readonly": (11, "E102"),
        "bz2-reborrow": (12, "E201"),
        "bz2-receiver": (12, "E102"),
        "bz2-status-code": (12, "E102"),
        "bz2-status": (11, "E101"),
        "bz2-task": (12, "E207"),
        "bz2-unbound": (11, "E101"),
        "bz2-view": (12, "E201"),
        "bz2-write": (12, "E101"),
        "bz2-wrong": (12, "E203"),
        "tar-alias": (13, "E203"),
        "tar-argument": (11, "E102"),
        "tar-arity": (11, "E102"),
        "tar-call": (12, "E206"),
        "tar-close": (12, "E101"),
        "tar-conflict": (13, "E201"),
        "tar-endpoint": (12, "E201"),
        "tar-header-field": (11, "E101"),
        "tar-header-type": (11, "E102"),
        "tar-header-view": (14, "E201"),
        "tar-late": (12, "E206"),
        "tar-move": (12, "E205"),
        "tar-numeric-time": (11, "E102"),
        "tar-overlap": (12, "E201"),
        "tar-private": (11, "E101"),
        "tar-reader-alias": (13, "E203"),
        "tar-reader-next": (12, "E102"),
        "tar-readonly": (11, "E102"),
        "tar-reborrow": (12, "E201"),
        "tar-receiver": (12, "E102"),
        "tar-task": (12, "E207"),
        "tar-unbound-writer": (11, "E205"),
        "tar-unbound": (11, "E205"),
        "tar-view": (12, "E201"),
        "tar-write": (12, "E101"),
        "tar-writer-alias": (13, "E203"),
        "tar-writer-argument": (11, "E102"),
        "tar-writer-deferred": (13, "E201"),
        "tar-writer-header": (12, "E102"),
        "tar-writer-move": (12, "E205"),
        "tar-writer-private": (11, "E101"),
        "tar-writer-read": (12, "E101"),
        "tar-writer-task": (12, "E207"),
        "tar-writer-view": (12, "E201"),
        "tar-wrong": (12, "E203"),
        "zip-arity": (12, "E102"),
        "zip-source": (12, "E102"),
        "zip-size": (12, "E102"),
        "zip-bad-constructor": (12, "E102"),
        "zip-hidden": (12, "E101"),
        "zip-raw-state": (12, "E101"),
        "zip-raw-inflate": (12, "E101"),
        "zip-fields": (15, "E101"),
        "zip-data": (15, "E101"),
        "zip-valid": (15, "E101"),
        "zip-position": (16, "E101"),
        "zip-write": (16, "E101"),
        "zip-mut": (16, "E203"),
        "zip-readonly": (17, "E203"),
        "zip-conflict": (17, "E201"),
        "zip-output-view": (17, "E201"),
        "zip-move": (17, "E204"),
        "zip-reader-move": (16, "E204"),
        "zip-archive-borrow": (15, "E201"),
        "zip-lookup": (15, "E102"),
        "zip-task": (17, "E207"),
        "zip-bad-header": (12, "E102"),
        "zip-offset": (15, "E102"),
        "zip-read-arg": (16, "E102"),
        "zip-method": (16, "E101"),
        "zipw-alias": (10, "E201"),
        "zipw-reuse": (11, "E201"),
        "zipw-close": (11, "E201"),
        "zipw-flush": (11, "E201"),
        "zipw-conflict": (11, "E201"),
        "zipw-defer": (10, "E201"),
        "zipw-defer-entry": (11, "E206"),
        "zipw-copy": (9, "E205"),
        "zipw-copy-entry": (11, "E205"),
        "zipw-entry-arity": (9, "E102"),
        "zipw-entry-close": (10, "E101"),
        "zipw-entry-payload": (10, "E102"),
        "zipw-header-move": (11, "E204"),
        "zipw-private": (8, "E101"),
        "zipw-raw-flate": (10, "E101"),
        "zipw-hidden": (8, "E101"),
        "zipw-wrong-name": (10, "E102"),
        "zipw-bad-offset": (9, "E102"),
        "zipw-bad-comment": (10, "E102"),
        "zipw-bad-header": (9, "E102"),
        "zipw-bad-writer": (9, "E102"),
        "zipw-worker": (9, "E207"),
        "zipw-entry-worker": (11, "E207"),
        "zipw-entry-escape": (9, "E205"),
        "zipw-entry-underlying": (11, "E201"),
        "zipw-entry-conflict": (12, "E201"),
        "zipw-zero": (8, "E205"),
        "zipw-return": (6, "E205"),
        "zipw-write": (10, "E101"),
        "zipw-readonly": (8, "E203"),
        "color-copy": (11, "E204"),
        "color-conflict": (12, "E201"),
        "color-readonly": (12, "E203"),
        "color-payload": (10, "E102"),
        "color-red": (9, "E102"),
        "color-alpha": (9, "E102"),
        "color-alpha16": (9, "E102"),
        "color-method": (10, "E101"),
        "color-models": (10, "E102"),
        "color-signature": (13, "E102"),
        "color-receiver": (13, "E102"),
        "color-access": (10, "E101"),
        "color-private": (9, "E101"),
        "color-arity": (9, "E102"),
        "color-ycbcr": (9, "E102"),
        "color-size": (9, "E102"),
        "color-escape": (8, "E205"),
        "color-worker": (11, "E207"),
        "color-typed": (10, "E102"),
        "color-palette": (9, "E102"),
        "image-moved": (12, "E204"),
        "image-frozen": (13, "E203"),
        "image-alias": (13, "E201"),
        "image-exclusive": (12, "E201"),
        "image-partial": (11, "E205"),
        "image-worker": (12, "E207"),
        "image-wrong-value": (12, "E102"),
        "image-arg": (10, "E102"),
        "image-point-type": (10, "E102"),
        "image-nested-type": (10, "E102"),
        "image-nested-key": (10, "E101"),
        "image-nested-duplicate": (10, "E101"),
        "image-private": (10, "E101"),
        "image-at": (11, "E102"),
        "image-interface": (13, "E102"),
        "image-set": (11, "E102"),
        "image-invalid-coordinate": (11, "E102"),
        "image-wrong-storage": (10, "E102"),
        "image-bad-color": (12, "E102"),
        "image-wrong-receiver": (11, "E101"),
        "image-field-loan": (11, "E201"),
        "image-field-private": (10, "E101"),
        "image-promote": (13, "E101"),
        "image-recursion": (8, "E102"),
        "image-nested-loan": (6, "E201"),
        "image-nested-mutate": (6, "E202"),
        "image-nested-escape": (6, "E207"),
        "draw-moved": (15, "E204"),
        "draw-frozen": (15, "E203"),
        "draw-pixels": (15, "E201"),
        "draw-table": (15, "E201"),
        "draw-index": (14, "E102"),
        "draw-index-dst": (14, "E102"),
        "draw-overlap": (14, "E201"),
        "draw-mask": (15, "E201"),
        "draw-alias": (16, "E201"),
        "draw-src": (15, "E102"),
        "draw-mode": (15, "E203"),
        "draw-op": (15, "E102"),
        "draw-dst": (15, "E102"),
        "draw-worker": (15, "E207"),
        "draw-within": (15, "E201"),
        "draw-position": (15, "E102"),
        "draw-signature": (15, "E102"),
        "draw-uniform": (13, "E102"),
        "draw-opaque": (14, "E101"),
        "draw-private": (15, "E101"),
        "draw-hidden": (10, "E101"),
        "draw-qualifier": (10, "E101"),
        "draw-interface": (10, "E205"),
        "draw-child-move": (16, "E204"),
        "draw-color-field": (15, "E201"),
        "ycbcr-luma": (16, "E201"),
        "ycbcr-chroma": (16, "E201"),
        "ycbcr-alpha": (16, "E201"),
        "ycbcr-base": (16, "E201"),
        "ycbcr-moving": (16, "E201"),
        "ycbcr-moved": (16, "E204"),
        "ycbcr-frozen": (16, "E203"),
        "ycbcr-worker": (16, "E207"),
        "ycbcr-ratio": (15, "E102"),
        "ycbcr-kind": (16, "E102"),
        "ycbcr-pixel": (17, "E102"),
        "ycbcr-position": (15, "E102"),
        "ycbcr-bounds": (15, "E102"),
        "ycbcr-private": (15, "E101"),
        "ycbcr-draw": (15, "E102"),
        "ycbcr-leaf": (15, "E101"),
        "ycbcr-clip": (15, "E102"),
        "png-mode": (12, "E203"),
        "png-frozen": (13, "E203"),
        "png-alias": (13, "E201"),
        "png-input": (12, "E102"),
        "png-call": (12, "E102"),
        "png-return": (12, "E102"),
        "png-opaque": (12, "E101"),
        "png-private": (12, "E101"),
        "png-kind": (13, "E102"),
        "png-moved": (14, "E204"),
        "png-palette": (14, "E201"),
        "png-loan": (14, "E201"),
        "png-reader": (13, "E201"),
        "png-worker": (13, "E207"),
        "pngdecode-shared": (12, "E203"),
        "pngdecode-view": (13, "E201"),
        "pngdecode-wire": (12, "E102"),
        "pngdecode-arg": (12, "E102"),
        "pngdecode-calls": (12, "E102"),
        "pngdecode-hidden": (12, "E101"),
        "pngdecode-state": (12, "E101"),
        "pngdecode-pixel": (14, "E201"),
        "pngdecode-moved": (14, "E204"),
        "pngdecode-move": (14, "E201"),
        "pngdecode-target": (14, "E102"),
        "pngdecode-worker": (13, "E207"),
        "pngdecode-borrow": (14, "E203"),
        "pngencode-mode": (13, "E203"),
        "pngencode-dst": (14, "E102"),
        "pngencode-view": (14, "E201"),
        "pngencode-source": (13, "E102"),
        "pngencode-moved": (14, "E204"),
        "pngencode-palette": (13, "E102"),
        "pngencode-raw": (14, "E102"),
        "pngencode-alias": (14, "E201"),
        "pngencode-level": (13, "E102"),
        "pngencode-calls": (13, "E102"),
        "pngencode-hidden": (13, "E101"),
        "pngencode-worker": (14, "E207"),
        "gif-shared": (12, "E203"),
        "gif-config": (12, "E203"),
        "gif-wire": (12, "E102"),
        "gif-guard": (13, "E201"),
        "gif-alias": (13, "E201"),
        "gif-hidden": (12, "E101"),
        "gif-internal": (12, "E101"),
        "gif-result": (12, "E102"),
        "gif-arg": (12, "E102"),
        "gif-moved": (14, "E204"),
        "gif-pixels": (14, "E201"),
        "gif-table": (14, "E201"),
        "gif-worker": (13, "E207"),
        "gif-image": (14, "E102"),
        "gifall-shared": (12, "E203"),
        "gifall-alias": (13, "E201"),
        "gifall-call": (12, "E102"),
        "gifall-moved": (14, "E204"),
        "gifall-frames": (15, "E201"),
        "gifall-delay": (14, "E201"),
        "gifall-table": (15, "E201"),
        "gifall-offset": (13, "E102"),
        "gifall-config": (13, "E102"),
        "gifall-arg": (14, "E102"),
        "gifall-escape": (14, "E207"),
        "gifall-collection": (13, "E102"),
        "gifencode-mode": (13, "E203"),
        "gifencode-input": (13, "E102"),
        "gifencode-opts": (13, "E102"),
        "gifencode-kind": (13, "E102"),
        "gifencode-view": (14, "E201"),
        "gifencode-palette": (13, "E102"),
        "gifencode-frames": (13, "E102"),
        "gifencode-loan": (14, "E201"),
        "gifencode-move": (14, "E204"),
        "gifencode-alias": (14, "E201"),
        "gifencode-hidden": (13, "E101"),
        "gifencode-arg": (13, "E102"),
        "gifencode-worker": (14, "E207"),
        "jpeg-shared": (12, "E203"),
        "jpeg-alias": (13, "E201"),
        "jpeg-arg": (12, "E102"),
        "jpeg-input": (12, "E102"),
        "jpeg-call": (12, "E102"),
        "jpeg-moved": (14, "E204"),
        "jpeg-view": (14, "E201"),
        "jpeg-field": (13, "E102"),
        "jpeg-model": (14, "E201"),
        "jpeg-worker": (13, "E207"),
        "jpeg-internal": (12, "E101"),
        "jpeg-hidden": (12, "E101"),
        "jpegdecode-shared": (12, "E203"),
        "jpegdecode-view": (13, "E201"),
        "jpegdecode-wire": (12, "E102"),
        "jpegdecode-arg": (12, "E102"),
        "jpegdecode-calls": (12, "E102"),
        "jpegdecode-hidden": (12, "E101"),
        "jpegdecode-state": (12, "E101"),
        "jpegdecode-pixel": (14, "E201"),
        "jpegdecode-moved": (14, "E204"),
        "jpegdecode-move": (14, "E201"),
        "jpegdecode-target": (14, "E102"),
        "jpegdecode-worker": (13, "E207"),
        "jpegdecode-borrow": (14, "E203"),
        "jpegencode-mode": (13, "E203"),
        "jpegencode-input": (13, "E102"),
        "jpegencode-opts": (13, "E102"),
        "jpegencode-kind": (13, "E102"),
        "jpegencode-planes": (13, "E102"),
        "jpegencode-view": (14, "E201"),
        "jpegencode-pix": (14, "E201"),
        "jpegencode-move": (14, "E204"),
        "jpegencode-alias": (14, "E102"),
        "jpegencode-hidden": (13, "E101"),
        "jpegencode-arg": (13, "E102"),
        "jpegencode-worker": (14, "E207"),
        "jpegencode-field": (13, "E102"),
        "timeunits-compare": (7, "E102"),
        "timeunits-args": (7, "E102"),
        "timeunits-precision": (7, "E102"),
        "timeunits-tuple": (7, "E102"),
        "timeunits-constant": (7, "E202"),
        "timeunits-clock": (7, "E101"),
        "timeunits-shift": (7, "E101"),
        "timeunits-view": (8, "E201"),
        "timeunits-until": (7, "E102"),
        "timeunits-borrow": (8, "E201"),
        "timeunits-layout": (7, "E102"),
        "duration-arg": (7, "E102"),
        "duration-missing": (7, "E102"),
        "duration-tuple": (7, "E102"),
        "duration-format": (7, "E102"),
        "duration-unit": (7, "E101"),
        "duration-digits": (7, "E101"),
        "duration-mut": (8, "E201"),
        "duration-move": (8, "E204"),
        "duration-borrow": (9, "E201"),
        "duration-worker": (8, "E207"),
        "timelayout-args": (9, "E102"),
        "timelayout-format": (9, "E102"),
        "timelayout-target": (9, "E102"),
        "timelayout-moved": (10, "E204"),
        "timelayout-view": (10, "E201"),
        "timelayout-time": (10, "E201"),
        "timelayout-type": (10, "E201"),
        "timelayout-clock": (9, "E101"),
        "timelayout-token": (9, "E101"),
        "timelayout-worker": (10, "E207"),
        "dates-implicit": (8, "E102"),
        "dates-type": (8, "E102"),
        "dates-time": (8, "E102"),
        "dates-arity": (8, "E102"),
        "dates-args": (8, "E102"),
        "dates-assign": (8, "E102"),
        "dates-mutable": (8, "E202"),
        "dates-addition": (8, "E102"),
        "dates-constant": (5, "E102"),
        "dates-compare": (8, "E102"),
        "dates-packed": (8, "E101"),
        "dates-fields": (8, "E101"),
        "dates-name": (8, "E102"),
        "dates-borrow": (9, "E201"),
        "dates-worker": (9, "E207"),
        "locparse-integer": (8, "E102"),
        "locparse-value": (8, "E102"),
        "locparse-arity": (8, "E102"),
        "locparse-timestamp": (8, "E102"),
        "locparse-result": (8, "E102"),
        "locparse-private": (8, "E101"),
        "locparse-mutable": (8, "E205"),
        "locparse-borrow": (9, "E201"),
        "locparse-worker": (9, "E207"),
        "timewire-marshal": (8, "E102"),
        "timewire-result": (8, "E102"),
        "timewire-type": (8, "E102"),
        "timewire-append": (8, "E102"),
        "timewire-binary": (8, "E102"),
        "timewire-arity": (8, "E102"),
        "timewire-private": (8, "E101"),
        "timewire-internal": (8, "E101"),
        "timewire-moved": (9, "E204"),
        "timewire-prefix": (9, "E201"),
        "timewire-borrow": (9, "E201"),
        "timewire-shared": (9, "E203"),
        "timewire-worker": (9, "E207"),
        "ticks-send": (8, "E102"),
        "ticks-close": (8, "E102"),
        "ticks-type": (8, "E102"),
        "ticks-sleep": (8, "E102"),
        "ticks-arity": (8, "E102"),
        "ticks-result": (8, "E102"),
        "ticks-timer": (8, "E101"),
        "ticks-cast": (8, "E102"),
        "ticks-borrow": (9, "E201"),
        "ticks-worker": (9, "E207"),
        "timers-send": (8, "E102"),
        "timers-close": (8, "E102"),
        "timers-assign": (8, "E202"),
        "timers-mutable": (8, "E102"),
        "timers-duration": (8, "E102"),
        "timers-arity": (8, "E102"),
        "timers-type": (8, "E102"),
        "timers-timer": (8, "E101"),
        "timers-moved": (9, "E204"),
        "timers-copied": (9, "E204"),
        "timers-borrow": (9, "E201"),
        "timers-shared": (9, "E203"),
        "timers-worker": (9, "E207"),
        "timers-zero": (8, "E104"),
        "timers-negative": (8, "E104"),
        "timers-computed": (9, "E104"),
        "timers-result": (8, "E102"),
        "timecalc-arity": (7, "E102"),
        "timecalc-scale": (7, "E102"),
        "timecalc-numeric": (7, "E102"),
        "timecalc-name": (7, "E102"),
        "timecalc-weekday": (7, "E102"),
        "timecalc-debug": (8, "E102"),
        "timecalc-private": (7, "E101"),
        "timecalc-borrow": (9, "E201"),
        "parseerror-type": (7, "E102"),
        "parseerror-field": (7, "E101"),
        "parseerror-receiver": (7, "E102"),
        "parseerror-arity": (7, "E102"),
        "parseerror-location": (7, "E102"),
        "parseerror-result": (7, "E102"),
        "parseerror-private": (7, "E101"),
        "parseerror-moved": (8, "E204"),
        "parseerror-borrow": (8, "E201"),
        "parseerror-partial": (7, "E205"),
        "daylight-arity": (7, "E102"),
        "daylight-type": (7, "E102"),
        "daylight-receiver": (8, "E101"),
        "daylight-private": (7, "E101"),
        "daylight-borrow": (8, "E201"),
        "locationdata-arity": (7, "E102"),
        "locationdata-input": (7, "E102"),
        "locationdata-result": (7, "E102"),
        "locationdata-type": (8, "E102"),
        "locationdata-private": (7, "E101"),
        "locationdata-size": (7, "E101"),
        "locationdata-zone": (7, "E101"),
        "locationdata-borrow": (8, "E201"),
        "zonebounds-arity": (7, "E102"),
        "zonebounds-receiver": (8, "E101"),
        "zonebounds-count": (7, "E102"),
        "zonebounds-type": (8, "E102"),
        "zonebounds-private": (7, "E101"),
        "zonebounds-env": (7, "E101"),
        "zonebounds-borrow": (8, "E201"),
        "zonefile-arity": (7, "E102"),
        "zonefile-name": (7, "E102"),
        "zonefile-payload": (7, "E102"),
        "zonefile-count": (7, "E102"),
        "zonefile-private": (7, "E101"),
        "zonefile-borrow": (8, "E201"),
        "zonefile-moved": (8, "E204"),
        "afterfunc-arity": (10, "E102"),
        "afterfunc-duration": (10, "E102"),
        "afterfunc-parameter": (10, "E102"),
        "afterfunc-result": (10, "E102"),
        "afterfunc-borrow": (12, "E207"),
        "afterfunc-owner": (11, "E207"),
        "afterfunc-timer": (11, "E207"),
        "afterfunc-moved": (12, "E204"),
        "afterfunc-defer": (10, "E206"),
        "afterfunc-go": (10, "E207"),
        "afterfunc-shadow": (10, "E101"),
        "tzdata-duplicate": (5, "E101"),
        "tzdata-private": (6, "E101"),
        "tzdata-name": (6, "E101"),
        "tzdata-alias": (5, "E101"),
        "waitcount-zero": (7, "E104"),
        "waitcount-negative": (7, "E104"),
        "waitcount-underflow": (9, "E104"),
        "waitcount-overflow": (8, "E104"),
        "waitcount-delta": (7, "E104"),
        "waitcount-arity": (7, "E102"),
        "waitcount-argument": (7, "E102"),
        "waitcount-done": (7, "E102"),
        "waitcount-copy": (7, "E205"),
        "waitcount-borrow": (10, "E207"),
        "waitcount-read": (8, "E203"),
        "locks-unlocked": (8, "E210"),
        "locks-double": (10, "E210"),
        "locks-reenter": (9, "E210"),
        "locks-read": (8, "E210"),
        "locks-upgrade": (9, "E210"),
        "locks-writer": (9, "E210"),
        "locks-wrong": (9, "E210"),
        "locks-copy": (8, "E205"),
        "locks-reader": (9, "E203"),
        "locks-arity": (8, "E102"),
        "locks-downgrade": (9, "E210"),
        "locks-deferred": (9, "E210"),
        "locks-private": (8, "E101"),
        "locks-borrow": (9, "E201"),
        "once-arity": (7, "E102"),
        "once-arg": (7, "E102"),
        "once-result": (7, "E102"),
        "once-extra": (7, "E102"),
        "once-shadow": (8, "E102"),
        "once-copy": (7, "E205"),
        "once-reenter": (7, "E210"),
        "once-shared": (8, "E203"),
        "once-owner": (8, "E205"),
        "once-moved": (9, "E204"),
        "once-borrow": (9, "E201"),
        "once-reader": (9, "E202"),
        "once-escape": (8, "E207"),
        "once-go": (7, "E207"),
        "once-defer": (7, "E206"),
        "once-dereference": (8, "E102"),
        "once-alias": (8, "E201"),
        "once-returning": (7, "E102"),
        "once-worker": (9, "E207"),
        "oncefunc-arity": (6, "E102"),
        "oncefunc-parameter": (6, "E102"),
        "oncefunc-result": (6, "E102"),
        "oncefunc-missing": (6, "E102"),
        "oncefunc-pair": (6, "E102"),
        "oncefunc-call": (7, "E102"),
        "oncefunc-extra": (6, "E102"),
        "oncefunc-typed": (6, "E102"),
        "oncefunc-assign": (7, "E102"),
        "oncefunc-owner": (6, "E205"),
        "oncefunc-pair-owner": (6, "E205"),
        "oncefunc-borrow": (8, "E207"),
        "oncefunc-moved": (8, "E204"),
        "oncefunc-alias": (8, "E201"),
        "oncefunc-shadow": (7, "E102"),
        "oncefunc-defer": (6, "E205"),
        "oncefunc-go": (6, "E205"),
        "oncefunc-pair-bind": (7, "E102"),
        "oncefunc-group": (8, "E102"),
        "oncefunc-once": (8, "E102"),
        "cond-arity": (7, "E102"),
        "cond-wrong": (8, "E102"),
        "cond-reader": (7, "E102"),
        "cond-zero": (7, "E210"),
        "cond-no-lock": (8, "E210"),
        "cond-wrong-lock": (10, "E210"),
        "cond-release": (10, "E210"),
        "cond-double": (9, "E210"),
        "cond-copy": (8, "E205"),
        "cond-borrow": (9, "E201"),
        "cond-shared": (9, "E203"),
        "cond-member": (8, "E101"),
        "cond-field": (8, "E202"),
        "cond-args": (8, "E102"),
        "cond-call": (8, "E102"),
        "cond-escape": (9, "E207"),
        "cond-address": (8, "E102"),
        "cond-go": (8, "E207"),
        "syncmap-arity": (7, "E102"),
        "syncmap-value": (7, "E102"),
        "syncmap-key": (7, "E102"),
        "syncmap-cas": (7, "E102"),
        "syncmap-cmp": (7, "E102"),
        "syncmap-result": (7, "E102"),
        "syncmap-single": (7, "E102"),
        "syncmap-copy": (7, "E205"),
        "syncmap-borrow": (8, "E201"),
        "syncmap-shared": (8, "E203"),
        "syncmap-alias": (8, "E201"),
        "syncmap-callback": (7, "E102"),
        "syncmap-void": (7, "E102"),
        "syncmap-type": (7, "E102"),
        "syncmap-missing": (7, "E102"),
        "syncmap-defer": (7, "E205"),
        "syncmap-moved": (9, "E204"),
        "syncmap-escape": (8, "E207"),
        "syncmap-go": (7, "E205"),
        "syncmap-reader": (9, "E202"),
        "pool-copy": (7, "E205"),
        "pool-alias": (8, "E201"),
        "pool-borrow": (8, "E201"),
        "pool-shared": (8, "E203"),
        "pool-read": (8, "E203"),
        "pool-esc": (8, "E207"),
        "pool-twice": (9, "E204"),
        "pool-moved": (9, "E204"),
        "pool-loan": (9, "E201"),
        "pool-input": (7, "E102"),
        "pool-kind": (7, "E102"),
        "pool-view": (8, "E205"),
        "pool-count": (7, "E102"),
        "pool-missing": (7, "E102"),
        "pool-factory": (7, "E102"),
        "pool-empty": (7, "E210"),
        "pool-clear": (9, "E210"),
        "pool-after": (9, "E210"),
        "pool-arg": (7, "E102"),
        "pool-capture": (8, "E101"),
        "pool-type": (7, "E102"),
        "pool-use": (7, "E102"),
        "pool-method": (8, "E102"),
        "pool-task": (7, "E207"),
        "pool-rename": (8, "E205"),
        "pool-fields": (6, "E102"),
        "pool-field": (6, "E101"),
        "pool-literal": (6, "E102"),
        "pool-nil": (7, "E210"),
        "pool-blank": (7, "E210"),
        "ctxvalue-todo": (7, "E102"),
        "ctxvalue-count": (7, "E102"),
        "ctxvalue-parent": (7, "E102"),
        "ctxvalue-key": (7, "E102"),
        "ctxvalue-value": (7, "E102"),
        "ctxvalue-nil": (7, "E102"),
        "ctxvalue-lookup": (7, "E102"),
        "ctxvalue-missing": (7, "E102"),
        "ctxvalue-single": (7, "E102"),
        "ctxvalue-result": (7, "E102"),
        "ctxvalue-without": (7, "E102"),
        "ctxvalue-detach": (7, "E102"),
        "ctxvalue-close": (8, "E102"),
        "ctxvalue-borrow": (8, "E201"),
        "ctxvalue-send": (9, "E102"),
        "ctxvalue-escape": (8, "E207"),
        "ctxvalue-moved": (9, "E204"),
        "ctxdeadline-count": (11, "E102"),
        "ctxdeadline-type": (11, "E102"),
        "ctxdeadline-parent": (11, "E102"),
        "ctxdeadline-duration": (11, "E102"),
        "ctxdeadline-extra": (11, "E102"),
        "ctxdeadline-pair": (11, "E102"),
        "ctxdeadline-flag": (12, "E102"),
        "ctxdeadline-mix": (12, "E102"),
        "ctxdeadline-borrow": (12, "E201"),
        "ctxdeadline-escape": (12, "E207"),
        "ctxdeadline-one": (11, "E102"),
        "ctxdeadline-cancel": (12, "E102"),
        "ctxdeadline-close": (12, "E102"),
        "ctxdeadline-unpack": (11, "E102"),
        "ctxcause-empty": (8, "E102"),
        "ctxcause-count": (8, "E102"),
        "ctxcause-wrong": (8, "E102"),
        "ctxcause-text": (8, "E102"),
        "ctxcause-parent": (8, "E102"),
        "ctxcause-timeout": (8, "E102"),
        "ctxcause-missing": (8, "E102"),
        "ctxcause-deadline": (8, "E102"),
        "ctxcause-cause": (8, "E102"),
        "ctxcause-extra": (8, "E102"),
        "ctxcause-cancel": (9, "E102"),
        "ctxcause-assign": (8, "E102"),
        "ctxcause-defer": (8, "E102"),
        "ctxcause-borrow": (9, "E201"),
        "ctxcause-escaped": (9, "E207"),
        "ctxcause-ref": (10, "E207"),
        "ctxcause-go": (8, "E303"),
        "ctxcause-zero": (9, "E210"),
        "ctxcause-regular": (9, "E210"),
        "ctxcause-deferzero": (9, "E210"),
        "ctxcause-alias": (10, "E210"),
        "ctxafter-missing": (7, "E102"),
        "ctxafter-type": (7, "E102"),
        "ctxafter-arg": (7, "E102"),
        "ctxafter-result": (7, "E102"),
        "ctxafter-value": (7, "E102"),
        "ctxafter-unknown": (7, "E101"),
        "ctxafter-defer": (7, "E206"),
        "ctxafter-go": (7, "E207"),
        "ctxafter-stop": (8, "E102"),
        "ctxafter-flag": (8, "E102"),
        "ctxafter-double": (7, "E102"),
        "ctxafter-lost": (10, "E204"),
        "ctxafter-borrow": (9, "E207"),
        "ctxafter-loan": (9, "E201"),
        "ctxafter-moved": (9, "E204"),
        "ctxafter-alias": (8, "E201"),
        "ctxafter-send": (8, "E303"),
        "ctxafter-cancel": (7, "E102"),
        "atomic-arity": (7, "E102"),
        "atomic-copy": (7, "E205"),
        "atomic-assign": (8, "E205"),
        "atomic-width": (8, "E102"),
        "atomic-boolean": (8, "E101"),
        "atomic-method": (8, "E102"),
        "atomic-borrow": (8, "E201"),
        "atomic-shared": (8, "E203"),
        "atomic-raw": (8, "E102"),
        "atomic-conflict": (9, "E201"),
        "atomic-wrong": (8, "E102"),
        "atomic-literal": (7, "E102"),
        "atomic-worker": (9, "E207"),
        "atomicvalue-arity": (7, "E102"),
        "atomicvalue-copy": (7, "E205"),
        "atomicvalue-type": (7, "E102"),
        "atomicvalue-nil": (7, "E102"),
        "atomicvalue-swap": (7, "E102"),
        "atomicvalue-new": (7, "E102"),
        "atomicvalue-init": (7, "E102"),
        "atomicvalue-shared": (8, "E203"),
        "atomicvalue-loan": (8, "E201"),
        "atomicvalue-internal": (7, "E101"),
        "atomicvalue-worker": (8, "E207"),
        "atomicptr-arity": (7, "E102"),
        "atomicptr-copy": (7, "E205"),
        "atomicptr-type": (8, "E102"),
        "atomicptr-bool": (8, "E102"),
        "atomicptr-cycle": (7, "E102"),
        "atomicptr-new": (8, "E102"),
        "atomicptr-shared": (8, "E203"),
        "atomicptr-loan": (8, "E201"),
        "atomicptr-raw": (8, "E205"),
        "atomicptr-worker": (8, "E207"),
        "atomicptr-wrong": (7, "E102"),
        "atomicptr-conflict": (8, "E201"),
        "atomicptr-integer": (7, "E102"),
        "atomicptr-result": (8, "E205"),
        "testing-arity": (6, "E102"),
        "testing-short": (6, "E102"),
        "testing-init": (6, "E102"),
        "testing-width": (7, "E102"),
        "testing-kind": (7, "E102"),
        "testing-private": (6, "E101"),
        "testing-loan": (8, "E203"),
        "testing-worker": (8, "E207"),
        "testing-position": (7, "E102"),
        "testing-arg": (7, "E102"),
        "testing-coverage": (6, "E102"),
        "testtb-log": (7, "E102"),
        "testtb-name": (7, "E102"),
        "testtb-copy": (7, "E205"),
        "testtb-access": (7, "E101"),
        "testtb-raw": (7, "E101"),
        "testtb-readonly": (5, "E203"),
        "testtb-fake": (7, "E102"),
        "testtb-arity": (5, "E102"),
        "testtb-position": (5, "E102"),
        "testtb-worker": (5, "E207"),
        "testtb-result": (5, "E101"),
        "testattr-arity": (7, "E102"),
        "testattr-position": (7, "E102"),
        "testattr-key": (7, "E102"),
        "testattr-value": (7, "E102"),
        "testattr-shared": (8, "E203"),
        "testattr-escape": (8, "E207"),
        "testhelper-args": (7, "E102"),
        "testhelper-private": (7, "E101"),
        "testhelper-leave": (7, "E101"),
        "testhelper-depth": (7, "E101"),
        "testhelper-mark": (7, "E101"),
        "testhelper-shared": (8, "E203"),
        "testhelper-escape": (8, "E207"),
        "testhelper-borrow": (5, "E203"),
        "testhelper-arity": (5, "E102"),
        "testexit-arity": (7, "E102"),
        "testexit-failnow": (7, "E102"),
        "testexit-fatal": (7, "E102"),
        "testexit-message": (7, "E102"),
        "testexit-skipped": (7, "E102"),
        "testexit-alias": (8, "E203"),
        "testexit-private": (7, "E101"),
        "testexit-result": (6, "E205"),
        "testexit-forward": (7, "E205"),
        "testformat-format": (7, "E102"),
        "testformat-skip": (7, "E102"),
        "testformat-fatal": (7, "E102"),
        "testformat-type": (7, "E102"),
        "testformat-boolean": (7, "E102"),
        "testformat-alias": (8, "E203"),
        "testformat-move": (9, "E204"),
        "testformat-mix": (8, "E102"),
        "testformat-spread": (8, "E102"),
        "testcleanup-arity": (7, "E102"),
        "testcleanup-value": (7, "E102"),
        "testcleanup-result": (7, "E102"),
        "testcleanup-alias": (8, "E203"),
        "testcleanup-direct": (7, "E101"),
        "testcleanup-field": (7, "E101"),
        "testcleanup-invoke": (7, "E101"),
        "testcleanup-borrow": (9, "E207"),
        "testcleanup-payload": (9, "E204"),
        "testcleanup-defer": (7, "E206"),
        "testcleanup-worker": (7, "E207"),
        "testcleanup-self": (7, "E204"),
        "testcleanup-retain": (6, "E207"),
        "testcontext-arity": (7, "E102"),
        "testcontext-alias": (8, "E203"),
        "testcontext-secret": (7, "E101"),
        "testcontext-create": (7, "E101"),
        "testcontext-cancel": (7, "E101"),
        "testcontext-send": (8, "E102"),
        "testcontext-close": (8, "E102"),
        "testcontext-result": (7, "E102"),
        "testcontext-worker": (7, "E207"),
        "list-alias": (8, "E201"),
        "list-moved": (10, "E204"),
        "list-shared": (6, "E203"),
        "ring-moved": (9, "E204"),
        "ring-shared": (6, "E203"),
        "hex-writer-loan": (12, "E201"),
        "ascii85-writer-loan": (12, "E201"),
        "hex-short": (8, "E104"),
        "byte-split-moved": (10, "E204"),
        "byte-trim-loan": (11, "E201"),
        "repeat-overflow": (6, "E105"),
        "fold-moved": (8, "E204"),
        "trim-func-loan": (10, "E201"),
        "map-case-type": (8, "E102"),
        "utf8-short": (7, "E104"),
        "unicode-string": (6, "E102"),
        "path-join-moved": (8, "E204"),
        "path-match-moved": (8, "E204"),
        "sni-moved": (9, "E204"),
        "join-moved": (8, "E204"),
        "flag-args-moved": (9, "E204"),
        "parse-bool-moved": (8, "E204"),
        "file-handler-borrow": (6, "E102"),
        "content-type-owner": (8, "E204"),
        "http-redirect-status": (6, "E105"),
        "http-status-code": (6, "E102"),
        "string-append-loan": (6, "E201"),
        "reflect-moved": (8, "E204"),
        "string-result-move": (7, "E204"),
        "template-moved": (8, "E204"),
        "template-writer": (12, "E102"),
        "assign-shared": (4, "E202"),
        "multipart-moved": (8, "E204"),
        "variadic-moved": (8, "E204"),
        "base32-short": (7, "E104"),
        "base32-encode": (8, "E104"),
        "base32-alias": (7, "E201"),
        "base32-moved": (8, "E204"),
        "hash-moved": (9, "E204"),
        "hash-shared": (8, "E201"),
        "encoding-shared": (6, "E203"),
        "varint-short": (7, "E104"),
        "varint-moved": (8, "E204"),
        "bits-zero": (6, "E107"),
        "bits-rem-zero": (6, "E107"),
        "bits-overflow": (6, "E106"),
        "base64-short": (8, "E104"),
        "ascii85-short": (8, "E104"),
        "escape-input-moved": (8, "E204"),
        "group-writer": (11, "E207"), "group-copy": (8, "E205"),
        "cancel-move": (12, "E204"), "cancel-close": (8, "E102"),
        "channel-borrowed": (4, "E205"),
        "channel-moved": (7, "E204"), "channel-loan": (7, "E201"),
        "byte-pattern-suffix": (10, "E107"),
        "byte-prefix-order": (10, "E107"),
        "byte-known-suffix": (9, "E107"),
        "byte-join": (10, "E107"),
        "byte-copy-hole": (8, "E107"),
        "binary-neighbor": (8, "E107"),
        "append-saved-end": (8, "E104"),
        "append-length-limit": (7, "E105"),
        "binary-append-loan": (8, "E201"),
        "binary-write-short": (7, "E104"),
        "binary-value": (10, "E107"),
        "binary-short": (7, "E104"),
        "byte-pattern-count": (11, "E107"),
        "byte-sparse-trim": (10, "E104"),
        "byte-sparse-search": (10, "E104"),
        "byte-copy-neighbor": (7, "E107"),
        "byte-copy-search": (10, "E107"),
        "byte-append-search": (9, "E107"), "byte-append-range": (6, "E105"),
        "byte-edit-search": (11, "E107"),
        "byte-append": (9, "E107"),
        "byte-neighbor": (8, "E107"),
        "sort-zero": (9, "E107"),
        "reverse-zero": (9, "E107"),
        "callback-ambiguous": (11, "E102"), "callback-conflict": (11, "E102"),
        "copy-int-prefix": (8, "E107"),
        "element-call": (11, "E107"),
        "slice-join": (6, "E107"),
        "binary-end": (8, "E104"),
        "int-compare": (9, "E107"),
        "int-search": (9, "E104"),
        "append-value": (8, "E107"),
        "int-slice-value": (8, "E104"),
        "range-zero": (6, "E107"),
        "generic-callback-input": (8, "E102"),
        "generic-predicate": (7, "E102"),
        "explicit-callback": (8, "E102"),
        "abi-predicate-result": (8, "E102"),
        "abi-bool-borrow": (4, "E301"),
        "copy-byte-value": (6, "E107"),
        "zero-int": (6, "E107"),
        "zero-count-end": (9, "E104"),
        "zero-search": (8, "E104"),
        "zero-byte": (9, "E107"),
        "search-nested": (9, "E107"),
        "search-full": (8, "E104"),
        "search-self": (8, "E104"), "compare-self": (9, "E107"),
        "pattern-length": (7, "E104"), "pattern-longer": (8, "E104"),
        "pattern-count": (9, "E104"), "pattern-order": (8, "E107"),
        "pattern-miss": (9, "E104"), "pattern-end": (8, "E104"),
        "search-miss": (8, "E104"), "search-split": (8, "E104"),
        "index-byte-high": (7, "E105"), "index-byte-low": (6, "E105"),
        "byte-index-value": (9, "E104"), "byte-divisor": (6, "E107"),
        "text-byte-value": (7, "E105"), "trim-bytes-end": (8, "E104"), "trim-bytes-loan": (9, "E201"), "trim-bytes-write": (8, "E202"),
        "trim-space-loan": (8, "E201"), "trim-space-end": (7, "E104"),
        "text-split": (6, "E104"), "text-slice-return": (6, "E104"),
        "text-slice-mutation": (5, "E202"), "text-view-local": (5, "E205"), "text-view-loan": (8, "E201"),
        "text-view-temporary": (7, "E205"), "switch-default": (7, "E002"), "switch-case": (9, "E102"),
        "switch-return": (3, "E103"), "switch-move": (11, "E204"),
        "window-size": (10, "E104"), "interval-arguments": (9, "E104"), "prefix-argument": (10, "E104"), "returned-minimum": (14, "E104"), "returned-tail": (9, "E104"), "clone-subrange": (8, "E104"), "mutable-slice": (6, "E203"), "mutable-conflict": (6, "E201"), "returned-bounds": (14, "E104"), "slice-offset": (6, "E104"), "slice-bounds": (6, "E104"), "slice-borrow": (10, "E201"), "range-array": (6, "E201"), "range-loan": (6, "E201"), "copy-string": (5, "E102"), "copy-end": (8, "E104"), "copy-alias": (6, "E201"), "map-join": (10, "E107"), "map-min-index": (7, "E104"), "map-min-length": (6, "E105"), "map-end": (9, "E104"), "map-partial": (5, "E107"), "map-copy-size": (12, "E105"), "map-index": (11, "E104"), "map-divisor": (8, "E107"), "map-predicate-result": (7, "E102"), "map-copy-alias": (7, "E201"), "map-equal-move": (8, "E204"), "map-clone-loan": (8, "E201"), "empty-min": (8, "E104"), "compare-constraint": (6, "E102"), "generic-forward": (6, "E102"), "offset-array": (6, "E104"), "bound-limit": (6, "E104"),
        "wide-size": (5, "E104"), "narrow-end": (5, "E104"),
        "reduced-size": (5, "E104"), "reduced-capacity": (4, "E105"),
        "stable-loan": (8, "E201"), "make-offset": (5, "E105"), "make-order": (5, "E105"), "generic-input-alias": (10, "E201"), "generic-result": (4, "E103"), "generic-local": (4, "E102"), "saved-allocation": (7, "E104"), "offset-size": (5, "E104"), "offset-end": (6, "E104"), "capacity-source": (6, "E104"), "make-capacity": (5, "E104"), "make-size": (5, "E104"), "short-move": (8, "E204"), "capacity-index": (5, "E104"), "make-end": (6, "E104"), "compare-func-loan": (9, "E201"), "predicate-loan": (8, "E201"), "predicate-result": (7, "E102"), "clone-end": (8, "E104"), "clone-bounds": (7, "E104"), "string-clone-loan": (8, "E201"), "comparator-loan": (14, "E201"), "string-search-loan": (8, "E201"), "atoi-moved": (8, "E204"), "if-result-scope": (8, "E101"), "discard-all": (6, "E101"), "search-loan": (8, "E201"), "divide-zero": (5, "E107"), "remainder-zero": (4, "E107"), "saved-length": (5,"E104"), "generic-callback": (7,"E102"), "callback-void": (4,"E102"), "abi-array-alias": (10,"E201"), "close-reserved": (12,"E206"), "close-moved": (11,"E204"), "close-loan": (11,"E201"),
        "array-index": (6,"E104"), "record-value": (8,"E105"),
        "narrow-known": (6,"E105"), "narrow-negative": (4,"E102"),
        "result-duplicate": (3,"E101"), "result-moved": (8,"E204"), "result-shadow": (5,"E103"),
        "const-first": (4, "E002"), "const-repeat": (5, "E106"),
        "const-cycle": (4, "E101"), "const-index": (7, "E104"), "const-write": (6, "E202"),
        "bytes-reset": (9, "E201"), "set-duplicate": (3,"E102"), "set-mismatch": (8,"E102"),
        "callback-eighth": (8, "E102"), "callback-ninth": (3, "E002"),
        "callback-fourth": (8,"E102"), "callback-width": (10,"E102"), "callback-forward": (6,"E102"),
        "abi-field-loan": (13,"E201"), "abi-width": (11,"E102"),
        "drop-direct": (10,"E206"), "drop-signature": (3,"E206"), "drop-moved": (11,"E204"),
        "file-partial-move": (10,"E205"), "file-field": (12,"E201"), "alias-import": (5,"E101"), "slice-alias": (8,"E201"),
        "generic-alias": (9,"E201"), "callback-escape": (4,"E207"), "abi-private": (8,"E301"), "abi-alias": (9,"E201"), "writer-escape": (9,"E207"), "request-escape": (6,"E207"), "sql-moved": (7,"E204"), "sql-out": (6,"E201"),
        "http-header": (5,"E201"), "next-scan": (9,"E201"), "deferred-move": (8,"E206"),
        "json-word-loan": (9,"E201"), "json-record": (8,"E201"), "record-moved": (6,"E204"), "record-borrow": (6,"E201"),
        "string-write": (5,"E202"), "json-output": (8,"E102"), "map-borrow": (6,"E201"),
        "syntax": (4,"E002"), "unknown": (4,"E101"), "type": (4,"E102"),
        "overflow": (4,"E106"), "view-bounds": (10,"E104"), "capacity": (5,"E105"),
        "byte": (5,"E105"), "escape": (8,"E205"), "moved": (5,"E204"), "view": (5,"E201"),
        "same-field": (7,"E201"), "loop-loan": (7,"E201"), "bounds": (4,"E104"),
        "alias": (6,"E201"), "argument":(9,"E201"), "readonly":(6,"E202"), "missing-mut":(9,"E203")}

def invoke(*argv, fail=False, env=None):
    result = subprocess.run(argv, cwd=ROOT, text=True, capture_output=True, timeout=45, env=env)
    if result.returncode != int(fail):
        raise SystemExit(f"{argv} -> {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("gown", nargs="?", default=ROOT/"target/debug/gown", type=Path)
    cli = parser.parse_args().gown.resolve()
    clang = os.getenv("GOWN_CLANG","clang")
    with tempfile.TemporaryDirectory(prefix="gown tests ") as tmp:
        root=Path(tmp)
        # The embed examples resolve this input beside the extracted source.
        (root / "message.txt").write_bytes(b"hello")
        # Draft snippets use go. Library examples need no main function.
        for doc in ["README.md", "docs/gown-one-page.md", "docs/language.md"]:
            for kind, program in re.findall(r"```(gown|library)\n(.*?)```", (ROOT/doc).read_text(), re.S):
                sample = root / "manual.gown"
                sample.write_text(program, encoding="utf8")
                invoke(cli, "emit-llvm", sample, *(["--lib"] if kind == "library" else []))
        for i,(path,stdout) in enumerate(PASS.items()):
            args = package_flags(path)
            invoke(cli, "check", path, *args)
            ir = invoke(cli, "emit-llvm", path, *args).stdout
            assert "define i32 @main()" in ir
            if path in ("tests/pass/defer-loop.gown", "tests/pass/group-generic.gown"):
                assert "call ptr @defer.push(" in ir and "call void @defer.drain(" in ir
            elif path == "tests/pass/owner-queue.gown":
                assert "call ptr @chan.make(i64 2, i64 10, ptr @chan.drop." in ir
            elif path in INTERFACE_PROGRAMS:
                assert "%iface.method" in ir
                assert "alloca [" in ir
                assert "@gown.method.interface." not in ir
                if path in ("tests/pass/go-hex-stream.gown", "tests/pass/go-ascii85-stream.gown"):
                    body = ir.split("define internal void @gown.roundTrip(", 1)[1].split("\n}", 1)[0]
                    package = "hex" if "go-hex-" in path else "ascii85"
                    for symbol in ["NewEncoder", "NewDecoder"]:
                        assert f"@gown.{package}.{symbol}(" in body
                    if package == "ascii85":
                        assert "call %error @gown.ascii85.encoder.Close(" in body
                    assert "call void @buf.drop(" in body
                if path == "tests/pass/go-heap.gown":
                    for symbol in ["heap.Push", "heap.Remove", "heap.Fix", "sort.pdqsort", "sort.symMerge"]:
                        assert f"@gown.{symbol}(" in ir
                    assert "call void @owners.drop." in ir and "call void @buf.drop(" in ir
                if path == "tests/pass/go-block-stream.gown":
                    body = ir.split("define internal void @gown.roundTrip(", 1)[1].split("\n}", 1)[0]
                    for package, count in [("base32", 2), ("base64", 4)]:
                        for alphabet in range(count):
                            for symbol in ["NewEncoder", "NewDecoder"]:
                                assert f"@gown.{package}.{symbol}(i64 {alphabet}, ptr " in body
                        assert f"@gown.{package}.encoder.Close(" in body
                    assert "call void @buf.drop(" in body
                if path in ENCODING_PROGRAMS:
                    main = ir.split("define i32 @main()", 1)[1].split("\n}", 1)[0]
                    assert "call void @buf.drop(" in main, path
                    if path == "tests/pass/go-varint.gown":
                        assert "@gown.binary.ReadUvarint(" in main
                    else:
                        assert "@gown.crc32.NewIEEE(" in main
                        assert "@gown.fnv.New128a(" in main
                        assert "call %buf @gown.binary.BigEndian.AppendUint64(" in ir
                        if path == "tests/pass/go-encoding.gown":
                            assert re.search(r"call %error @gown\.method\.\d+\.UnmarshalBinary\(", main)
            elif path in RECORD_PROGRAMS:
                if path == "tests/pass/go-list-ring.gown":
                    assert "call i64 @gown.internal.list.newIdentity()" in ir
                    assert ".Unlink(" in ir and ".PushBackList(" in ir
                    assert "call void @buf.drop(" in ir
                elif path == "tests/pass/go-maphash.gown":
                    assert "call i64 @gown.maphash.block(" in ir
                    assert "call i64 @gown.internal.maphash.seedWord()" in ir
                    assert "call %buf @gown.binary.LittleEndian.AppendUint64(" in ir
                    assert "call void @buf.drop(" in ir
                elif path == "examples/generic-records.gown":
                    assert "call %buf @owners.clone.bytes(" in ir
                else:
                    assert ir.count("define internal void @gown.method.0.Enqueue(") == 1
                    assert ir.count("define internal void @gown.method.1.Enqueue(") == 1
            elif path in MAP_PROGRAMS:
                assert "call i64 @map.match(" in ir and "call ptr @map.put(" in ir
                assert "call void @map.drop." in ir
                if path == "tests/pass/go-slice-consumers.gown":
                    for name in ("Sort", "SortFunc", "SortStableFunc", "sortText", "sortBytes"):
                        assert f"call void @gown.slices.{name}(" in ir
                    assert "call %buf @gown.internal.decodedText(" in ir
                if path == "tests/pass/go-map-iterations.gown":
                    for name in ("maps.DeleteFunc", "maps.DeleteFuncInt", "maps.Copy", "internal.checkChunk"):
                        assert f"call void @gown.{name}(" in ir
                    assert "call %buf @gown.internal.chunkView(" in ir
            elif path in OWNER_PROGRAMS:
                assert "call void @owners.drop." in ir
                if path == "tests/pass/go-part-sequences.gown":
                    for package in ("bytes", "strings"):
                        for name in ("nextLine", "nextSplit", "nextField", "nextSpaceField"):
                            assert f"@gown.{package}.{name}(" in ir
                    assert "call %buf @gown.internal.chunkView(" in ir
                if path == "tests/pass/go-slice-edits.gown":
                    for name in ("Replace", "Insert", "Delete", "DeleteFunc", "Compact", "CompactFunc",
                                 "Grow", "Clip", "Repeat", "Concat"):
                        assert f"call %buf @gown.slices.{name}(" in ir
                    assert "call %buf @gown.internal.finishInts(" in ir
                    assert "call void @gown.internal.checkSlice(" in ir
                if path == "examples/owners.gown":
                    assert "call %buf @owners.clone." in ir
                    assert "call %buf @owners.extend(" in ir
                    assert "call void @owners.remove(" in ir
                if path == "examples/nested.gown":
                    assert "call void @nested.drop." in ir
            elif path == "examples/floats.gown":
                assert "fmul float" in ir and "fdiv double" in ir and " fast " not in ir
                assert "@calloc" not in ir
            elif path in ("examples/decimal.gown", "tests/pass/go-decimals.gown", "tests/pass/go-formats.gown", "tests/pass/float-owner.gown"):
                assert "call double @strtod(" in ir and "call float @strtof(" in ir
                assert "call %buf @gown.internal.printDecimal(" in ir
            elif path == "examples/bits.gown":
                for op in ("ashr i64", "lshr i32", "shl i32", "shl i64", "%safe.shift"):
                    assert op in ir, op
            elif path == "examples/widths.gown":
                assert ir.count("call %buf @buf.make(") == 1
                assert ir.count("call %buf @buf.append(") == 1
                assert "udiv i64" in ir and "sdiv i16" in ir
            elif path == "examples/packets.gown":
                main = ir.split("define i32 @main()", 1)[1].split("\n}", 1)[0]
                assert main.count("call %buf @buf.make(") == 3
                for order in ("LittleEndian", "BigEndian"):
                    for bits in (16, 32, 64):
                        assert main.count(f"call %buf @gown.binary.{order}.AppendUint{bits}(") == 1
            elif path == "examples/variadic.gown":
                assert ir.count("call i64 @gown.next(") == 3
                assert "call i64 @gown.sum(" in ir and "call void @gown.report(" in ir
            elif path == "tests/pass/go-multi.gown":
                assert "@gown.io.multiReader.Read(" in ir and "@gown.io.multiWriter.Write(" in ir
            elif path == "tests/pass/go-section.gown":
                assert "@gown.io.SectionReader.ReadAt(" in ir and "@gown.io.SectionReader.Seek(" in ir
            elif path == "tests/pass/go-io-readers.gown":
                assert "@gown.io.TeeReader(" in ir and "@gown.io.LimitReader(" in ir
            elif path == "tests/pass/go-io.gown":
                assert "@gown.io.ReadAll(" in ir
                assert "@gown.io.ReadAtLeast(" in ir and "@gown.io.CopyN(" in ir
            elif path == "tests/pass/go-readers.gown":
                assert "@gown.bytes.Reader.ReadAt(" in ir and "@gown.strings.Reader.Seek(" in ir
            elif path == "tests/pass/go-length-temp.gown":
                assert ir.count("call %buf @gown.fresh(") == 2 and "@gown.bytes.Buffer.String(" in ir
            elif path == "tests/pass/go-buffer-transfer.gown":
                assert "@gown.bytes.Buffer.ReadFrom(" in ir and "@gown.bytes.Buffer.WriteTo(" in ir
            elif path == "tests/pass/go-buffer-text.gown":
                assert "@gown.bytes.Buffer.ReadString(" in ir and "@gown.bytes.Buffer.WriteRune(" in ir
            elif path == "tests/pass/go-buffer-read.gown":
                assert "@gown.bytes.Buffer.Next(" in ir and "@gown.bytes.Buffer.Read(" in ir
            elif path == "tests/pass/go-buffer-write.gown":
                assert "@gown.bytes.Buffer.Write(" in ir and "@gown.bytes.Buffer.Truncate(" in ir
            elif path == "tests/pass/go-dumper.gown":
                assert "@gown.hex.Dumper(" in ir and "@gown.hex.dumper.Close(" in ir
            elif path == "tests/pass/go-hex.gown":
                assert "@gown.hex.Decode(" in ir and "@gown.hex.Dump(" in ir
            elif path == "tests/pass/go-cuts.gown":
                for package in ("strings", "bytes"):
                    for func in ("CutLast", "CutSuffix", "ToValidUTF8", "ReplaceAll"):
                        assert f"@gown.{package}.{func}(" in ir
                assert "call void @buf.drop(" in ir
            elif path == "tests/pass/go-builder.gown":
                assert "@gown.strings.NewReplacer(" in ir
                assert "@gown.strings.replaceInto(" in ir
                assert "@gown.internal.checkSlice(" in ir
                assert "@gown.internal.decodedText(" in ir
                assert "call void @buf.drop(" in ir
            elif path == "tests/pass/go-special-case.gown":
                for pkg in ("strings", "bytes"):
                    for method in ("ToUpper", "ToLower", "ToTitle"):
                        assert f"@gown.{pkg}.{method}Special(ptr @gown.unicode." in ir
                assert "@gown.unicode.TurkishCase.ToLower" in ir
                assert "@gown.unicode.AzeriCase.ToTitle" in ir
            elif path == "tests/pass/go-cmp-or.gown":
                for helper in ("orInt", "orUint32", "orBool", "orText", "orInts", "orTexts", "zeroText"):
                    assert f"@gown.cmp.{helper}(" in ir
                assert "call void @buf.drop(" in ir
            elif path == "tests/pass/go-iter-pull.gown":
                for helper in ("nextInt", "nextByte", "pairInt", "pairByte", "stop"):
                    assert f"@gown.iter.{helper}(" in ir
                assert "call void @gown.iter.stop(" in ir
                assert "call void @buf.drop(" in ir
            elif path == "tests/pass/go-iter-entries.gown":
                assert "@gown.iter.advance(" in ir and "@gown.iter.chunkByte(" in ir
                assert "@gown.strings.nextField(" in ir and "@gown.bytes.nextSplit(" in ir
                assert "@gown.internal.decodedText(" in ir and "call void @buf.drop(" in ir
            elif path == "tests/pass/go-error-inspection.gown":
                assert "@gown.errors.Unwrap(" in ir
                assert "@gown.errors.As.base64(" in ir
                assert ir.count("call %error @gown.issue(") == 1
            elif path == "tests/pass/go-append-numbers.gown":
                assert "@gown.strconv.AppendInt(" in ir
                assert "@gown.strconv.AppendUint(" in ir
                assert "@gown.strconv.AppendFloat(" in ir
            elif path == "tests/pass/go-quotes.gown":
                assert "@gown.strconv.Unquote(" in ir and "@gown.strconv.QuotedPrefix(" in ir
                assert "@gown.utf8.AppendRune(" in ir
            elif path == "tests/pass/go-fmt-output.gown":
                assert "@gown.fmt.Fprint(" in ir and "@gown.fmt.Appendf(" in ir
                assert "@gown.internal.writeStdout(" in ir
                assert ir.count("call i64 @gown.next(") == 2
            elif path == "tests/pass/go-flag-numbers.gown":
                assert "@gown.flag.normalizeText(" in ir
                assert "@gown.strconv.ParseUint(" in ir and "@gown.strconv.ParseFloat(" in ir
            elif path == "tests/pass/go-logger.gown":
                assert "@gown.log.Logger.Output(" in ir and "@gown.log.Logger.Printf(" in ir
                assert "extractvalue %logger" in ir and "call void @buf.drop(%buf %prefix" in ir
            elif path == "tests/pass/go-default-log.gown":
                assert "load atomic ptr, ptr @log.defaultPrefix" in ir
                assert "store atomic ptr %data, ptr @log.defaultPrefix" in ir
                assert "@gown.internal.standardError(" in ir
            elif path == "tests/pass/go-fs.gown":
                assert "@gown.fs.ValidPath(ptr" in ir
                assert "@gown.fs.FileMode(i32" in ir
            elif path == "tests/pass/go-local-path.gown":
                assert "@gown.filepath.IsLocal(" in ir and "@gown.filepath.Localize(" in ir
                assert ("@RtlIsDosDeviceName_U(" in ir) == (os.name == "nt")
            elif path == "tests/pass/go-io-writers.gown":
                assert "%byteok" in ir and "call void @buf.check" in ir
                assert "%iface.method" in ir and ".WriteString(" in ir
            elif path == "tests/pass/go-nop-closer.gown":
                assert "call %io.nop @gown.internal.nopWithWriterTo" in ir
                assert "call { i64, %error } @gown.internal.nopCopy(" in ir
                assert "call { i64, %error } @gown.io.nopWriter.WriteTo" in ir
            elif path == "tests/pass/go-offset.gown":
                assert "@gown.io.NewOffsetWriter(" in ir and "@gown.io.offsetWrite(" in ir
                assert "@gown.io.OffsetWriter.WriteAt(" in ir and "@gown.io.offsetSeek(" in ir
            elif path == "tests/pass/go-discard.gown":
                assert "call { i64, %error } @gown.internal.discard.ReadFrom(" in ir
                assert "call { i64, %error } @gown.internal.discard.WriteString(" in ir
            elif path == "tests/pass/go-split-funcs.gown":
                for op in ("ScanBytes", "ScanRunes", "ScanLines", "ScanWords"):
                    assert "call { i64, %buf, %error } @gown.bufio." + op + "(" in ir
            elif path == "tests/pass/go-scanner-split.gown":
                assert "call void @gown.bufio.Scanner.Split(" in ir
                assert "@gown.bufio.advance(" in ir
                assert "call i64 @gown.bufio.valid(ptr %slot)" in ir
            elif path == "tests/pass/go-scanner-buffer.gown":
                assert "call void @gown.bufio.Scanner.Buffer(" in ir
                assert "call %buf @buf.slice(ptr %owner" in ir
                assert "@gown.bufio.boundaries(" in ir
            elif path == "tests/pass/go-buffered-writer.gown":
                for method in ("ReadFrom", "WriteRune", "WriteString", "Flush"):
                    assert "@gown.bufio.Writer." + method + "(" in ir
                assert "call void @bufio.remember(" in ir
            elif path == "tests/pass/go-stream-errors.gown":
                for symbol in ("bufio.ErrTooLong", "bufio.ErrBadReadCount", "io.ErrNoProgress"):
                    assert ir.count("define internal %error @gown.internal." + symbol + "(") == 1
                assert "@.file_closed" in ir
            elif path == "tests/pass/go-buffered-reader.gown":
                for method in ("Read", "ReadByte", "UnreadByte", "ReadRune", "UnreadRune", "Discard"):
                    assert "@gown.bufio.Reader." + method + "(" in ir
                assert "@gown.bufio.readBlock(" in ir and "@gown.bufio.readCode(" in ir
            elif path == "tests/pass/go-reader-windows.gown":
                for op in ("Peek", "ReadLine", "ReadSlice"):
                    assert "@gown.bufio.Reader." + op + "(" in ir
            elif path == "tests/pass/go-reader-owned.gown":
                for op in ("ReadString", "ReadBytes", "WriteTo"):
                    assert "@gown.bufio.Reader." + op + "(" in ir
                assert "call { i64, %error } @gown.internal.bufferCopy(" in ir
            elif path == "tests/pass/go-environment.gown":
                assert "@gown.os.LookupEnv(" in ir and "@gown.os.ExpandEnv(" in ir
                assert "@gown.internal.rawEnv(" in ir
            elif path == "tests/pass/go-embedded.gown":
                assert "@.embed" in ir and "private constant [2 x %buf]" in ir
                assert "@fopen(" not in ir
            elif path == "tests/pass/go-embed-dir.gown":
                assert "@gown.embed.readDir(" in ir and "@gown.fs.FormatDirEntry(" in ir
                assert "@gown.fs.FileInfoToDirEntry(" in ir and "@fopen(" not in ir
            elif path == "tests/pass/go-embed-open.gown":
                assert "@gown.embed.readAt(" in ir and "@gown.embed.batch(" in ir
                assert "@gown.fs.ReadFile(" in ir and "@gown.fs.ReadDir(" in ir and "@fopen(" not in ir
            elif path == "tests/pass/go-fs-glob.gown":
                assert "@gown.fs.Glob(" in ir and "@gown.fs.globLevel(" in ir
                assert "@gown.path.Match(" in ir and "@fopen(" not in ir
            elif path == "tests/pass/go-fs-stat.gown":
                assert all("@gown.fs."+op+"(" in ir for op in ("Stat", "Lstat", "ReadLink"))
                assert "@gown.embed.statFile(" in ir and "@fopen(" not in ir
            elif path == "tests/pass/go-fs-walk.gown":
                assert "call %error %a3(ptr " in ir and "@gown.fs.WalkDir(" in ir
                assert "@gown.bound." in ir and "@fopen(" not in ir
            elif path == "tests/pass/go-expand.gown":
                assert "call %buf %a1(ptr " in ir and "ptr @gown.os.Getenv" in ir
                assert "@gown.bound." in ir and "@gown.os.Expand(" in ir
            elif path == "tests/pass/go-xml-escape.gown":
                assert "call %error @gown.xml.EscapeText(" in ir
                assert "call void @gown.xml.Escape(" in ir and "@gown.utf8.DecodeRune(" in ir
            elif path == "tests/pass/go-xml-tokens.gown":
                assert "call %buf @owners.clone.record." in ir and "@nested.drop." in ir
                assert ".Copy(ptr " in ir and ".End(ptr " in ir
            elif path == "tests/pass/go-record-slice.gown":
                assert "@gown.json.Marshal.record1(" in ir and "@gown.json.UnmarshalRequired.record1(" in ir
                assert "@owners.drop.record.0(" in ir
            elif path == "tests/pass/go-json-valid.gown":
                assert "call i64 @gown.json.Valid(" in ir and "call i64 @gown.json.scanNumber(" in ir
            elif path == "tests/pass/go-json-indent.gown":
                assert "call %error @gown.json.Compact(" in ir and "call %error @gown.json.Indent(" in ir
                assert "@gown.json.MarshalIndent.record0(" in ir and "call void @gown.json.HTMLEscape(" in ir
            elif path == "tests/pass/go-csv-writer.gown":
                assert "call %csv.writer @gown.csv.NewWriter(" in ir and "call %error @gown.csv.Writer.Write(" in ir
                assert "call void @gown.csv.Writer.Flush(" in ir and "call %error @gown.csv.Writer.Error(" in ir
            elif path == "tests/pass/go-csv-reader.gown":
                assert "call %csv.reader @gown.csv.NewReader(" in ir and "call { %buf, %error } @gown.csv.Reader.Read(" in ir
                assert "@gown.csv.Reader.FieldPos(" in ir and "@gown.csv.Reader.InputOffset(" in ir
            elif path == "tests/pass/go-csv-batch.gown":
                assert "call { %buf, %error } @gown.csv.Reader.ReadAll(" in ir and "call %error @gown.csv.Writer.WriteAll(" in ir
                assert "@owners.clone.strings(" in ir and "@owners.drop.string(" in ir
            elif path == "tests/pass/go-regexp.gown":
                assert "call %buf @gown.regexp.QuoteMeta(" in ir and "call i64 @gown.syntax.EmptyOpContext(" in ir
                assert ".MatchRunePos(" in ir and "call i64 @gown.unicode.SimpleFold(" in ir
            elif path == "tests/pass/go-regexp-match.gown":
                assert "@gown.regexp.Compile(" in ir and ".MatchString(" in ir
                assert "call i64 @gown.regexp.step(" in ir and "@gown.regexp.parseClass(" in ir
            elif path == "tests/pass/go-regexp-find.gown":
                assert "call void @gown.regexp.addThread(" in ir and ".FindAllIndex(" in ir
                assert "call %buf @gown.regexp.matches(" in ir and ".Longest(" in ir
            elif path == "tests/pass/go-regexp-captures.gown":
                assert "call %buf @gown.regexp.offsets(" in ir and ".FindAllSubmatch(" in ir
                assert "call %buf @owners.clone.byte.slices(" in ir and "call void @owners.drop.byte.slices(" in ir
            elif path == "tests/pass/go-regexp-replace.gown":
                assert "call %buf @gown.bound." in ir and ".ReplaceAllFunc(" in ir
                assert ".UnmarshalText(" in ir and "call %buf %a2(ptr %view" in ir
            elif path == "tests/pass/go-template-escape.gown":
                for pkg in ("text$template", "html$template"):
                    for f in ("HTMLEscape", "JSEscape", "JSEscaper", "URLQueryEscaper"):
                        assert "@gown." + pkg + "." + f + "(" in ir
            elif path == "tests/pass/go-jsontext-quote.gown":
                for f in ("AppendQuote", "AppendUnquote", "AppendQuoteString", "AppendUnquoteString"):
                    assert "@gown.jsontext." + f + "(" in ir
            elif path == "tests/pass/go-jsontext-value.gown":
                assert "@gown.jsontext.AppendFormat(" in ir
                assert "@gown.jsontext.normalize(" in ir
                assert "@gown.json.Compact(" in ir
            elif path == "tests/pass/go-jsontext-canonical.gown":
                assert "@gown.jsontext.AppendFloat(" in ir
                assert "@gown.jsontext.reorder(" in ir
                assert "@gown.sort.Sort(" in ir
            elif path == "tests/pass/go-tabwriter.gown":
                assert "@gown.tabwriter.Writer.Write(" in ir
                assert "@gown.tabwriter.measure(" in ir
            elif path == "tests/pass/go-text-scanner.gown":
                assert "@gown.scanner.TokenString(" in ir
                assert "@gown.scanner.badSeparator(" in ir
            elif path == "tests/pass/go-template-parse.gown":
                assert "@gown.parse.parseList(" in ir
                assert "@gown.text$template.compileAction(" in ir
            elif path == "tests/pass/go-json-v2.gown":
                assert "@gown.jsonv2.validate(" in ir
                assert "@gown.jsonv2.UnmarshalRead.record" in ir
                assert "@gown.json.Marshal.record" in ir
            elif path == "tests/pass/go-gob.gown":
                assert "@gown.gob.Encoder.EncodeInt(" in ir and "@gown.gob.Decoder.DecodeBytes(" in ir
                assert "@gown.gob.message(" in ir and "@gown.gob.get(" in ir
            elif path == "tests/pass/go-lzw.gown":
                assert "@gown.lzw.Writer.Close(" in ir and "@gown.lzw.Reader.Read(" in ir
                assert "@gown.lzw.decode(" in ir and "@gown.lzw.writeCode(" in ir
            elif path == "tests/pass/go-flate.gown":
                assert "@gown.flate.decompressor.Read(" in ir and "@gown.flate.inflate(" in ir
                assert "@gown.flate.dynamic(" in ir and "@gown.errors.As.flate(" in ir
            elif path == "tests/pass/go-deflate.gown":
                assert "@gown.flate.Writer.Write(" in ir and "@gown.flate.Writer.Close(" in ir
                assert "@gown.flate.writeTokens(" in ir and "@gown.flate.findMatch(" in ir
            elif path == "tests/pass/go-zlib.gown":
                assert "@gown.zlib.reader.Read(" in ir and "@gown.zlib.Writer.Close(" in ir
                assert "@gown.flate.inflate(" in ir and "@gown.flate.writeTokens(" in ir
            elif path == "tests/pass/go-gzip.gown":
                assert "@gown.gzip.Reader.Read(" in ir and "@gown.gzip.Writer.Close(" in ir
                assert "@gown.flate.inflate(" in ir and "@gown.flate.writeTokens(" in ir
            elif path == "tests/pass/go-bzip2.gown":
                assert "@gown.bzip2.reader.Read(" in ir and "@gown.bzip2.inverse(" in ir
                assert "@gown.bzip2.decode(" in ir and "@gown.bzip2.StructuralError.Error(" in ir
            elif path == "tests/pass/go-tar.gown":
                assert "@gown.tar.Reader.Next(" in ir and "@gown.tar.parseHeader(" in ir
                assert "@gown.tar.formatHeader(" in ir and "@gown.tar.Writer.WriteHeader(" in ir
            elif path == "tests/pass/go-zip.gown":
                assert "@gown.zip.readFile(" in ir and "@gown.zip.directory64(" in ir
                assert "@gown.zip.readChunk(" in ir and "@gown.flate.inflate(" in ir
            elif path == "tests/pass/go-zip-writer.gown":
                assert "@gown.zip.createHeader(" in ir and "@gown.zip.entry.Write(" in ir
                assert "@gown.flate.finish(" in ir and "@zip.release(" in ir
            elif path == "tests/pass/go-color.gown":
                assert "@gown.palette.Plan9(" in ir and "@gown.palette.WebSafe(" in ir
                assert "@gown.color.NewPalette(" in ir and "@gown.color.YCbCrToRGB(" in ir
            elif path == "tests/pass/go-image.gown":
                assert "@gown.image.pixelBufferLength(" in ir and "@gown.image.location(" in ir
                assert "@gown.image.NewRGBA64(" in ir and "@gown.image.NewCMYK(" in ir
            elif path == "tests/pass/go-draw.gown":
                assert "@gown.draw.DrawMask(" in ir and "@gown.draw.DrawWithin(" in ir
                assert "@gown.image.NewPaletted(" in ir and "@gown.draw.distribute(" in ir
            elif path == "tests/pass/go-ycbcr.gown":
                assert "@gown.image.NewYCbCr(" in ir and "@gown.image.NewNYCbCrA(" in ir
                assert "@gown.image.newPlanes(" in ir and "@gown.color.RGBA64Model(" in ir
            elif path == "tests/pass/go-png.gown":
                assert "@gown.png.DecodeConfig(" in ir and "@gown.png.verifyChecksum(" in ir
                assert "@gown.crc32.NewIEEE(" in ir and "@gown.color.NewPalette(" in ir
            elif path == "tests/pass/go-pngdecode.gown":
                assert "@gown.png.Decode(" in ir and "@gown.png.readImagePass(" in ir
                assert "@gown.png.paeth(" in ir and "@gown.flate.inflate(" in ir
            elif path == "tests/pass/go-pngencode.gown":
                assert "@gown.png.Encode(" in ir and "@gown.png.EncodePaletted(" in ir
                assert "@gown.png.filterRow(" in ir and "@gown.png.writeChunk(" in ir
            elif path == "tests/pass/go-gif.gown":
                assert "@gown.gif.Decode(" in ir and "@gown.gif.DecodeConfig(" in ir
                assert "@gown.gif.uninterlace(" in ir and "@gown.image.NewPaletted(" in ir
            elif path == "tests/pass/go-gifall.gown":
                assert "@gown.gif.DecodeAll(" in ir and "@gown.gif.readImage(" in ir
                assert "@gown.gif.uninterlace(" in ir and "@gown.gif.config(" in ir
            elif path == "tests/pass/go-gifencode.gown":
                assert "@gown.gif.Encode(" in ir and "@gown.gif.EncodeAll(" in ir
                assert "@gown.gif.EncodePaletted(" in ir and "@gown.gif.writeBlocks(" in ir
            elif path == "tests/pass/go-jpeg.gown":
                assert "@gown.jpeg.DecodeConfig(" in ir and "@gown.jpeg.nextMarker(" in ir
                assert "@gown.jpeg.processSOF(" in ir and "@gown.jpeg.isRGB(" in ir
            elif path == "tests/pass/go-jpegdecode.gown":
                assert "@gown.jpeg.Decode(" in ir and "@gown.jpeg.idct(" in ir
                assert "@gown.jpeg.processSOS(" in ir and "@gown.jpeg.decodeHuffman(" in ir
            elif path == "tests/pass/go-jpegencode.gown":
                assert "@gown.jpeg.Encode(" in ir and "@gown.jpeg.fdct(" in ir
                assert "@gown.jpeg.EncodeGray(" in ir and "@gown.jpeg.EncodeYCbCr(" in ir
            elif path == "tests/pass/go-timeunits.gown":
                assert "@gown.time.Time.Round(" in ir and "@gown.time.Time.ISOWeek(" in ir
                assert "@gown.time.Until(" in ir and "@gown.time.Time.Compare(" in ir
            elif path == "tests/pass/go-duration.gown":
                assert "@gown.time.ParseDuration(" in ir and "@gown.time.FormatDuration(" in ir
                assert "@gown.time.durationDigits(" in ir and "@gown.time.durationUnit(" in ir
            elif path == "tests/pass/go-timelayout.gown":
                assert "@gown.time.Time.AppendFormat(" in ir and "@gown.time.numericZone(" in ir
                assert "@gown.time.token(" in ir and "@gown.time.Parse(" in ir
            elif path == "tests/pass/go-dates.gown":
                assert "@gown.time.Time.AddDate(" in ir and "@gown.time.Time.In(" in ir
                assert "@gown.time.Date(" in ir and "@gown.time.FixedZone(" in ir
            elif path == "tests/pass/go-locparse.gown":
                assert "@gown.time.ParseInLocation(" in ir and "@gown.time.parseIn(" in ir
                assert "@gown.time.lookupName(" in ir and "@gown.time.finishTime(" in ir
            elif path == "tests/pass/go-timewire.gown":
                assert "@gown.time.Time.AppendBinary(" in ir and "@gown.time.Time.MarshalText(" in ir
                assert "@gown.time.Time.UnmarshalJSON(" in ir and "@gown.time.Time.GobDecode(" in ir
            elif path == "tests/pass/go-ticks.gown":
                assert "@gown.time.After(" in ir and "@gown.time.Tick(" in ir
                assert "@gown.time.Sleep(" in ir and "@gown.time.timerChannel(" in ir
            elif path == "tests/pass/go-timers.gown":
                assert "@gown.time.Timer.Reset(" in ir and "@gown.time.Ticker.Stop(" in ir
                assert "@gown.time.timerOutput(" in ir and "@time.change(" in ir
            elif path == "tests/pass/go-timecalc.gown":
                assert "@gown.time.DurationRound(" in ir and "@gown.time.DurationHours(" in ir
                assert "@gown.time.FormatMonth(" in ir and "@gown.time.FormatWeekday(" in ir
                assert "@gown.time.Time.GoString(" in ir
            elif path == "tests/pass/go-parseerror.gown":
                assert "@gown.time.ParseDetailed(" in ir and "@gown.time.ParseInLocationDetailed(" in ir
                assert "@gown.time.parseWithFields(" in ir and "@gown.time.formatParseError(" in ir
            elif path == "tests/pass/go-daylight.gown":
                assert "@gown.time.Time.IsDST(" in ir and "@gown.time.localZoneInfo(" in ir
                assert "@gown.time.hostZone(" in ir
            elif path == "tests/pass/go-locationdata.gown":
                assert "@gown.time.LoadLocation(" in ir and "@gown.time.lookupZone(" in ir
                assert "@gown.time.tzByte(" in ir and "[408468 x i8]" in ir
            elif path == "tests/pass/go-zonebounds.gown":
                assert "@gown.time.Time.ZoneBounds(" in ir and "@gown.time.localBounds(" in ir
                assert "@gown.time.lookupZone(" in ir
            elif path == "tests/pass/go-zonefile.gown":
                assert "@gown.time.LoadLocationFromTZData(" in ir and "@tz.buckets" in ir
                assert "call void @tz.release()" in ir and "call i64 @tz.read(" in ir
            elif path == "tests/pass/go-afterfunc.gown":
                assert "@after.wait(" in ir and "@after.change(" in ir
                assert "@after.new.literal." in ir and "@after.drop.literal." in ir
                assert "@after.new.never(" in ir and "@task.launch.never(" in ir
            elif path == "tests/pass/go-tzdata.gown":
                assert "@llvm.used =" in ir and ir.count("[408468 x i8]") == 1
                assert "@gown.time.LoadLocation(" in ir
            elif path == "tests/pass/go-waitcount.gown":
                assert "call void @gown.sync.WaitGroup.Add(" in ir
                assert "call void @gown.sync.WaitGroup.Done(" in ir and "call void @group.finish(" in ir
                assert "call ptr @gown.sync.share(" in ir and "call void @group.release(" in ir
            elif path == "tests/pass/go-locks.gown":
                assert "call void @gown.sync.Mutex.Lock(" in ir and "call i64 @gown.sync.Mutex.TryLock(" in ir
                assert "call i64 @gown.sync.RWMutex.TryRLock(" in ir and "call ptr @gown.sync.RWMutex.RLocker(" in ir
                assert "call void @gown.sync.rlocker.Unlock(" in ir and "call void @sync.release(" in ir
            elif path == "tests/pass/go-once.gown":
                assert "call i64 @gown.sync.onceEnter(" in ir and "call void @gown.sync.onceDone(" in ir
                assert "call ptr @gown.sync.share(" in ir and "call void @sync.release(" in ir
            elif path == "tests/pass/go-oncefunc.gown":
                assert "call ptr @once.make.answer(" in ir and "call ptr @once.function(" in ir
                assert "call void @once.release(" in ir and "call void @gown.sync.onceDone(" in ir
            elif path == "tests/pass/go-cond.gown":
                assert "call ptr @gown.sync.NewCond(" in ir and "call void @gown.sync.Cond.Wait(" in ir
                assert "call void @gown.sync.Cond.Signal(" in ir and "call void @gown.sync.Cond.Broadcast(" in ir
                assert "call void @cond.release(" in ir and "call ptr @gown.sync.newReadCond(" in ir
            elif path == "tests/pass/go-syncmap.gown":
                assert "call { i64, i64 } @gown.sync.Map.LoadOrStore(" in ir
                assert "call i64 @gown.sync.Map.CompareAndSwap(" in ir and "call i64 @gown.sync.Map.CompareAndDelete(" in ir
                assert "call %buf @gown.sync.mapSnapshot(" in ir and "call void @sync.map.release(" in ir
            elif path == "tests/pass/go-pool.gown":
                assert "call void @gown.sync.Pool.Put(" in ir and "call %buf @gown.sync.Pool.Get(" in ir
                assert "call %buf @gown.sync.Pool.New(" in ir and "call void @sync.pool.release(" in ir
                assert "call void @gown.sync.poolSet(" in ir and "call void @gown.sync.poolClear(" in ir
            elif path == "tests/pass/go-ctxvalue.gown":
                assert "call ptr @gown.context.WithoutCancel(" in ir and "call ptr @gown.context.WithValue(" in ir
                assert "call { i64, i64 } @gown.context.Context.Value(" in ir and "call ptr @gown.context.TODO(" in ir
            elif path == "tests/pass/go-ctxdeadline.gown":
                assert "call { ptr, ptr } @gown.context.WithDeadline(" in ir
                assert "call { %instant, i64 } @gown.context.Context.Deadline(" in ir and "call i64 @time.project(" in ir
            elif path == "tests/pass/go-ctxcause.gown":
                assert "call void @gown.context.cancelCause(" in ir and "call %error @gown.context.Cause(" in ir
                assert "call { ptr, ptr } @gown.context.WithTimeoutCause(" in ir
                assert "call { ptr, ptr } @gown.context.WithDeadlineCause(" in ir
            elif path == "tests/pass/go-ctxafter.gown":
                assert "call i64 @gown.context.stopAfter(" in ir and "call void @after.schedule(" in ir
                assert "@after.pending(" in ir and "call ptr @after.new.never(" in ir
            elif path == "tests/pass/go-atomic.gown":
                assert "atomicrmw add ptr %address, i32 %arg seq_cst" in ir
                assert "call i64 @gown.atomic.Bool.CompareAndSwap(" in ir
                assert "store atomic i64 %arg, ptr %address seq_cst" in ir
            elif path == "tests/pass/go-atomicvalue.gown":
                assert "call i64 @gown.internal.atomicValueInit(" in ir and "call i1 @atomic.publish(" in ir
                assert "cmpxchg ptr %data, i64 %old, i64 %new seq_cst seq_cst" in ir
            elif path == "tests/pass/go-atomicptr.gown":
                assert "atomicrmw xchg ptr %field, ptr %next seq_cst" in ir
                assert "call void @atomic.pointer.release(" in ir and "call ptr @gown.sync.share(ptr %field)" in ir
            elif path == "tests/pass/go-testing.gown":
                assert "call i64 @gown.testing.Testing()" in ir and "call i64 @gown.testing.Coverage()" in ir
                assert "call void @gown.method.0.Fail(" in ir
            elif path == "tests/pass/go-testtb.gown":
                assert "store ptr @gown.method.0.Failed," in ir and "call %buf @gown.testing.runningTestName()" in ir
                assert "call %buf @gown.testing.joinLog(" in ir
            elif path == "tests/pass/go-testattr.gown":
                assert "store ptr @gown.method.0.Attr," in ir and "call i64 @gown.unicode.IsSpace(" in ir
                assert "call %buf @gown.strconv.Quote(" in ir
            elif path == "tests/pass/go-testhelper.gown":
                assert "call void @gown.testing.enterFrame(ptr %test.state." in ir
                assert ir.count("call void @gown.testing.enterFrame(") == ir.count("call void @gown.testing.leaveFrame(")
            elif path == "tests/pass/go-testexit.gown":
                assert "call i64 @gown.testing.testStopped(" in ir
                assert "call i64 @gown.internal.testStoppedTB(" in ir
            elif path == "tests/pass/go-testformat.gown":
                assert "call %buf @gown.fmt.Sprintf(" in ir
                assert "call void @gown.method.0.Skipf(" in ir
            elif path == "tests/pass/go-testcleanup.gown":
                assert "call void @gown.internal.testing.pushTB(" in ir
                assert "call void @gown.internal.testing.invokeCleanup(" in ir
                assert "call void @once.release(ptr %object)" in ir
            elif path == "tests/pass/go-testcontext.gown":
                assert "call ptr @gown.internal.testing.testContext(" in ir
                assert "call void @gown.internal.testing.cancelTestContext(" in ir
            elif path == "tests/pass/go-byte-split.gown":
                assert "@gown.bytes.SplitAfterN(" in ir and "@gown.bytes.Join(" in ir
            elif path == "tests/pass/go-byte-search.gown":
                assert "@gown.bytes.TrimFunc(" in ir and "@gown.bytes.Runes(" in ir
            elif path == "tests/pass/go-replace.gown":
                assert "@gown.strings.Replace(" in ir and "@gown.bytes.Repeat(" in ir
            elif path == "tests/pass/go-fold.gown":
                assert "@gown.strings.EqualFold(" in ir and "@gown.bytes.EqualFold(" in ir
            elif path == "tests/pass/go-string-search.gown":
                assert "@gown.strings.TrimFunc(" in ir and "@gown.strings.IndexRune(" in ir
            elif path == "tests/pass/go-case.gown":
                assert "@gown.strings.Map(" in ir and "@gown.filepath.HasPrefix(" in ir
            elif path == "tests/pass/go-utf8.gown":
                assert "@gown.utf8.EncodeRune(" in ir and "@gown.utf8.DecodeLastRune(" in ir
            elif path == "tests/pass/go-unicode.gown":
                assert "@gown.unicode.To(" in ir and ir.count("@.unicode.cases = private constant") == 1
                assert "@gown.unicode.IsDigit(" in ir and ir.count("@.unicode.categories = private constant") == 1
            elif path == "tests/pass/go-path-join.gown":
                assert "@gown.path.Join(" in ir and ir.count("call %buf @gown.step(") == 3
            elif path == "tests/pass/go-path-match.gown":
                assert "@gown.path.Match(" in ir and ir.count("@.bad_pattern = private constant") == 1
            elif path == "tests/pass/go-sni.gown":
                assert "@gown.local.0.Select(" in ir and "@gown.local.0.getCertificateForName(" in ir
            elif path == "tests/pass/go-split.gown":
                assert all(f"@gown.strings.{op}(" in ir for op in ("Join", "Split", "SplitN", "SplitAfter", "SplitAfterN", "Fields"))
            elif path == "tests/pass/go-flags.gown":
                assert "@gown.flag.find(" in ir and "@gown.strconv.ParseInt(" in ir
            elif path == "tests/pass/go-parse-values.gown":
                assert all(f"@gown.strconv.{op}(" in ir for op in ("ParseInt", "ParseUint", "ParseBool", "FormatBool", "AppendBool", "FormatInt", "FormatUint", "Itoa"))
            elif path == "tests/pass/go-file-server.gown":
                assert "call void @gown.http.ServeMux.Handle(" in ir and "@gown.os.Open(" in ir and "@socket(" not in ir
            elif path == "tests/pass/go-content-type.gown":
                assert "call %buf @gown.http.DetectContentType(" in ir and "@socket(" not in ir
            elif path == "tests/pass/go-http-redirect.gown":
                assert "call void @gown.http.Redirect(" in ir and "@socket(" not in ir
            elif path == "tests/pass/go-http-status.gown":
                assert "call %buf @gown.http.StatusText(" in ir and "@socket(" not in ir
            elif path == "tests/pass/go-string-ops.gown":
                assert "call %buf @gown.string.concat(" in ir and "call i64 @gown.string.compare(" in ir
            elif path == "tests/pass/go-reflect.gown":
                assert ir.count("call i64 @gown.visit(") == 4 and "call i64 @gown.string.equal(" in ir
            elif path == "tests/pass/string-results.gown":
                assert ir.count("call %buf @gown.owned(") == 2 and "call i64 @gown.string.equal(" in ir
            elif path == "tests/pass/go-template.gown":
                assert "@gown.text$template.HTMLEscape(" in ir and "@gown.text$template.HTMLEscapeString(" in ir
                assert "@gown.text$template.evalCall(" in ir and "@gown.text$template.validateType(" in ir
            elif path == "tests/pass/go-assign.gown":
                assert ir.count("call i64 @gown.index(") == 2
                assert ir.count("call i64 @gown.mask(") == 1
            elif path == "tests/pass/go-multipart.gown":
                assert "@gown.multipart.NewReader(" in ir and "@gown.multipart.delimiter(" in ir
            elif path == "tests/pass/go-os-errors.gown":
                assert "@gown.os.IsPermission(" in ir and "@file.cause(" in ir
            elif path == "tests/pass/go-time-format.gown":
                assert "@gown.time.Parse(" in ir and "@gown.time.Time.Format(" in ir
            elif path == "tests/pass/go-calendar.gown":
                assert "@gown.time.Time.Date(" in ir and "@gown.time.hostZone(" in ir
            elif path == "tests/pass/go-time.gown":
                assert "@chan.make(i64 2, i64 6, ptr null)" in ir
                assert "call %instant @clock.wall(" in ir
            elif path == "tests/pass/go-time-layouts.gown":
                assert ir.count("call void @gown.expect(") == 15
            elif path == "tests/pass/sql-exec.gown":
                assert "call %error @gown.sql.checkArgument(" in ir
                for op in ("DB.Exec", "Result.LastInsertId", "Result.RowsAffected"):
                    assert f"@gown.sql.{op}(" in ir
            elif path == "tests/pass/go-asn1.gown":
                for op in ("parseTagAndLength", "Marshal", "Unmarshal"):
                    assert f"@gown.asn1.{op}(" in ir
            elif path == "tests/pass/go-pem.gown":
                for op in ("getLine", "Decode", "Encode", "EncodeToMemory"):
                    assert f"@gown.pem.{op}(" in ir
            elif path == "tests/pass/go-mime.gown":
                for op in ("ParseMediaType", "FormatMediaType", "combine", "decodePart", "TypeByExtension"):
                    assert f"@gown.mime.{op}(" in ir
            elif path == "tests/pass/go-fmt.gown":
                for op in ("Sprint", "Sprintf", "Sprintln", "integer"):
                    assert f"@gown.fmt.{op}(" in ir
            elif path == "tests/pass/go-filepath.gown":
                for op in ("Clean", "Rel", "SplitList", "Split", "Join", "Base", "Dir", "Ext",
                           "VolumeName", "IsAbs", "FromSlash", "ToSlash"):
                    assert f"@gown.filepath.{op}(" in ir
            elif path == "tests/pass/go-base32.gown":
                for alphabet in ("StdEncoding", "HexEncoding"):
                    for op in ("Encode", "EncodeToString"):
                        assert f"@gown.base32.{alphabet}.{op}(" in ir
                assert "@gown.errors.As.base32(" in ir
            elif path == "tests/pass/go-base64.gown":
                for alphabet in ("StdEncoding", "URLEncoding"):
                    for op in ("Encode", "Decode", "EncodeToString", "DecodeString", "EncodedLen", "DecodedLen"):
                        assert f"@gown.base64.{alphabet}.{op}(" in ir
                assert "@gown.errors.As.base64(" in ir
            elif path == "tests/pass/go-ascii85.gown":
                for name in ("MaxEncodedLen", "Encode", "Decode"):
                    assert f"@gown.ascii85.{name}(" in ir
            elif path == "tests/pass/go-escape.gown":
                for name in ("html.EscapeString", "url.QueryEscape", "url.QueryUnescape"):
                    assert f"@gown.{name}(" in ir
            elif path in ("examples/closure.gown", "tests/pass/nested-capture.gown", "tests/pass/joined-capture.gown"):
                assert "call void @task.launch.literal." in ir
            elif path == "examples/wait-group.gown":
                assert "call void @gown.sync.WaitGroup.Wait(" in ir
            elif path in ("examples/defer.gown", "examples/cancel.gown", "tests/pass/deadlines.gown"):
                assert "@time.observe(" in ir and "call void @gown.context.cancel(" in ir
            elif path in ("examples/select.gown", "tests/pass/select-workers.gown", "tests/pass/select-owners.gown", "tests/pass/select-evaluation.gown"):
                assert "call i64 @choice.run(" in ir and "@choice.pending" in ir
            elif path in ("examples/channels.gown", "tests/pass/channel-queue.gown",
                        "examples/channel-transfer.gown", "tests/pass/channel-buffered.gown", "tests/pass/channel-payloads.gown",
                        "examples/worker.gown", "tests/pass/channel-workers.gown"):
                assert "call void @chan.send(" in ir and "call void @chan.close(" in ir
                assert "call i64 @chan.receive(" in ir
            elif path in ("examples/byte-order.gown", "examples/write-word.gown", "examples/append-word.gown"):
                # The stream reader brings in io helpers with separate allocations.
                # Fixed-width methods still use the caller's storage.
                main = ir.split("define i32 @main()", 1)[1].split("\n}", 1)[0]
                assert main.count("call %buf @buf.make(") == 1
                methods = re.findall(r"^define [^\n]*@gown\.binary\.(?:Little|Big)Endian\..*?\n}", ir, re.M | re.S)
                assert methods and all("call %buf @buf.make(" not in method for method in methods)
                if path == "examples/append-word.gown":
                    for order in ("LittleEndian", "BigEndian"):
                        assert main.count(f"call %buf @gown.binary.{order}.AppendUint32(") == 1
                else:
                    assert main.count("call void @buf.drop(") == 1
                    assert "AppendUint32" not in main
            elif path not in ("tests/pass/zero-int.gown", "tests/pass/zero-byte.gown", "examples/index-byte.gown", "tests/pass/byte-values.gown", "tests/pass/trim-bytes-update.gown", "examples/trim-bytes.gown", "examples/trim-space.gown", "examples/text-slices.gown", "tests/pass/text-path.gown", "examples/text-views.gown", "tests/pass/switch-cleanup.gown", "examples/short-circuit.gown", "tests/pass/short-cleanup.gown", "examples/compare-func.gown", "examples/predicate-search.gown", "tests/pass/clone-bounds.gown", "examples/string-clone.gown", "examples/string-search.gown", "examples/atoi.gown", "examples/if-results.gown", "examples/discard-results.gown", "examples/extrema.gown", "examples/stable-sort.gown", "examples/comparator.gown", "examples/binary-search.gown", "examples/deferred-cleanup.gown", "examples/fallible-cleanup.gown", "tests/pass/close-paths.gown",
                            "examples/named-results.gown", "examples/bytes.gown", "tests/pass/drop-fields.gown", "examples/file-record.gown", "examples/imports.gown", "tests/pass/slices.gown",
                            "examples/sql.gown", "tests/pass/sql-rows.gown",
                            "examples/http.gown", "tests/pass/http-routes.gown",
                            "examples/first-line.gown", "tests/pass/scanner.gown",
                            "examples/load-user.gown", "tests/pass/owned-record.gown", "examples/read-file.gown", "tests/pass/strings.gown",
                            "tests/pass/results.gown", "examples/json.gown", "examples/json-uint32.gown",
                            "examples/maps.gown", "tests/pass/map-join.gown", "tests/pass/map-min.gown", "tests/pass/map-end.gown", "tests/pass/map-partial.gown", "tests/pass/map-bounds.gown", "examples/map-predicate.gown", "examples/map-copy.gown", "examples/map-equal.gown", "examples/map-clone.gown", "tests/pass/map-keys.gown",
                            "tests/pass/clone-subranges.gown", "examples/mutable-slices.gown", "tests/pass/returned-bounds.gown", "examples/subranges.gown", "examples/range.gown", "tests/pass/range-cleanup.gown",
                            "examples/packages.gown", "examples/buffers.gown", "examples/copy.gown", "examples/copy-string.gown",
                            "tests/pass/cleanup-order.gown", "tests/pass/field-view.gown", "tests/pass/view-origin.gown", "tests/pass/view-results.gown", "examples/views.gown", "tests/pass/cleanup.gown"):
                assert "@calloc" not in ir and "@malloc" not in ir, path
            assert invoke(cli,"run",path,*args).stdout == stdout, path
            ll,exe = root/f"{i}.ll",root/f"{i}-native"
            ll.write_text(ir,encoding="utf8")
            invoke(clang,"-O0","-Wno-override-module",ll,"-o",exe)
            assert invoke(exe).stdout == stdout,path
            if path in INTERFACE_PROGRAMS or path in RECORD_PROGRAMS or path in MAP_PROGRAMS or path in OWNER_PROGRAMS or path in ("tests/pass/go-testcontext.gown", "tests/pass/go-testcleanup.gown", "tests/pass/go-testformat.gown", "tests/pass/go-testexit.gown", "tests/pass/go-testhelper.gown", "tests/pass/go-testattr.gown", "tests/pass/go-testtb.gown", "tests/pass/go-testing.gown", "tests/pass/go-atomicptr.gown", "tests/pass/go-atomicvalue.gown", "tests/pass/go-atomic.gown", "tests/pass/go-ctxafter.gown", "tests/pass/go-ctxcause.gown", "tests/pass/go-ctxdeadline.gown", "tests/pass/go-ctxvalue.gown", "tests/pass/go-pool.gown", "tests/pass/go-syncmap.gown", "tests/pass/go-cond.gown", "tests/pass/go-oncefunc.gown", "tests/pass/go-once.gown", "tests/pass/go-locks.gown", "tests/pass/go-waitcount.gown", "tests/pass/go-tzdata.gown", "tests/pass/go-afterfunc.gown", "tests/pass/go-zonefile.gown", "tests/pass/go-zonebounds.gown", "tests/pass/go-locationdata.gown", "tests/pass/go-daylight.gown", "tests/pass/go-parseerror.gown", "tests/pass/go-timecalc.gown", "tests/pass/go-timers.gown", "tests/pass/go-ticks.gown", "tests/pass/go-timewire.gown", "tests/pass/go-locparse.gown", "tests/pass/go-dates.gown", "tests/pass/go-timelayout.gown", "tests/pass/go-duration.gown", "tests/pass/go-timeunits.gown", "tests/pass/go-jpegencode.gown", "tests/pass/go-jpegdecode.gown", "tests/pass/go-jpeg.gown", "tests/pass/go-gifencode.gown", "tests/pass/go-gifall.gown", "tests/pass/go-gif.gown", "tests/pass/go-pngencode.gown", "tests/pass/go-pngdecode.gown", "tests/pass/go-png.gown", "tests/pass/go-ycbcr.gown", "tests/pass/go-draw.gown", "tests/pass/go-image.gown", "tests/pass/go-color.gown", "tests/pass/go-zip-writer.gown", "tests/pass/go-zip.gown", "tests/pass/go-tar.gown", "tests/pass/go-bzip2.gown", "tests/pass/go-gzip.gown", "tests/pass/go-zlib.gown", "tests/pass/go-deflate.gown", "tests/pass/go-flate.gown", "tests/pass/go-lzw.gown", "tests/pass/go-gob.gown", "tests/pass/go-json-v2.gown", "tests/pass/go-template-parse.gown", "tests/pass/go-text-scanner.gown", "tests/pass/go-tabwriter.gown", "tests/pass/go-jsontext-canonical.gown", "tests/pass/go-jsontext-value.gown", "tests/pass/go-jsontext-quote.gown", "tests/pass/go-template-escape.gown", "tests/pass/go-regexp-replace.gown", "tests/pass/go-regexp-captures.gown", "tests/pass/go-regexp-find.gown", "tests/pass/go-regexp-match.gown", "tests/pass/go-regexp.gown", "tests/pass/go-csv-batch.gown", "tests/pass/go-csv-reader.gown", "tests/pass/go-csv-writer.gown", "tests/pass/go-json-indent.gown", "tests/pass/go-json-valid.gown", "tests/pass/go-record-slice.gown", "tests/pass/go-xml-tokens.gown", "tests/pass/go-xml-escape.gown", "tests/pass/go-expand.gown", "tests/pass/go-fs-walk.gown", "tests/pass/go-fs-stat.gown", "tests/pass/go-fs-glob.gown", "tests/pass/go-embed-open.gown", "tests/pass/go-embed-dir.gown", "tests/pass/go-embedded.gown", "tests/pass/go-environment.gown", "tests/pass/go-reader-owned.gown", "tests/pass/go-reader-windows.gown", "tests/pass/go-buffered-reader.gown", "tests/pass/go-stream-errors.gown", "tests/pass/go-buffered-writer.gown", "tests/pass/go-scanner-buffer.gown", "tests/pass/go-scanner-split.gown", "tests/pass/go-split-funcs.gown", "tests/pass/go-discard.gown", "tests/pass/go-offset.gown", "tests/pass/go-nop-closer.gown", "tests/pass/go-io-writers.gown", "tests/pass/go-local-path.gown", "tests/pass/go-fs.gown", "tests/pass/go-default-log.gown", "tests/pass/go-logger.gown", "tests/pass/go-flag-numbers.gown", "tests/pass/go-fmt-output.gown", "tests/pass/go-quotes.gown", "tests/pass/go-append-numbers.gown", "tests/pass/go-error-inspection.gown", "tests/pass/go-iter-entries.gown", "tests/pass/go-iter-pull.gown", "tests/pass/go-cmp-or.gown", "tests/pass/go-special-case.gown", "tests/pass/go-builder.gown", "tests/pass/go-cuts.gown", "tests/pass/generic-method.gown", "examples/bits.gown", "examples/widths.gown", "examples/packets.gown",
                        "examples/floats.gown", "examples/decimal.gown", "tests/pass/go-decimals.gown", "tests/pass/go-formats.gown", "tests/pass/float-owner.gown"):
                invoke(clang,"-O2","-Wno-override-module",ll,"-o",exe)
                assert invoke(exe).stdout == stdout,path
        # A missing backend makes any attempt to invoke Clang observable.
        no_backend = dict(os.environ, GOWN_CLANG=str(root/"missing-clang"))
        malformed = root / "invalid-utf8.gown"
        malformed.write_bytes("package main\r\n// λ ".encode("utf-8") + b"\xff\r\nfunc main() {}\n")
        for action in ["check", "emit-llvm", "build", "run"]:
            bad_exe = root / "invalid-utf8"
            flags = ["-o", bad_exe] if action == "build" else []
            r = invoke(cli, action, malformed, *flags, fail=True, env=no_backend)
            assert f"{malformed}:2:7: E001: invalid UTF-8" in r.stderr and "0xFF" in r.stderr, r
            assert not bad_exe.exists() and not r.stdout, r
        for name,(line,code) in FAIL.items():
            path = f"tests/fail/{name}.gown"
            output = root / f"invalid-{name}"
            reports = []
            for action in ["check", "emit-llvm", "build", "run"]:
                flags = ["-o", output] if action == "build" else []
                r = invoke(cli, action, path, *package_flags(path), *flags, fail=True, env=no_backend)
                assert r.stderr.startswith(f"{path}:{line}:") and code in r.stderr, r
                assert not r.stdout and not output.exists() and "^" in r.stderr, r
                assert Path(path).read_text().splitlines()[line-1] in r.stderr, r
                reports.append(r.stderr)
            assert len(set(reports)) == 1, reports
            if name in SEQUENCE_NOTES:
                assert f"note: {path}:{SEQUENCE_NOTES[name]}" in reports[0], reports[0]
            if name == "binary-value":
                assert reports[0].startswith(f"{path}:10:15: E107: integer division by zero")
            if name == "byte-known-suffix":
                assert reports[0].startswith(f"{path}:9:14: E107: integer division by zero")
            if name in ("byte-join", "byte-prefix-order", "byte-pattern-suffix"):
                assert reports[0].startswith(f"{path}:10:14: E107: integer division by zero")
            if name in ("binary-neighbor", "byte-copy-hole"):
                assert reports[0].startswith(f"{path}:8:14: E107: integer division by zero")
            if name == "append-saved-end":
                assert reports[0].startswith(f"{path}:8:9: E104: index reaches or exceeds the length after append")
                assert f"note: {path}:7:9: this append sets the new length" in reports[0]
            if name == "append-length-limit":
                assert reports[0].startswith(f"{path}:7:11: E105: buffer length 1152921504606846972 "
                                             "plus 4 would exceed 1152921504606846975 elements")
                assert "reduce the buffer length before appending" in reports[0]
            if name == "binary-append-loan":
                assert reports[0].startswith(f"{path}:8:41: E201: cannot move 'packet' during a shared borrow")
                assert f"note: {path}:7:2: shared borrow starts here" in reports[0]
                assert f"note: {path}:9:10: borrow is still needed here" in reports[0]
            if name == "binary-write-short":
                assert reports[0].startswith(f"{path}:7:29: E104: binary.BigEndian.PutUint32 requires 4 bytes, destination has at most 3")
                assert f"note: {path}:6:2: the destination is bound here" in reports[0]
            if name == "binary-short":
                assert reports[0].startswith(f"{path}:7:41: E104: binary.LittleEndian.Uint32 requires 4 bytes, input has at most 3")
                assert f"note: {path}:6:2: the input is bound here" in reports[0]
            if name == "byte-pattern-count":
                assert reports[0].startswith(f"{path}:11:15: E107: integer division by zero")
            if name == "byte-sparse-trim":
                assert reports[0].startswith(f"{path}:10:10: E104: index 1 is out of bounds for length 1")
            if name == "byte-sparse-search":
                assert reports[0].startswith(f"{path}:10:10: E104: index -1 is out of bounds for length 6")
            if name == "byte-copy-neighbor":
                assert reports[0].startswith(f"{path}:7:15: E107: integer division by zero")
            if name == "byte-copy-search":
                assert reports[0].startswith(f"{path}:10:14: E107: integer division by zero")
                assert f"note: {path}:9:7: bytes.IndexByte returns 2" in reports[0]
            if name == "byte-append-search":
                assert f"note: {path}:8:9: bytes.IndexByte returns 1" in reports[0]
            if name == "byte-append-range":
                assert reports[0].startswith(f"{path}:6:22: E105: byte value 256 is outside 0..=255")
            if name == "byte-edit-search":
                assert f"note: {path}:10:8: bytes.IndexByte returns 2" in reports[0]
                assert reports[0].startswith(f"{path}:11:14: E107: integer division by zero")
            if name == "byte-neighbor":
                assert reports[0].startswith(f"{path}:8:15: E107: integer division by zero")
            if name in ("byte-append", "reverse-zero", "sort-zero"):
                assert reports[0].startswith(f"{path}:9:15: E107: integer division by zero")
            if name == "callback-width":
                assert f"note: {path}:7:" in reports[0] and "declared here as func(int, int) int" in reports[0]
                assert "callback input 2 requires 'uint32', found 'int'" in reports[0]
            if name == "cleanup-twice":
                assert "cleanup consumes 'job' here, even on error" in reports[0]
            if name == "cleanup-after":
                assert "register cleanup first" in reports[0]
            if name == "generic-predicate":
                assert f"note: {path}:4:" in reports[0] and "expected callback result 'bool', found 'int'" in reports[0]
            if name == "search-nested":
                assert "bytes.Compare returns 0 because the inputs compare equal" in reports[0]
            if name in ("callback-ambiguous", "callback-conflict", "generic-callback-input", "explicit-callback", "abi-predicate-result", "zero-count-end", "pattern-length", "search-split", "trim-bytes-loan", "trim-space-loan", "text-split", "text-slice-return", "text-view-local", "text-view-loan", "switch-default", "switch-case", "switch-move", "window-size", "interval-arguments", "returned-tail", "mutable-slice", "mutable-conflict", "slice-offset", "slice-borrow", "range-array", "range-loan", "copy-end", "copy-alias", "map-min-index", "map-min-length", "map-end", "map-predicate-result", "map-copy-alias", "map-equal-move", "map-clone-loan", "empty-min", "compare-constraint", "generic-forward", "offset-array", "bound-limit", "wide-size", "narrow-end", "reduced-size", "stable-loan", "make-offset", "generic-input-alias", "saved-allocation", "offset-size", "offset-end", "callback-eighth", "capacity-source", "make-capacity", "make-size", "short-move", "make-end", "compare-func-loan", "predicate-loan", "clone-end", "string-clone-loan", "comparator-loan", "saved-length", "generic-callback", "abi-array-alias", "close-reserved", "close-loan", "close-moved", "result-duplicate", "result-moved", "result-shadow", "const-repeat", "const-cycle", "const-write", "bytes-reset", "set-duplicate", "set-mismatch", "abi-field-loan", "drop-moved", "drop-direct", "file-partial-move", "file-field", "alias-import", "slice-alias", "generic-alias", "callback-escape", "abi-alias", "moved", "escape", "alias", "argument", "view", "writer-escape", "request-escape", "sql-out", "sql-moved", "http-header"):
                assert "note: " in reports[0] and "help: " in reports[0], reports[0]
            if name == "request-escape":
                assert "worker could outlive captured HTTP request 'r'" in reports[0], reports[0]
        out = root/"output with spaces"
        invoke(cli, "build","examples/hello.gown","-o",out)
        assert invoke(out).stdout == PASS["examples/hello.gown"]
        invoke(cli, "build","examples/counter.gown","-o",out,fail=True)
        assert invoke(out).stdout == PASS["examples/hello.gown"]
        bad=root/"bad"
        invoke(cli, "build","tests/fail/alias.gown","-o",bad,fail=True)
        assert not bad.exists()
    print(f"native O0/O2: {len(PASS)} passed | diagnostics: {len(FAIL)+1} passed | output checks passed")

if __name__ == "__main__":
    main()
