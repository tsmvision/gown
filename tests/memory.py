"""Count allocations, ownership transfers and releases in compiler-generated IR."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
CLANG = os.getenv("GOWN_CLANG", "clang")
PACKAGE_FLAGS = {
    "examples/streams.gown": ["--package-root", "examples/local"],
    "examples/queue.gown": ["--package-root", "examples/local"],
    "tests/pass/go-queue.gown": ["--package-root", "examples/local"],
    "examples/local/regions.gown": ["--package-root", "examples/local"],
    "examples/local/records.gown": ["--package", "demo/tickets=examples/local/tickets.gown"],
}
CASES = [
    ("examples/interfaces.gown", "acquired=1 released=1 resized=0", False),
    ("examples/streams.gown", "acquired=3 released=3 resized=0", False),
    ("tests/pass/go-copy-buffer.gown", "acquired=3 released=3 resized=0", False),
    ("examples/queue.gown", "acquired=16 released=16 resized=0", False),
    ("examples/generic-records.gown", "acquired=11 released=11 resized=0", False),
    ("tests/pass/go-queue.gown", "acquired=11 released=11 resized=0", False),
    ("tests/pass/map-growth.gown", "acquired=68 released=68 resized=4", False),
    ("tests/pass/map-growth.gown", "acquired=10 released=0 resized=0", ("GOWN_TEST_FAIL_RESIZE_AT", "1")),
    ("tests/pass/map-owned-key.gown", "acquired=6 released=6 resized=0", False),
    ("tests/pass/map-numeric.gown", "acquired=6 released=6 resized=0", False),
    # Three records each own text and bytes. One dynamic key and the table
    # bring the total to eight. Taking and reinserting an item must be free.
    ("tests/pass/map-records.gown", "acquired=8 released=8 resized=0", False),
    ("examples/owners.gown", "acquired=43 released=43 resized=4", False),
    ("examples/nested.gown", "acquired=10 released=10 resized=0", False),
    ("tests/pass/go-clone.gown", "acquired=8 released=8 resized=0", False),
    ("tests/pass/go-map-iterations.gown", "acquired=166 released=166 resized=21", False),
    ("tests/pass/go-slice-consumers.gown", "acquired=36 released=36 resized=5", False),
    ("tests/pass/go-part-sequences.gown", "acquired=76 released=76 resized=19", False),
    ("tests/pass/go-cuts.gown", "acquired=68 released=68 resized=0", False),
    # io.WriteString dispatches to Builder.WriteString without staging bytes.
    ("tests/pass/go-builder.gown", "acquired=143 released=143 resized=0", False),
    ("tests/pass/go-special-case.gown", "acquired=24 released=24 resized=0", False),
    ("tests/pass/go-cmp-or.gown", "acquired=10 released=10 resized=0", False),
    ("tests/pass/go-iter-pull.gown", "acquired=3 released=3 resized=0", False),
    ("tests/pass/go-iter-entries.gown", "acquired=29 released=29 resized=1", False),
    ("tests/pass/go-error-inspection.gown", "acquired=11 released=11 resized=0", False),
    ("tests/pass/go-append-numbers.gown", "acquired=681 released=681 resized=301", False),
    ("tests/pass/go-quotes.gown", "acquired=84 released=84 resized=48", False),
    ("tests/pass/go-fmt-output.gown", "acquired=29 released=29 resized=24", False),
    ("tests/pass/go-flag-numbers.gown", "acquired=156 released=156 resized=21", False),
    ("tests/pass/go-logger.gown", "acquired=61 released=61 resized=44", False),
    ("tests/pass/go-default-log.gown", "acquired=31 released=31 resized=34", False),
    ("tests/pass/go-fs.gown", "acquired=21 released=21 resized=0", False),
    ("tests/pass/go-local-path.gown", "acquired=34 released=34 resized=0", False),
    ("tests/pass/go-io-writers.gown", "acquired=6 released=6 resized=0", False),
    ("tests/pass/go-nop-closer.gown", "acquired=9 released=9 resized=0", False),
    ("tests/pass/go-offset.gown", "acquired=2 released=2 resized=0", False),
    ("tests/pass/go-discard.gown", "acquired=9 released=9 resized=3", False),
    ("tests/pass/go-split-funcs.gown", "acquired=11 released=11 resized=0", False),
    ("tests/pass/go-scanner-split.gown", "acquired=10 released=10 resized=0", False),
    ("tests/pass/go-scanner-buffer.gown", "acquired=11 released=11 resized=0", False),
    ("tests/pass/go-buffered-writer.gown", "acquired=13 released=13 resized=1", False),
    ("tests/pass/go-stream-errors.gown", "acquired=6 released=6 resized=0", False),
    ("tests/pass/go-buffered-reader.gown", "acquired=9 released=9 resized=0", False),
    ("tests/pass/go-reader-windows.gown", "acquired=5 released=5 resized=0", False),
    ("tests/pass/go-reader-owned.gown", "acquired=42 released=42 resized=1", False),
    ("tests/pass/go-environment.gown", "acquired=25 released=25 resized=11", False),
    ("tests/pass/go-embedded.gown", "acquired=3 released=3 resized=0", False),
    ("tests/pass/go-embed-dir.gown", "acquired=151 released=151 resized=2", False),
    ("tests/pass/go-embed-open.gown", "acquired=69 released=69 resized=0", False),
    ("tests/pass/go-fs-glob.gown", "acquired=494 released=494 resized=22", False),
    ("tests/pass/go-fs-stat.gown", "acquired=169 released=169 resized=0", False),
    ("tests/stdlib/fs-walk-depth.gown", "acquired=13922 released=13922 resized=1020", False),
    ("tests/pass/go-fs-walk.gown", "acquired=145 released=145 resized=5", False),
    ("tests/pass/go-expand.gown", "acquired=113 released=113 resized=56", False),
    ("tests/pass/go-xml-escape.gown", "acquired=31 released=31 resized=0", False),
    ("tests/pass/go-xml-tokens.gown", "acquired=35 released=35 resized=0", False),
    ("tests/pass/go-record-slice.gown", "acquired=40 released=40 resized=35", False),
    ("tests/pass/go-json-valid.gown", "acquired=118 released=118 resized=41", False),
    ("tests/pass/go-json-indent.gown", "acquired=64 released=64 resized=15", False),
    ("tests/pass/go-csv-writer.gown", "acquired=35 released=35 resized=0", False),
    ("tests/pass/go-csv-reader.gown", "acquired=78 released=78 resized=20", False),
    ("tests/pass/go-csv-batch.gown", "acquired=96 released=96 resized=18", False),
    ("tests/pass/go-regexp.gown", "acquired=17 released=17 resized=0", False),
    ("tests/pass/go-regexp-match.gown", "acquired=248 released=248 resized=0", False),
    ("tests/pass/go-regexp-find.gown", "acquired=98 released=98 resized=12", False),
    ("tests/pass/go-regexp-captures.gown", "acquired=111 released=111 resized=19", False),
    ("tests/pass/go-regexp-replace.gown", "acquired=155 released=155 resized=37", False),
    ("tests/pass/go-template-escape.gown", "acquired=291 released=291 resized=18", False),
    ("tests/pass/go-jsontext-quote.gown", "acquired=72 released=72 resized=38", False),
    ("tests/pass/go-jsontext-value.gown", "acquired=440 released=440 resized=172", False),
    ("tests/pass/go-jsontext-canonical.gown", "acquired=935 released=935 resized=289", False),
    ("tests/pass/go-tabwriter.gown", "acquired=112 released=112 resized=50", False),
    ("tests/pass/go-text-scanner.gown", "acquired=168 released=168 resized=3", False),
    ("tests/pass/go-template-parse.gown", "acquired=238 released=238 resized=28", False),
    ("tests/pass/go-json-v2.gown", "acquired=359 released=359 resized=161", False),
    ("tests/pass/go-gob.gown", "acquired=159 released=159 resized=0", False),
    ("tests/pass/go-lzw.gown", "acquired=122 released=122 resized=5", False),
    ("tests/pass/go-flate.gown", "acquired=312 released=312 resized=0", False),
    ("tests/pass/go-deflate.gown", "acquired=251 released=251 resized=38", False),
    ("tests/pass/go-zlib.gown", "acquired=370 released=370 resized=60", False),
    ("tests/pass/go-gzip.gown", "acquired=438 released=438 resized=63", False),
    ("tests/pass/go-bzip2.gown", "acquired=311 released=311 resized=9", False),
    ("tests/pass/go-zip.gown", "acquired=188 released=188 resized=5", False),
    ("tests/pass/go-zip-writer.gown", "acquired=178 released=178 resized=10", False),
    ("tests/pass/go-color.gown", "acquired=4 released=4 resized=0", False),
    ("tests/pass/go-image.gown", "acquired=60 released=60 resized=15", False),
    ("tests/pass/go-draw.gown", "acquired=9 released=9 resized=0", False),
    ("tests/pass/go-ycbcr.gown", "acquired=28 released=28 resized=0", False),
    ("tests/pass/go-png.gown", "acquired=52 released=52 resized=0", False),
    ("tests/pass/go-pngdecode.gown", "acquired=112 released=112 resized=0", False),
    ("tests/pass/go-pngencode.gown", "acquired=231 released=231 resized=0", False),
    ("tests/pass/go-gif.gown", "acquired=83 released=83 resized=0", False),
    ("tests/pass/go-gifall.gown", "acquired=91 released=91 resized=6", False),
    ("tests/pass/go-gifencode.gown", "acquired=152 released=152 resized=6", False),
    ("tests/pass/go-jpeg.gown", "acquired=105 released=105 resized=0", False),
    ("tests/pass/go-jpegdecode.gown", "acquired=250 released=250 resized=0", False),
    ("tests/pass/go-jpegencode.gown", "acquired=104 released=104 resized=0", False),
    ("tests/pass/go-timeunits.gown", "acquired=6 released=6 resized=10", False),
    ("tests/pass/go-duration.gown", "acquired=21 released=21 resized=24", False),
    ("tests/pass/go-timelayout.gown", "acquired=43 released=43 resized=81", False),
    ("tests/pass/go-dates.gown", "acquired=16 released=16 resized=15", False),
    ("tests/pass/go-locparse.gown", "acquired=19 released=19 resized=3", False),
    ("tests/pass/go-timewire.gown", "acquired=23 released=23 resized=49", False),
    ("tests/pass/go-ticks.gown", "acquired=5 released=5 resized=0", False),
    ("tests/pass/go-timers.gown", "acquired=5 released=5 resized=0", False),
    ("tests/pass/go-timecalc.gown", "acquired=15 released=15 resized=19", False),
    ("tests/pass/go-parseerror.gown", "acquired=65 released=65 resized=44", False),
    ("tests/pass/go-daylight.gown", "acquired=0 released=0 resized=0", False),
    ("tests/pass/go-locationdata.gown", "acquired=6 released=6 resized=8", False),
    ("tests/pass/go-zonebounds.gown", "acquired=0 released=0 resized=0", False),
    ("tests/pass/go-zonefile.gown", "acquired=17 released=17 resized=5", False),
    ("tests/pass/go-tzdata.gown", "acquired=12 released=12 resized=11", False),
    ("tests/pass/go-locks.gown", "acquired=2 released=2 resized=0", False),
    ("tests/pass/go-once.gown", "acquired=16 released=16 resized=0", False),
    ("tests/pass/go-oncefunc.gown", "acquired=24 released=24 resized=0", False),
    ("tests/pass/go-cond.gown", "acquired=13 released=13 resized=0", False),
    ("tests/pass/go-syncmap.gown", "acquired=4 released=4 resized=4", False),
    ("tests/pass/go-pool.gown", "acquired=85 released=85 resized=0", False),
    ("tests/pass/go-ctxvalue.gown", "acquired=10 released=10 resized=0", False),
    ("tests/pass/go-ctxdeadline.gown", "acquired=10 released=10 resized=0", False),
    ("tests/pass/go-ctxcause.gown", "acquired=13 released=13 resized=0", False),
    ("tests/pass/go-ctxafter.gown", "acquired=7 released=7 resized=0", False),
    ("tests/pass/go-atomic.gown", "acquired=6 released=6 resized=0", False),
    ("tests/pass/go-atomicvalue.gown", "acquired=3 released=3 resized=0", False),
    ("tests/pass/go-atomicptr.gown", "acquired=5 released=5 resized=0", False),
    ("tests/pass/go-testing.gown", "acquired=1 released=1 resized=0", False),
    ("tests/pass/go-testtb.gown", "acquired=4 released=4 resized=0", False),
    ("tests/pass/go-testattr.gown", "acquired=0 released=0 resized=0", False),
    ("tests/pass/go-testhelper.gown", "acquired=9 released=9 resized=0", False),
    ("tests/pass/go-testexit.gown", "acquired=4 released=4 resized=0", False),
    ("tests/pass/go-testformat.gown", "acquired=18 released=18 resized=14", False),
    ("tests/pass/go-testcleanup.gown", "acquired=6 released=6 resized=0", False),
    ("tests/pass/go-testcontext.gown", "acquired=6 released=6 resized=0", False),
    ("tests/pass/go-tar.gown", "acquired=245 released=245 resized=0", False),
    ("tests/pass/go-slice-edits.gown", "acquired=37 released=37 resized=0", False),
    ("tests/pass/owner-relocate.gown", "acquired=13 released=13 resized=4", False),
    ("tests/pass/owner-growth.gown", "acquired=834 released=834 resized=11", False),
    ("tests/pass/owner-replace.gown", "acquired=3 released=3 resized=0", False),
    ("tests/pass/owner-replace.gown", "acquired=2 released=0 resized=0", ("GOWN_TEST_FAIL_REPLACE", "1")),
    # The original, two terminated parse copies and one owned formatted result.
    ("tests/pass/float-owner.gown", "acquired=4 released=4 resized=0", False),
    ("examples/local/regions.gown", "acquired=3 released=3 resized=0", False),
    # Clone of a zero string is allocation-free. The literal clone, snapshot
    # and replacement each allocate once. Fail the first nonempty clone too.
    ("examples/string-clone.gown", "acquired=3 released=3 resized=0", False),
    ("examples/string-clone.gown", "acquired=0 released=0 resized=0", ("GOWN_TEST_FAIL", "1")),
    ("examples/string-search.gown", "acquired=2 released=2 resized=0", False),
    ("examples/atoi.gown", "acquired=1 released=1 resized=0", False),
    ("examples/discard-results.gown", "acquired=4 released=4 resized=1", False),
    ("tests/pass/short-cleanup.gown", "acquired=3 released=3 resized=0", False),
    ("examples/compare-func.gown", "acquired=2 released=2 resized=0", False),
    ("examples/predicate-search.gown", "acquired=1 released=1 resized=0", False),
    ("examples/extrema.gown", "acquired=1 released=1 resized=0", False),
    ("examples/stable-sort.gown", "acquired=1 released=1 resized=0", False),
    ("examples/comparator.gown", "acquired=1 released=1 resized=0", False),
    ("examples/binary-search.gown", "acquired=1 released=1 resized=0", False),
    ("tests/pass/defer-loop.gown", "acquired=18 released=18 resized=0", False),
    ("examples/defer.gown", "acquired=6 released=6 resized=0", False),
    ("examples/deferred-cleanup.gown", "acquired=5 released=5 resized=0", False),
    ("tests/pass/cleanup-order.gown", "acquired=6 released=6 resized=0", False),
    ("tests/pass/close-paths.gown", "acquired=6 released=6 resized=0", False),
    ("examples/named-results.gown", "acquired=4 released=4 resized=0", False),
    # Two calls, one make, one literal, one buffer and four string snapshots.
    ("tests/pass/go-length-temp.gown", "acquired=9 released=9 resized=0", False),
    # A short first write reserves 64 bytes. The key allocates once.
    ("examples/bytes.gown", "acquired=2 released=2 resized=0", False),
    ("examples/local/records.gown", "acquired=2 released=2 resized=0", False),
    ("tests/pass/drop-fields.gown", "acquired=5 released=5 resized=0", False),
    ("examples/file-record.gown", "acquired=3 released=3 resized=0", False),
    ("examples/imports.gown", "acquired=1 released=1 resized=0", False),
    ("tests/pass/slices.gown", "acquired=2 released=2 resized=0", False),
    ("examples/sql.gown", "acquired=3 released=3 resized=0", False),
    ("tests/pass/sql-rows.gown", "acquired=7 released=7 resized=0", False),
    ("examples/http.gown", "acquired=5 released=5 resized=2", False),
    ("tests/pass/http-routes.gown", "acquired=14 released=14 resized=9", False),
    ("examples/first-line.gown", "acquired=2 released=2 resized=0", False),
    ("tests/pass/scanner.gown", "acquired=4 released=4 resized=0", False),
    ("tests/pass/owned-record.gown", "acquired=7 released=7 resized=0", False),
    ("examples/read-file.gown", "acquired=2 released=2 resized=1", False),
    ("tests/pass/results.gown", "acquired=6 released=6 resized=0", False),
    ("examples/json.gown", "acquired=1 released=1 resized=0", False),
    # The source grows by resize. The first zeroed allocation is the
    # nonempty snapshot. An allocation trap terminates without unwinding.
    ("examples/map-clone.gown", "acquired=3 released=3 resized=3", False),
    ("examples/map-clone.gown", "acquired=1 released=0 resized=2", ("GOWN_TEST_FAIL", "1")),
    # The first four resizes build the inputs. The fifth grows dst in Copy.
    ("examples/map-copy.gown", "acquired=2 released=2 resized=5", False),
    ("examples/map-copy.gown", "acquired=2 released=1 resized=4", ("GOWN_TEST_FAIL_RESIZE_AT", "5")),
    ("examples/map-predicate.gown", "acquired=2 released=2 resized=4", False),
    ("examples/map-equal.gown", "acquired=2 released=2 resized=4", False),
    ("tests/pass/map-keys.gown", "acquired=2 released=2 resized=4", False),
    ("tests/pass/cleanup.gown", "acquired=8 released=8 resized=0", False),
    # One destination, one string, one record field and one returned clone.
    ("examples/copy-string.gown", "acquired=4 released=4 resized=0", False),
    ("examples/index-byte.gown", "acquired=2 released=2 resized=0", False),
    ("tests/pass/zero-byte.gown", "acquired=2 released=2 resized=0", False),
    ("tests/pass/zero-int.gown", "acquired=2 released=2 resized=0", False),
    ("tests/pass/byte-values.gown", "acquired=3 released=3 resized=0", False),
    ("tests/pass/trim-bytes-update.gown", "acquired=3 released=3 resized=0", False),
    # All three owners are allocated once, including the eight-byte buffer write.
    ("examples/trim-bytes.gown", "acquired=3 released=3 resized=0", False),
    ("examples/trim-space.gown", "acquired=4 released=4 resized=0", False),
    ("examples/text-slices.gown", "acquired=3 released=3 resized=0", False),
    ("tests/pass/text-path.gown", "acquired=5 released=5 resized=0", False),
    ("examples/text-views.gown", "acquired=5 released=5 resized=0", False),
    ("tests/pass/switch-cleanup.gown", "acquired=12 released=12 resized=0", False),
    ("tests/pass/returned-bounds.gown", "acquired=1 released=1 resized=0", False),
    ("tests/pass/clone-subranges.gown", "acquired=4 released=4 resized=0", False),
    ("examples/mutable-slices.gown", "acquired=2 released=2 resized=0", False),
    ("examples/subranges.gown", "acquired=4 released=4 resized=0", False),
    # Only append to the full integer slice resizes its allocation.
    ("examples/range.gown", "acquired=2 released=2 resized=1", False),
    # One source and three body allocations each for break and return.
    ("tests/pass/range-cleanup.gown", "acquired=7 released=7 resized=0", False),
    ("examples/copy.gown", "acquired=4 released=4 resized=0", False),
    ("examples/buffers.gown", "acquired=1 released=1 resized=1", False),
    ("tests/pass/view-results.gown", "acquired=1 released=1 resized=0", False),
    # Reset keeps the small writer allocation for the second write.
    ("examples/views.gown", "acquired=2 released=2 resized=0", False),
    ("tests/pass/cleanup.gown", "acquired=0 released=0 resized=0", ("GOWN_TEST_FAIL", "1")),
]


def instrument(ir):
    # Match direct calls and declarations, keeping types and arguments unchanged.
    if any("@" + name + "(" in ir for name in ("free", "calloc", "realloc")):
        raise SystemExit("external allocation profile leaked system symbols")
    return ir.replace("@main()", "@gown_test()").replace("@llvm.trap()", "@count_trap()")


def check_metadata_size(work):
    # A metadata query owns the base name and does not copy the payload.
    prog, ir, exe = [work / name for name in ("metadata.gown", "metadata.ll", "metadata")]
    prog.write_text('''package main
import (
    "embed"
    "io/fs"
)
//go:embed payload.bin
var files embed.FS
func main() {
    info, err := fs.Stat(files, "payload.bin")
    if err != nil { println(err); return }
    println(info.Size())
}
''')
    for size in (0, 65537):
        (work / "payload.bin").write_bytes(b"x" * size)
        module = subprocess.check_output([CLI, "emit-llvm", prog, "--allocator", "external"],
                                         text=True, timeout=40)
        ir.write_text(instrument(module))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-DGOWN_TEST_VOLUME", "-Wno-override-module", ir,
                            ROOT / "tests/memory.c", "-o", exe], check=True, timeout=60)
            result = subprocess.check_output([exe], text=True, timeout=10)
            expected = f"{size}\nrequested=12\nacquired=1 released=1 resized=0\n"
            if result != expected:
                raise SystemExit(f"embedded metadata {size} {level}: expected {expected!r}, got {result!r}")
    print("Embedded metadata O0/O2: one 12-byte name for both 0 and 65537 bytes")


def check_image_dimensions(work):
    # Include a reversed range whose subtraction wraps back to a positive value.
    path, ir, exe = [work / name for name in ("image-size.gown", "image-size.ll", "image-size")]
    for constructor, low, high, height, field in (
        ("NewRGBA(r)", 5, 4, 1, "Pix"),
        ("NewRGBA(r)", 9223372036854775807, -9223372036854775808, 1, "Pix"),
        ("NewRGBA(r)", -9223372036854775808, 0, 1, "Pix"),
        ("NewRGBA(r)", 0, 2305843009213693952, 1, "Pix"),
        ("NewRGBA(r)", 0, 536870912, 4294967296, "Pix"),
        # The individual plane sizes fit, their combined byte counts overflow.
        ("NewYCbCr(r, image.YCbCrSubsampleRatio444)", 0, 3074457345618258603, 1, "Y"),
        ("NewNYCbCrA(r, image.YCbCrSubsampleRatio444)", 0, 2305843009213693952, 1, "A"),
        ("NewYCbCr(r, image.YCbCrSubsampleRatio410)", 10, 4, 9, "Y"),
        ("NewNYCbCrA(r, image.YCbCrSubsampleRatio420)", -9223372036854775808, 1, 1, "A"),
    ):
        path.write_text(f"""package main
import "image"
extern "C" {{ func external_bound(n int) int }}
func main() {{
    low := image.Pt(external_bound({low}), 0)
    high := image.Pt(external_bound({high}), external_bound({height}))
    r := image.Rectangle{{Min: low, Max: high}}
    p := image.{constructor}
    println(len(p.{field}))
}}
""")
        code = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                       text=True, timeout=40)
        ir.write_text(instrument(code))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, ROOT / "tests/memory.c",
                            "-o", exe], check=True, timeout=30)
            p = subprocess.run([exe], text=True, capture_output=True, timeout=10)
            if p.returncode != 77 or p.stdout.strip() != "acquired=0 released=0 resized=0":
                raise SystemExit(f"image {constructor} bounds {low} {high} {height} {level}: expected trap before allocation, got {p}")
    print("Image O0/O2: nine invalid dimension cases trapped before allocation")


def check_json_float_width(work):
    path, ir, exe = [work / name for name in ("width.gown", "width.ll", "width")]
    path.write_text("""package main
import "encoding/json/jsontext"
extern "C" { func external_bound(n int) int }
func main() {
    var dst []byte
    result := jsontext.AppendFloat(dst, 1.5, external_bound(33))
    println(len(result))
}
""")
    code = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                   text=True, timeout=40)
    ir.write_text(instrument(code))
    for level in ("-O0", "-O2"):
        subprocess.run([CLANG, level, "-Wno-override-module", ir, ROOT / "tests/memory.c",
                        "-o", exe], check=True, timeout=30)
        p = subprocess.run([exe], text=True, capture_output=True, timeout=10)
        if p.returncode != 77 or p.stdout.strip() != "acquired=0 released=0 resized=0":
            raise SystemExit(f"jsontext.AppendFloat width {level}: expected trap before allocation, got {p}")
    print("JSON float widths O0/O2: invalid dynamic width trapped before allocation")


def check_tabwriter_options(work):
    path, ir, exe = [work / name for name in ("tab-options.gown", "tab-options.ll", "tab-options")]
    path.write_text("""package main
import ("text/tabwriter"; "bytes")
extern "C" { func external_bound(n int) int }
func main() {
    var dst bytes.Buffer
    writer := tabwriter.NewWriter(&mut dst, 0, 8, 1, external_bound(256), 0)
    writer.Flush()
}
""")
    code = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                   text=True, timeout=40)
    ir.write_text(instrument(code))
    for level in ("-O0", "-O2"):
        subprocess.run([CLANG, level, "-Wno-override-module", ir, ROOT / "tests/memory.c",
                        "-o", exe], check=True, timeout=30)
        p = subprocess.run([exe], text=True, capture_output=True, timeout=10)
        if p.returncode != 77 or p.stdout.strip() != "acquired=0 released=0 resized=0":
            raise SystemExit(f"tabwriter.NewWriter padchar {level}: expected trap before allocation, got {p}")
    print("Tab writer O0/O2: invalid dynamic pad byte trapped before allocation")


def check_byte_search(work):
    path, ir, exe = [work / name for name in ("byte.gown", "byte.ll", "byte")]
    for package, kind in (("bytes", "[]byte"), ("strings", "string")):
        for func in ("IndexByte", "LastIndexByte"):
            for value in (-1, 256):
                path.write_text(f"""package main
import p "{package}"
extern "C" {{ func external_bound(n int) int }}
func main() {{
    var data {kind}
    println(p.{func}(data, external_bound({value})))
}}
""")
                code = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                               text=True, timeout=20)
                ir.write_text(instrument(code))
                for level in ("-O0", "-O2"):
                    subprocess.run([CLANG, level, "-Wno-override-module", ir, ROOT / "tests/memory.c",
                                    "-o", exe], check=True, timeout=30)
                    p = subprocess.run([exe], text=True, capture_output=True, timeout=10)
                    if p.returncode != 77 or p.stdout.strip() != "acquired=0 released=0 resized=0":
                        raise SystemExit(f"{package}.{func}({value}) {level}: expected trap, got {p}")


def check_slice_bounds(work):
    # Keep the runtime checks independent of the compiler's call-site
    # diagnostics. The external provider is defined in memory.c.
    path, ir, exe = [work / name for name in ("slice.gown", "slice.ll", "slice")]
    for kind in ("[]byte", "[]int", "string"):
        ranges = [(-1, 0), (0, -1), (2, 1), (1, 4)]
        initial = f"make({kind}, 3, 8)"
        if kind == "string":
            initial = '"λa"'
            ranges += [(1, 3), (0, 1)]
        for lo, hi in ranges:
            path.write_text(f"""package main
extern "C" {{ func external_bound(n int) int }}
func part(a &{kind}, lo, hi int) &{kind} {{ return a[lo:hi] }}
func main() {{
    a := {initial}
    println(len(part(a, external_bound({lo}), external_bound({hi}))))
}}
""")
            source = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                             text=True, timeout=20)
            ir.write_text(instrument(source))
            for level in ("-O0", "-O2"):
                subprocess.run([CLANG, level, "-Wno-override-module", ir, ROOT / "tests/memory.c",
                                "-o", exe], check=True, timeout=30)
                p = subprocess.run([exe], text=True, capture_output=True, timeout=10)
                if p.returncode != 77 or p.stdout.strip() != "acquired=1 released=0 resized=0":
                    raise SystemExit(f"{kind}[{lo}:{hi}] {level} expected a bounds trap, got {p}")


def check_slice_edits(work):
    # Hide one operand at a time from the static bounds checker. Every
    # failure must precede allocation or growth of the result.
    path, ir, exe = [work / name for name in ("edit.gown", "edit.ll", "edit")]
    cases = ("Insert(s, external_bound(-1))", "Delete(s, 0, external_bound(3))",
             "Replace(s, external_bound(2), 1)", "Grow(s, external_bound(-1))",
             "Repeat(s, external_bound(-1))", "Repeat(s, external_bound(576460752303423488))",
             "Chunk(s, external_bound(0))")
    for call in cases:
        statement = f"for range slices.{call} {{}}" if call.startswith("Chunk") else f"slices.{call}"
        path.write_text(f"""package main
import "slices"
extern "C" {{ func external_bound(n int) int }}
func main() {{
    s := make([]int, 2, 8)
    {statement}
}}
""")
        source = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                         text=True, timeout=20)
        ir.write_text(instrument(source))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, ROOT / "tests/memory.c",
                            "-o", exe], check=True, timeout=30)
            p = subprocess.run([exe], text=True, capture_output=True, timeout=10)
            if p.returncode != 77 or p.stdout.strip() != "acquired=1 released=0 resized=0":
                raise SystemExit(f"slices.{call} {level} expected a trap before growth, got {p}")


def check_empty_input(work):
    # The caller knows the size. The callee must still check element zero
    # when it receives a buffer whose length is unknown in its own body.
    path, ir, exe = [work / name for name in ("empty.gown", "empty.ll", "empty")]
    for name in ("Min", "Max", "MinFunc", "MaxFunc"):
        extra = ", cmp.Compare" if name.endswith("Func") else ""
        path.write_text(f"""package main
import ("slices"; "cmp")
func read(a &[]int) int {{ return slices.{name}(a{extra}) }}
func main() {{ var a []int; println(read(a)) }}
""")
        source = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                         text=True, timeout=20)
        ir.write_text(instrument(source))
        for level in ("-O0", "-O2"):
            subprocess.run([CLANG, level, "-Wno-override-module", ir, ROOT / "tests/memory.c",
                            "-o", exe], check=True, timeout=30)
            p = subprocess.run([exe], text=True, capture_output=True, timeout=10)
            if p.returncode != 77 or p.stdout.strip() != "acquired=0 released=0 resized=0":
                raise SystemExit(f"{name} {level} expected a bounds trap, got {p}")


def check_parked_cleanup(work):
    # Count Gown storage independently of the host scheduler's task records.
    ir, exe = work / "pooled.ll", work / "pooled"
    for name, allocations, output in (
        ("tests/scheduler/early.gown", 4, ["42"]),
        ("tests/scheduler/afterfunc.gown", 7, ["ok"]),
        ("tests/pass/go-waitcount.gown", 5, ["ok"]),
        ("tests/scheduler/locks.gown", 7, ["ok"]),
        ("tests/scheduler/once.gown", 16, ["ok"]),
        ("tests/scheduler/oncefunc.gown", 19, ["ok"]),
        ("tests/scheduler/cond.gown", 16, ["ok"]),
        ("tests/scheduler/syncmap.gown", 29, ["ok"]),
        ("tests/scheduler/ctxdeadline.gown", 19, ["ok"]),
        ("tests/scheduler/ctxcause.gown", 12, ["ok"]),
        ("tests/scheduler/ctxafter.gown", 13, ["ok"]),
        ("tests/scheduler/atomicptr.gown", 13, ["ok"]),
        ("tests/scheduler/atomicvalue.gown", 13, ["ok"]),
        ("tests/scheduler/atomic.gown", 14, ["ok"]),
        ("tests/scheduler/ctxvalue.gown", 22, ["ok"]),
        ("tests/scheduler/pool.gown", 20, ["ok"]),
        ("tests/clock.gown", 10, ["7", "9", "10", "1", "11", "42", "8"]),
        ("examples/channel-transfer.gown", 4, ["65", "0"]),
        ("examples/wait-group.gown", 11, ["4", "48", "1"]),
    ):
        code = subprocess.check_output([CLI, "emit-llvm", ROOT / name, "--tasks", "pool",
                                        "--allocator", "external"], text=True, timeout=20)
        if name in ("tests/scheduler/early.gown", "tests/clock.gown"):
            # Force a peer to commit or cancel after registration but before switching.
            park = "call void @gown_task_suspend()"
            assert code.count(park) == 1
            code = code.replace(park, "call void @test_park()\n  " + park)
            code += "\ndeclare void @test_park()\n"
        if name == "tests/clock.gown":
            code = code.replace("call i64 @clock.now()", "call i64 @test_clock()")
            code += "declare i64 @test_clock()\n"
        ir.write_text(instrument(code))
        for opt in ("-O0", "-O2"):
            resize = ["-DGOWN_EXPECT_GROWTH=1"] if name.endswith("/syncmap.gown") else []
            subprocess.run([CLANG, opt, "-pthread", *resize, "-DGOWN_TASK_PROBE", "-Wno-override-module", ir,
                            ROOT / "compiler/gownc/src/llvm/scheduler/runtime.c",
                            ROOT / "tests/task_memory.c", "-o", exe], check=True, timeout=30)
            watch = "1" if name.endswith("channel-transfer.gown") else "0"
            p = subprocess.run([exe, "0", "0", watch], capture_output=True, text=True, timeout=15,
                               env=dict(os.environ, GOWN_WORKERS="1"))
            expected = output + [f"workers=0 acquired={allocations} released={allocations}"]
            if p.returncode or p.stdout.splitlines() != expected:
                raise SystemExit(f"pooled {name} {opt}: expected {expected}, got {p}")
    print("pool O0/O2: early handoff 4/4, controlled clock 10/10, callback rearm 7/7, manual wait count 5/5, lock handoff 7/7, once 16/16, once functions 19/19, conditions 16/16, synchronized map 29/29, buffer pool 20/20, context values 22/22, context deadlines 19/19, context causes 12/12, context callbacks 13/13, atomic counters 14/14, atomic values 13/13, atomic pointers 13/13, owner 4/4, canceled group 11/11")


def check_workers(work):
    ir, exe = work / "worker.ll", work / "worker"
    empty = work / "empty.gown"
    empty.write_text("package main\nfunc noop() {}\nfunc main() { go noop() }\n")
    # One queue per channel and one packet per nonempty argument list.
    for path, workers, allocations in (
        (empty, 1, 0),
        (ROOT / "examples/worker.gown", 3, 6),
        (ROOT / "tests/pass/channel-workers.gown", 7, 11),
        (ROOT / "examples/channel-transfer.gown", 1, 4),
        (ROOT / "tests/pass/channel-payloads.gown", 1, 15),
        (ROOT / "tests/pass/owner-queue.gown", 0, 7),
        (ROOT / "tests/pass/select-workers.gown", 1, 6),
        (ROOT / "tests/pass/select-owners.gown", 0, 7),
        (ROOT / "examples/closure.gown", 2, 5),
        (ROOT / "tests/pass/nested-capture.gown", 2, 4),
        (ROOT / "tests/pass/group-generic.gown", 2, 6),
        (ROOT / "examples/wait-group.gown", 5, 11),
        (ROOT / "examples/cancel.gown", 1, 5),
        (ROOT / "tests/pass/deadlines.gown", 0, 6),
        (ROOT / "tests/clock.gown", 2, 10),
        (ROOT / "tests/group.gown", 2, 6),
        (ROOT / "tests/scheduler/afterfunc.gown", 4, 7),
        (ROOT / "tests/pass/go-waitcount.gown", 3, 5),
        (ROOT / "tests/scheduler/locks.gown", 3, 7),
        (ROOT / "tests/scheduler/once.gown", 10, 16),
        (ROOT / "tests/scheduler/oncefunc.gown", 11, 19),
        (ROOT / "tests/scheduler/cond.gown", 9, 16),
        (ROOT / "tests/scheduler/syncmap.gown", 16, 29),
        (ROOT / "tests/scheduler/ctxdeadline.gown", 8, 19),
        (ROOT / "tests/scheduler/ctxcause.gown", 8, 12),
        (ROOT / "tests/scheduler/ctxafter.gown", 7, 13),
        (ROOT / "tests/scheduler/atomicptr.gown", 8, 13),
        (ROOT / "tests/scheduler/atomicvalue.gown", 8, 13),
        (ROOT / "tests/scheduler/atomic.gown", 8, 14),
        (ROOT / "tests/scheduler/ctxvalue.gown", 8, 22),
        (ROOT / "tests/scheduler/pool.gown", 8, 20),
    ):
        code = subprocess.check_output([CLI, "emit-llvm", path, "--allocator", "external"],
                                       text=True, timeout=20)
        if path.name == "clock.gown":
            park = "call void @chan.unlock(ptr @choice.guard)\n  call i32 @sched_yield()"
            assert code.count(park) == 1 and "call i64 @clock.now()" in code
            code = code.replace(park, park.replace("call i32 @sched_yield()", "call void @test_park()"))
            code = code.replace("call i64 @clock.now()", "call i64 @test_clock()")
            code += "\ndeclare i64 @test_clock()\ndeclare void @test_park()\n"
        ir.write_text(instrument(code).replace("@pthread_create(", "@test_create(")
                      .replace("@pthread_detach(", "@test_detach("))
        # No unwinding after a trap. Fail the first queue, first packet and
        # first thread before any work has been published.
        cases = [(0, 0, 0, workers, allocations, allocations)]
        if path.name == "worker.gown":
            cases += [(1, 0, 77, 0, 0, 0), (2, 0, 77, 0, 1, 0), (0, 1, 77, 0, 2, 0)]
        for opt in ("-O0", "-O2"):
            resize = ["-DGOWN_EXPECT_GROWTH=1"] if path.name == "syncmap.gown" else []
            subprocess.run([CLANG, opt, "-pthread", *resize, "-Wno-override-module", ir,
                            ROOT / "tests/task_memory.c", "-o", exe], check=True, timeout=30)
            for fail, start, status, launched, acquired, released in cases:
                expected = f"workers={launched} acquired={acquired} released={released}"
                watch = "1" if path.name in ("channel-transfer.gown", "nested-capture.gown") else "0"
                p = subprocess.run([exe, str(fail), str(start), watch], capture_output=True,
                                   text=True, timeout=10)
                if path.name == "group.gown" and p.stdout.splitlines()[:-1] != ["42", "1", "0"]:
                    raise SystemExit(f"Wait must observe deferred output and buffer release at {opt}: {p}")
                if path.name == "nested-capture.gown" and p.stdout.splitlines()[:-1] != ["42"]:
                    raise SystemExit(f"Nested worker lost its captured payload at {opt}: {p}")
                if path.name == "ctxdeadline.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"context deadlines handoff failed at {opt}: {p}")
                if path.name == "ctxcause.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"context causes handoff failed at {opt}: {p}")
                if path.name == "ctxafter.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"context callbacks handoff failed at {opt}: {p}")
                if path.name == "atomicptr.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"atomic pointers handoff failed at {opt}: {p}")
                if path.name == "atomicvalue.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"atomic values handoff failed at {opt}: {p}")
                if path.name == "atomic.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"atomic counters handoff failed at {opt}: {p}")
                if path.name == "ctxvalue.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"context values handoff failed at {opt}: {p}")
                if path.name == "pool.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"buffer pool handoff failed at {opt}: {p}")
                if path.name == "syncmap.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"concurrent map update failed at {opt}: {p}")
                if path.name == "cond.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"condition handoff failed at {opt}: {p}")
                if path.name in ("once.gown", "oncefunc.gown") and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"once completion failed at {opt}: {p}")
                if path.name == "locks.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"lock handoff failed at {opt}: {p}")
                if path.name == "go-waitcount.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"manual wait count failed at {opt}: {p}")
                if path.name == "afterfunc.gown" and p.stdout.splitlines()[:-1] != ["ok"]:
                    raise SystemExit(f"overlapping callbacks failed at {opt}: {p}")
                if path.name == "clock.gown" and p.stdout.splitlines()[:-1] != ["7", "9", "10", "1", "11", "42", "8"]:
                    raise SystemExit(f"incorrect timer or cancellation result at {opt}: {p}")
                if p.returncode != status or p.stdout.splitlines()[-1:] != [expected]:
                    raise SystemExit(f"{path} {opt}: expected {expected}, got {p}")
    print("workers O0/O2: empty 0/0, rendezvous 6/6, producers 11/11, three startup traps")
    print("owned channels O0/O2: round trip 4/4 including one byte allocation, payloads 15/15")
    print("select O0/O2: handoffs and ties 6/6, owner paths and discarded sends 7/7")
    print("group O0/O2: canceled workers 11/11, cleanup before Wait and last release 6/6")
    print("time O0/O2: cancellation 5/5, deadlines 6/6, controlled ticks and parked waiter 10/10")


def run():
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="memory-") as tmp:
        path = Path(tmp)
        check_workers(path)
        check_parked_cleanup(path)
        check_metadata_size(path)
        check_image_dimensions(path)
        check_json_float_width(path)
        check_tabwriter_options(path)
        check_byte_search(path)
        check_slice_bounds(path)
        check_slice_edits(path)
        check_empty_input(path)
        src, exe = path / "program.ll", path / "program"
        for file, counts, fail in CASES:
            ir = subprocess.check_output([CLI, "emit-llvm", ROOT / file, *PACKAGE_FLAGS.get(file, ()), "--allocator", "external"], text=True, timeout=20)
            src.write_text(instrument(ir))
            for opt in ("-O0", "-O2"):
                subprocess.run([CLANG, opt, "-Wno-override-module", src, ROOT / "tests/memory.c",
                                "-o", exe], check=True, timeout=30)
                env = dict(os.environ)
                env.pop("GOWN_TEST_FAIL", None)
                env.pop("GOWN_TEST_FAIL_RESIZE_AT", None)
                env.pop("GOWN_TEST_FAIL_REPLACE", None)
                if fail:
                    key, value = fail
                    env[key] = value
                p = subprocess.run([exe], capture_output=True, text=True, env=env, timeout=10)
                if file == "tests/stdlib/fs-walk-depth.gown" and p.stdout.splitlines() != ["ok", counts]:
                    raise SystemExit(f"{file} {opt}: wrong traversal, termination or count, got {p}")
                if file == "tests/pass/cleanup-order.gown":
                    trace = ["3", "42", "2", "11", "1", "<nil>", "42", "2", "11", "1", "3", "early"]
                    if p.stdout.splitlines() != [*trace, counts]:
                        raise SystemExit(f"{file} {opt}: wrong cleanup order or count, got {p}")
                if p.returncode != (77 if fail else 0) or p.stdout.splitlines()[-1:] != [counts]:
                    raise SystemExit(f"{file} {opt}: expected {counts}, got {p}")
        print("interfaces O0/O2: shared label 1/1, streams 3/3, Go copy loop 3/3")
        print("generic records O0/O2: mixed queues 16/16, nested clones 11/11, Go queue rotations 11/11")
        print("dynamic maps O0/O2: growth 68/68 and resize trap, keys 6/6, scalars 6/6, records 8/8")
        print("owner collections O0/O2: growth 834/834, records 43/43, nested 10/10, clones 8/8, replacement 3/3 and allocation trap")
        print("memory O0/O2: 8/8 releases, growth 1/1, range 2/2 and 7/7, single-byte search 2/2 and eight traps, zero-byte 2/2, zero-int 2/2, byte values 3/3, trimmed bytes 3/3 and 3/3, trimmed strings 4/4, text slices 3/3, paths 5/5, six text traps, text views 5/5, switch 12/12, returned bounds 1/1, subrange clones 4/4, mutable slices 2/2, subranges 4/4 and eight bounds traps, buffer copy 4/4, string copy 4/4, view results 1/1, snapshot 2/2, maps 2/2, map predicates 2/2, copy 2/2 and resize trap, equality 2/2, map clones 3/3 and allocation trap, byte search 2/2, binary search 1/1, comparator 1/1, stable sort 1/1, extrema 1/1 and four empty input traps, predicate search 1/1, pair comparisons 2/2, short circuit 3/3, partial discard 4/4, Atoi 1/1, string searches 2/2, clones 3/3, "
              "JSON 1/1, results 6/6, named results 4/4, files 2/2, file records 3/3, custom cleanup 5/5, fallible cleanup 6/6, partial moves with deferred cleanup 6/6, deferred cleanup 5/5, imported views 3/3, imported records 2/2, records 7/7, lines 2/2 and 4/4, scanner split 10/10 and buffer 11/11, HTTP 5/5 and 14/14, SQL 3/3 and 7/7, slices 1/1 and 2/2, failed allocation 0/0")


if __name__ == "__main__":
    CLI = Path(sys.argv[1]).resolve()
    run()
