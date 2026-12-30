"""Check each kernel before measuring it with a common native timer."""
import json
import os
from pathlib import Path
import platform
import random
import re
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CLI = Path(sys.argv[1]).resolve()
CLANG = os.getenv("GOWN_CLANG", "clang")
RUSTC = os.getenv("RUSTC", "rustc")
WARMUPS, RUNS = 3, 15
SEED = 42
NAMES = ("Gown", "C", "C++", "Rust")


def output(*cmd):
    return subprocess.check_output(cmd, text=True, timeout=60)


def signed(x):
    return (x + (1 << 63)) % (1 << 64) - (1 << 63)


def recurrence(x, n):
    for i in range(n):
        x = (3*x + i) % (1 << 64)
    return signed(x)


def sort_checksum(x, n):
    # Use an independent sort, with the same input stream and position weights.
    total = 0
    for _ in range(n):
        values = []
        for i in range(32):
            x = signed(3*x + i)
            values.append(x)
        total += sum(i*v for i, v in enumerate(sorted(values), 1))
    return signed(total)


TEXT = "λac/λaλac/猫/λac/λab/한글/λac/λac/λa猫/λac/λac/λab/é/λac/λaλac/🙂/λa".encode()
PART = "λab".encode()


def text_checksum(x, n):
    # Use the byte search from Python, including starts inside UTF-8 sequences.
    total = 0
    for i in range(n):
        x = signed(3*x + i)
        pos = TEXT.find(PART, abs(x) % (len(TEXT) + 1))
        total = signed(3*total + pos)
    return total


def record_checksum(x, n):
    # Derive the two unsigned fields by division, independent of the C layout.
    results = []
    for i in range(256):
        x = signed(3*x + i)
        count, tag = divmod(x % (1 << 64), 1 << 32)
        results.append(x + (3*tag + count) % (1 << 32))
    total = 0
    for i in range(n):
        total = signed(3*total + results[i % len(results)])
    return total


def allocate_checksum(x, n):
    # Exactly one element differs from the initial zeroes.
    total = 0
    for i in range(n):
        x = signed(3*x + i)
        value = x if abs(x) % 128 == i % 128 else 0
        total = signed(3*total + value)
    return total


def word_checksum(x, n):
    packet = bytearray(512)
    total = 0
    for i in range(n):
        pos, at = abs(x) % 509, i % 509
        put, get = ("little", "big") if i % 2 == 0 else ("big", "little")
        packet[pos:pos+4] = (x & 0xffffffff).to_bytes(4, put)
        total = signed(3 * total + int.from_bytes(packet[at:at+4], get))
        x = signed(3 * x + i)
    for byte in packet:
        total = signed(3 * total + byte)
    return total


def window_checksum(x, n):
    # Compare complete transfers with a slice assignment, independently
    # of the native memcpy calls and the Gown buffer representation.
    src = [signed(x+j) if j % 2 == 0 else 0 for j in range(512)]
    dst = [0] * 512
    total = 0
    for i in range(n):
        digit, left = divmod(abs(x), 257)
        width = digit % 257
        right = i % 257
        dst[right:right+width] = src[left:left+width]
        total = signed(3*total + dst[right+127] + width)
        x = signed(3*x+i)
    for value in dst:
        total = signed(3*total + value)
    return total


def sum_checksum(x, n):
    # Reduce the exact sum once, independently of the repeated native calls.
    values = []
    for i in range(4096):
        x = signed(3*x + i)
        values.append(x)
    return signed(sum(values) * n)


def lookup_checksum(x, n):
    # Count qualifying elements instead of replaying the binary search.
    values = [k for k in range(-16, 16) for _ in range(4)]
    expected = {k: 2 * sum(v < k for v in values) + int(k in values)
                for k in range(-18, 19)}
    total = 0
    for i in range(n):
        x = signed(3*x + i)
        key = abs(x) % 19
        total = signed(3*total + expected[-key if x < 0 else key])
    return total


def guard_checksum(x, n):
    # Keep uncapped frequencies, including every out-of-range key.
    seen = {}
    total = 0
    for i in range(n):
        key = abs(x) % 97
        if x < 0:
            key = -key
        count = seen[key] = seen.get(key, 0) + 1
        credit = count if key in range(64) and count <= 4096 else 0
        total = signed(3*total + credit)
        x = signed(3*x + i)
    return total


def matrix_checksum(x, n):
    # Use explicit row/column sequences and exact Python arithmetic. Reducing
    # the final sum modulo 2**64 gives the same result as wrapping each step.
    total = 0
    for _ in range(n):
        left, right = [], []
        for i in range(64):
            x = signed(3*x + i)
            left.append(x)
            x = signed(5*x - i)
            right.append(x)
        rows = [left[i:i+8] for i in range(0, 64, 8)]
        columns = list(zip(*(right[i:i+8] for i in range(0, 64, 8))))
        cells = (sum(a*b for a, b in zip(row, col)) for row in rows for col in columns)
        total += sum(weight * cell for weight, cell in enumerate(cells, 1))
    return signed(total)


def instrument_allocations(ir):
    # Insert counters before optimized calls without altering the allocator ABI.
    for calls, counter in (("calloc|\\w*__rust_alloc_zeroed\\w*", "acquire"),
                           ("free|\\w*__rust_dealloc\\w*", "release")):
        pattern = rf"^  [^\n]*\bcall\b[^\n@]*@(?:{calls})\("
        ir, sites = re.subn(pattern, rf"  call void @bench_{counter}()\n\g<0>", ir, flags=re.M)
        if not sites:
            raise SystemExit(f"missing optimized {counter} call in allocation benchmark")
        ir += f"\ndeclare void @bench_{counter}()\n"
    return ir


def allocation_probe(work, sources, rust_ir, symbol, runtime, flags, iterations, expected, fixed_count):
    kernels = []
    for lang, src in sources:
        ir = output(CLANG, "-x", lang, "-O2", "-fwrapv", "-Wno-override-module",
                    "-S", "-emit-llvm", src, "-o", "-")
        kernels.append(ir)
    kernels.append(rust_ir.read_text())
    files = []
    for i, kernel in enumerate(kernels):
        path = work / f"probe{i}.ll"
        path.write_text(instrument_allocations(kernel))
        files.append(path)
    exe = work / "counts"
    # Compile already optimized IR without optimizing the new counters.
    defines = ["-DBUFFER_PAIR"] if fixed_count == 2 else []
    output(CLANG, "-O0", "-Wno-override-module", "-Drust_kernel="+symbol, *defines,
           HERE/"count.c", *files, runtime, *flags, "-o", exe)
    for size in (0, 1, iterations):
        lines = output(exe, str(size), str(SEED)).splitlines()
        value = expected(SEED, size)
        count = size if fixed_count is None else fixed_count
        if lines != [f"{i},{value},{count},{count}" for i in range(4)]:
            raise SystemExit(f"unexpected allocation or release count: {lines}")
    print(f"allocation probe: {count} acquired and released per implementation")


def peak_memory(exe, iterations, expected, orders):
    # One fresh process per implementation and sample. Keep the high-water
    # marks separate from the randomized timing runs in the shared process.
    samples = {name: [] for name in NAMES}
    for order in orders:
        for k in order:
            line = output(exe, str(iterations), str(SEED), k, "--peak-rss")
            index, value, peak = map(int, line.split(","))
            if index != int(k) or value != expected or peak <= 0:
                raise SystemExit(f"bad peak memory sample: {line}")
            samples[NAMES[index]].append(peak)
    return dict(iterations=iterations, checksum=expected, peak_rss_bytes=samples,
                median_bytes={name: statistics.median(v) for name, v in samples.items()})


def run(stem, workload, iterations, expected, filename, *, profile="core", extra_cases=()):
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="bench-") as tmp:
        work = Path(tmp)
        ir = work / "kernel.ll"
        ir.write_text(output(CLI, "emit-llvm", HERE / f"{stem}.gown", "--lib", "--profile", profile))
        checked_ir = ir.read_text()
        fixed_count = {"window": 2, "words": 1}.get(stem)
        allocates = stem == "allocate" or fixed_count is not None
        if profile == "alloc" and not allocates:
            # Unused string runtime helpers include allocator declarations.
            # Check what remains after the same optimization used for timing.
            checked_ir = output(CLANG, "-x", "ir", "-O2", "-fwrapv", "-Wno-override-module",
                                "-S", "-emit-llvm", ir, "-o", "-")
        allocators = r"@(calloc|malloc|free|realloc|gown_alloc_zeroed|gown_resize|gown_release)\b"
        if not allocates and re.search(allocators, checked_ir):
            raise SystemExit(f"unexpected allocator reference in {stem}")
        objects = [work / f"k{i}.o" for i in range(4)]
        sources = [("ir", ir), ("c", HERE/f"{stem}.c"), ("c++", HERE/f"{stem}.c")]
        for (lang, src), obj in zip(sources, objects):
            output(CLANG, "-x", lang, "-O2", "-fwrapv", "-Wno-override-module", "-c", src, "-o", obj)
        rust = [RUSTC, "--edition=2021", "-Copt-level=2", "-Cpanic=abort"]
        link_flags = []
        if allocates:
            # Include Vec's runtime. The rlib preserves the public, mangled kernel symbol.
            rust_ir = work / f"{stem}.ll"
            objects[3] = work / f"lib{stem}.a"
            output(*rust, "--crate-type=rlib,staticlib", "-Cembed-bitcode=no", "-Ccodegen-units=1",
                   "--emit=llvm-ir,link", "--out-dir", work, HERE/f"{stem}.rs")
            if sys.platform.startswith("linux"):
                link_flags = ["-ldl", "-lpthread", "-lm"]
        else:
            rust_ir = work / "rust.ll"
            output(*rust, "--crate-type=lib", f"--emit=obj={objects[3]},llvm-ir={rust_ir}",
                   HERE/f"{stem}.rs")
        # Use the symbol emitted for the C-ABI function without overriding Rust mangling.
        symbols = re.findall(r"^define [^@]*@([A-Za-z_][A-Za-z0-9_]*rust_kernel[A-Za-z0-9_]*)[(]",
                             rust_ir.read_text(), re.M)
        if len(symbols) != 1:
            raise SystemExit("expected one Rust kernel symbol")
        exe = work / "measure"
        timer_mode = {"sum": "ARRAY_SUM", "record": "RECORD"}.get(stem)
        timer_flags = [f"-D{timer_mode}", "-fwrapv"] if timer_mode else []
        output(CLANG, "-O2", *timer_flags, "-Drust_kernel="+symbols[0], HERE/"measure.c",
               *objects, *link_flags, "-o", exe)
        if allocates:
            allocation_probe(work, sources, rust_ir, symbols[0], objects[3], link_flags,
                             iterations, expected, fixed_count)
        for seed, count in [(0, 0), (17, 1), (-42, 5), ((1 << 63) - 1, 17), *extra_cases]:
            answers = [int(line.split(",")[1]) for line in
                       output(exe, str(count), str(seed), "0123").splitlines()]
            if answers != [expected(seed, count)] * len(NAMES):
                raise SystemExit(f"{stem} preflight failed for {seed}, {count}: {answers}")
        x = expected(SEED, iterations)
        rng = random.Random(20261229)
        orders = ["".join(rng.sample("0123", 4)) for _ in range(WARMUPS + RUNS)]
        order = "".join(orders)
        lines = output(exe, str(iterations), str(SEED), order).splitlines()
        samples = {name: [] for name in NAMES}
        if len(lines) != 4*len(orders):
            raise SystemExit("missing samples")
        for i, line in enumerate(lines):
            k, answer, ns = map(int, line.split(","))
            if k != int(order[i]) or answer != x or ns <= 0:
                raise SystemExit(f"invalid sample {line}")
            if i >= WARMUPS * len(NAMES):
                samples[NAMES[k]].append(ns)
        medians = {k: statistics.median(v) for k, v in samples.items()}
        quartiles = {k: statistics.quantiles(v) for k, v in samples.items()}
        result = dict(workload=workload, iterations=iterations, seed=SEED,
                      checksum=x, warmups=WARMUPS, orders=orders, index_order=NAMES, nanoseconds=samples,
                      median_ns=medians, iqr_ns={k:q[2]-q[0] for k,q in quartiles.items()},
                      gown_difference_pct={k:round(100*(medians["Gown"]/v-1),2)
                                           for k,v in medians.items() if k!="Gown"},
                      os=platform.system()+" "+platform.release(), machine=platform.machine(),
                      clang=output(CLANG, "--version").splitlines()[0],
                      rust=output(RUSTC, "--version").strip(), gown=output(CLI, "--version").strip(),
                      options="O2, C/C++ -fwrapv, Rust wrapping arithmetic, no LTO")
        if stem == "words":
            result["probe"] = dict(allocations_per_kernel=1, releases_per_kernel=1, bytes_per_buffer=512)
        elif stem == "window":
            result["probe"] = dict(allocations_per_kernel=2, releases_per_kernel=2, bytes_per_buffer=4096)
        elif stem == "allocate":
            result["probe"] = dict(allocations_per_kernel=iterations, releases_per_kernel=iterations,
                                   bytes_per_buffer=1024)
        dest = ROOT / "target" / filename
        dest.write_text(json.dumps(result, indent=2)+"\n")
        print(f"{stem}: verified {x}, median ns {medians}, difference % {result['gown_difference_pct']}")
        print(f"raw observations: target/{filename}")
        if sys.platform in ("darwin", "linux"):
            return stem, peak_memory(exe, iterations, x, orders[:5])
        return stem, None


def suite():
    yield run("kernel", "x = 3*x + i, signed 64-bit wrapping", 2_000_000, recurrence, "benchmark.json")
    yield run("sort", "32-element insertion sort with signed 64-bit inputs and weighted sum",
              10_000, sort_checksum, "benchmark-sort.json")
    yield run("matrix", "8x8 matrix multiplication with wrapping int64 elements and weighted sum",
              5_000, matrix_checksum, "benchmark-matrix.json")
    yield run("lookup", "lower bound and membership in 128 sorted signed integers with duplicates",
              250_000, lookup_checksum, "benchmark-lookup.json")
    yield run("sum", "repeated sum of a borrowed 4096-element signed 64-bit array",
              4096, sum_checksum, "benchmark-sum.json")
    # Multiplication by 3 permutes all 91 possible initial byte positions.
    yield run("text", "first UTF-8 byte match from a variable start in a 90-byte string",
              100_000, text_checksum, "benchmark-text.json", profile="alloc",
              extra_cases=[(i, 1) for i in range(len(TEXT) + 1)])
    yield run("allocate", "allocate, update, read and release a zeroed buffer of 128 signed integers",
              100_000, allocate_checksum, "benchmark-allocate.json", profile="alloc")
    yield run("words", "alternating 32-bit stores and opposite-order reads in a 512-byte packet",
              250_000, word_checksum, "benchmark-words.json", profile="alloc",
              extra_cases=[(508, 1), (-508, 2), (0xffffffff, 509), (-(1 << 63), 510)])
    yield run("window", "variable-length copies between subranges of two 512-element integer buffers",
              250_000, window_checksum, "benchmark-window.json", profile="alloc",
              extra_cases=[(66048, 1), (-66048, 1), (0, 257), (-(1 << 63), 258)])
    yield run("record", "borrow a mixed-width C record and combine three fields with wrapping arithmetic",
              1_000_000, record_checksum, "benchmark-record.json",
              extra_cases=[(-1, 1), (1 << 32, 1), (-(1 << 63), 257)])
    yield run("guard", "short-circuit updates of 64 saturating counters with signed indices",
              1_000_000, guard_checksum, "benchmark-guard.json",
              extra_cases=[(i, 1) for i in range(-96, 97)] + [(-(1 << 63), 257)])


if __name__ == "__main__":
    workloads = dict(suite())
    if all(workloads.values()):
        report = dict(os=platform.system()+" "+platform.release(), machine=platform.machine(),
                      clang=output(CLANG, "--version").splitlines()[0],
                      rust=output(RUSTC, "--version").strip(), gown=output(CLI, "--version").strip(),
                      seed=SEED, scope="process", optimization="O2", workloads=workloads)
        (ROOT/"target/benchmark-rss.json").write_text(json.dumps(report, indent=2)+"\n")
        print("process peak RSS: target/benchmark-rss.json")
    else:
        print("process peak RSS unavailable on this platform")
