"""Check allocation-free kernels before measuring them with a common native timer."""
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


def run(stem, workload, iterations, expected, filename, *, profile="core", extra_cases=()):
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="bench-") as tmp:
        work = Path(tmp)
        ir = work / "kernel.ll"
        ir.write_text(output(CLI, "emit-llvm", HERE / f"{stem}.gown", "--lib", "--profile", profile))
        checked_ir = ir.read_text()
        if profile == "alloc":
            # Unused string runtime helpers include allocator declarations.
            # Check what remains after the same optimization used for timing.
            checked_ir = output(CLANG, "-x", "ir", "-O2", "-fwrapv", "-Wno-override-module",
                                "-S", "-emit-llvm", ir, "-o", "-")
        if re.search(r"@(calloc|malloc|free|realloc|gown_alloc_zeroed|gown_resize|gown_release)\b", checked_ir):
            raise SystemExit(f"unexpected allocator reference in {stem}")
        objects = [work / f"k{i}.o" for i in range(4)]
        for lang, src, obj in zip(("ir", "c", "c++"), [ir, HERE/f"{stem}.c", HERE/f"{stem}.c"], objects):
            output(CLANG, "-x", lang, "-O2", "-fwrapv", "-Wno-override-module", "-c", src, "-o", obj)
        rust_ir = work / "rust.ll"
        output(RUSTC, "--edition=2021", "-Copt-level=2", "-Cpanic=abort", "--crate-type=lib",
               f"--emit=obj={objects[3]},llvm-ir={rust_ir}", HERE/f"{stem}.rs")
        # Use the symbol emitted for the C-ABI function without overriding Rust mangling.
        symbols = re.findall(r"^define [^@]*@([A-Za-z_][A-Za-z0-9_]*rust_kernel[A-Za-z0-9_]*)[(]",
                             rust_ir.read_text(), re.M)
        if len(symbols) != 1:
            raise SystemExit("expected one Rust kernel symbol")
        exe = work / "measure"
        timer_flags = ["-DARRAY_SUM", "-fwrapv"] if stem == "sum" else []
        output(CLANG, "-O2", *timer_flags, "-Drust_kernel="+symbols[0], HERE/"measure.c", *objects, "-o", exe)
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
        dest = ROOT / "target" / filename
        dest.write_text(json.dumps(result, indent=2)+"\n")
        print(f"{stem}: verified {x}, median ns {medians}, difference % {result['gown_difference_pct']}")
        print(f"raw observations: target/{filename}")


if __name__ == "__main__":
    run("kernel", "x = 3*x + i, signed 64-bit wrapping", 2_000_000, recurrence, "benchmark.json")
    run("sort", "32-element insertion sort with signed 64-bit inputs and weighted sum",
        10_000, sort_checksum, "benchmark-sort.json")
    run("matrix", "8x8 matrix multiplication with wrapping int64 elements and weighted sum",
        5_000, matrix_checksum, "benchmark-matrix.json")
    run("lookup", "lower bound and membership in 128 sorted signed integers with duplicates",
        250_000, lookup_checksum, "benchmark-lookup.json")
    run("sum", "repeated sum of a borrowed 4096-element signed 64-bit array",
        4096, sum_checksum, "benchmark-sum.json")
    # Multiplication by 3 permutes all 91 possible initial byte positions.
    run("text", "first UTF-8 byte match from a variable start in a 90-byte string",
        100_000, text_checksum, "benchmark-text.json", profile="alloc",
        extra_cases=[(i, 1) for i in range(len(TEXT) + 1)])
